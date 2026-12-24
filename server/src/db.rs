//! The SQLite database: one connection for writing and a small pool for reading.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::migrate::Migrator;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqlitePool, SqlitePoolOptions,
};
use sqlx::{Connection, Sqlite, Transaction};
use time::OffsetDateTime;

use crate::backup;

static MIGRATIONS: Migrator = sqlx::migrate!();

#[derive(Clone)]
pub struct Db {
    writer: SqlitePool,
    reader: SqlitePool,
    data_dir: PathBuf,
}

impl Db {
    /// Opens the database in the data folder. Creates or migrates it when needed.
    pub async fn open(data_dir: &Path) -> Result<Self> {
        Self::open_with(data_dir, &MIGRATIONS).await
    }

    async fn open_with(data_dir: &Path, migrations: &Migrator) -> Result<Self> {
        std::fs::create_dir_all(data_dir)
            .with_context(|| format!("cannot create the data folder {}", data_dir.display()))?;
        let file = file(data_dir);

        if file.exists() && has_pending(&file, migrations).await? {
            let copy = backup::make(data_dir, OffsetDateTime::now_utc())
                .await
                .context("cannot make a backup before the database upgrade")?;
            tracing::info!("backup before the database upgrade: {}", copy.display());
        }

        let options = options(&file);
        let writer = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options.clone().create_if_missing(true))
            .await
            .with_context(|| format!("cannot open the database {}", file.display()))?;
        migrations
            .run(&writer)
            .await
            .context("cannot upgrade the database")?;
        let reader = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options.read_only(true))
            .await?;

        Ok(Self {
            writer,
            reader,
            data_dir: data_dir.to_owned(),
        })
    }

    pub fn reader(&self) -> &SqlitePool {
        &self.reader
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Starts a write. Nothing is saved until the transaction is committed.
    pub async fn write(&self) -> sqlx::Result<Transaction<'static, Sqlite>> {
        self.writer.begin_with("BEGIN IMMEDIATE").await
    }

    pub async fn close(&self) {
        self.reader.close().await;
        self.writer.close().await;
    }
}

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("budget.sqlite")
}

pub fn options(file: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(file)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10))
        // For searching text, see `Filter`. LIKE ignores the case of English letters only.
        .with_regexp()
}

async fn has_pending(file: &Path, migrations: &Migrator) -> Result<bool> {
    let mut conn = SqliteConnection::connect_with(&options(file))
        .await
        .with_context(|| format!("cannot open the database {}", file.display()))?;
    let tracked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = '_sqlx_migrations')",
    )
    .fetch_one(&mut conn)
    .await?;
    let applied: Vec<i64> = if tracked {
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success")
            .fetch_all(&mut conn)
            .await?
    } else {
        vec![]
    };
    conn.close().await?;
    // An empty file has nothing worth a backup.
    Ok(!applied.is_empty() && migrations.iter().any(|m| !applied.contains(&m.version)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn new_data_folder_gets_a_migrated_database() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("new");
        let db = Db::open(&data).await.unwrap();

        let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(db.reader())
            .await
            .unwrap();
        assert_eq!(mode, "wal");
        let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
            .fetch_one(db.reader())
            .await
            .unwrap();
        assert_eq!(applied, MIGRATIONS.iter().count() as i64);
        assert!(applied > 0);
    }

    #[tokio::test]
    async fn readers_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path()).await.unwrap();
        let result = sqlx::query("DELETE FROM users").execute(db.reader()).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn the_upgrade_puts_existing_categories_in_alphabetical_order() {
        let dir = tempfile::tempdir().unwrap();
        let v1 = Migrator::with_migrations(MIGRATIONS.iter().take(2).cloned().collect());
        let db = Db::open_with(dir.path(), &v1).await.unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO categories (type, name, name_key) VALUES ('expense', 'Pets', 'pets'),
                 ('income', 'Aid', 'aid'), ('expense', 'Еда', 'еда'), ('expense', 'Food', 'food')",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        let names: Vec<String> = sqlx::query_scalar(
            "SELECT name || position FROM categories
             WHERE type = 'expense' AND group_id IS NULL ORDER BY position",
        )
        .fetch_all(db.reader())
        .await
        .unwrap();
        assert_eq!(names, ["Food0", "Pets1", "Еда2"]);
    }

    #[tokio::test]
    async fn existing_entries_are_not_part_of_an_import() {
        let dir = tempfile::tempdir().unwrap();
        let v4 = Migrator::with_migrations(MIGRATIONS.iter().take(3).cloned().collect());
        let db = Db::open_with(dir.path(), &v4).await.unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '');
             INSERT INTO accounts (name, name_key, currency, type)
                 VALUES ('Main', 'main', 'EUR', 'onBudget');
             INSERT INTO categories (type, name, name_key) VALUES ('expense', 'Food', 'food');
             INSERT INTO tags (name, name_key) VALUES ('Trip', 'trip');
             INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (1, '2026-01-01', 0, 1);",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let imported: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(import_id) FROM transactions)
                  + (SELECT count(import_id) FROM categories)
                  + (SELECT count(import_id) FROM tags)
                  + (SELECT count(*) FROM imports)",
        )
        .fetch_one(db.reader())
        .await
        .unwrap();
        assert_eq!(imported, 0);
    }

    #[tokio::test]
    async fn existing_accounts_have_no_bank_number() {
        let dir = tempfile::tempdir().unwrap();
        let v5 = Migrator::with_migrations(MIGRATIONS.iter().take(4).cloned().collect());
        let db = Db::open_with(dir.path(), &v5).await.unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO accounts (name, name_key, currency, type)
                 VALUES ('Main', 'main', 'EUR', 'onBudget'), ('Loan', 'loan', 'EUR', 'tracking');",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let numbered: i64 =
            sqlx::query_scalar("SELECT count(bank_number) + count(bank_number_key) FROM accounts")
                .fetch_one(db.reader())
                .await
                .unwrap();
        assert_eq!(numbered, 0);

        // Accounts without a number do not collide, and two with the same key do.
        let mut tx = db.write().await.unwrap();
        sqlx::query("UPDATE accounts SET bank_number = '417164300', bank_number_key = '417164300'")
            .execute(&mut *tx)
            .await
            .unwrap_err();
        sqlx::query(
            "UPDATE accounts SET bank_number = 'NL91ABNA0417164300', bank_number_key = '417164300'
             WHERE name_key = 'main'",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn earlier_value_updates_are_market_changes() {
        let dir = tempfile::tempdir().unwrap();
        let v7 = Migrator::with_migrations(MIGRATIONS.iter().take(5).cloned().collect());
        let db = Db::open_with(dir.path(), &v7).await.unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '');
             INSERT INTO accounts (name, name_key, currency, type)
                 VALUES ('Stocks', 'stocks', 'USD', 'tracking');
             INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (1, '2026-01-01', 1000000, 1), (1, '2026-06-30', 80000, 1);
             INSERT INTO transaction_lines (transaction_id, position, kind, amount)
                 VALUES (1, 0, 'opening', 1000000), (2, 0, 'revaluation', 80000);",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let reasons: Vec<(String, Option<String>)> =
            sqlx::query_as("SELECT kind, reason FROM transaction_lines ORDER BY id")
                .fetch_all(db.reader())
                .await
                .unwrap();
        assert_eq!(
            reasons,
            [
                ("opening".to_owned(), None),
                ("revaluation".to_owned(), Some("market".to_owned()))
            ]
        );
        let balance: i64 = sqlx::query_scalar("SELECT sum(amount) FROM transactions")
            .fetch_one(db.reader())
            .await
            .unwrap();
        assert_eq!(balance, 1080000);
        assert_eq!(
            crate::ledger::check(&db).await.unwrap(),
            Vec::<String>::new()
        );
    }

    #[tokio::test]
    async fn existing_accounts_have_no_repayments() {
        let dir = tempfile::tempdir().unwrap();
        let earlier: Vec<_> = MIGRATIONS
            .iter()
            .filter(|m| m.version < 8)
            .cloned()
            .collect();
        let db = Db::open_with(dir.path(), &Migrator::with_migrations(earlier))
            .await
            .unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO accounts (name, name_key, currency, type)
                 VALUES ('Main', 'main', 'EUR', 'onBudget'), ('Loan', 'loan', 'EUR', 'tracking');",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let on: Vec<bool> = sqlx::query_scalar("SELECT repayments FROM accounts")
            .fetch_all(db.reader())
            .await
            .unwrap();
        assert_eq!(on, [false, false]);
    }

    #[tokio::test]
    async fn balances_stay_the_same_until_there_is_a_percentage() {
        let dir = tempfile::tempdir().unwrap();
        let earlier: Vec<_> = MIGRATIONS
            .iter()
            .filter(|m| m.version < 9)
            .cloned()
            .collect();
        let db = Db::open_with(dir.path(), &Migrator::with_migrations(earlier))
            .await
            .unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '');
             INSERT INTO accounts (name, name_key, currency, type, repayments)
                 VALUES ('Main', 'main', 'EUR', 'onBudget', 0),
                        ('Loan', 'loan', 'EUR', 'tracking', 1);
             INSERT INTO transfers (created_by) VALUES (1);
             INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (1, '2026-01-01', 500000, 1), (2, '2026-01-01', -900000, 1),
                        (1, '2026-01-02', -100000, 1), (2, '2026-01-02', 100000, 1);
             INSERT INTO transaction_lines (transaction_id, position, kind, amount, transfer_id)
                 VALUES (1, 0, 'opening', 500000, NULL), (2, 0, 'opening', -900000, NULL),
                        (3, 0, 'transfer', -100000, 1), (4, 0, 'transfer', 100000, 1);",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let balances = async || -> Vec<i64> {
            sqlx::query_scalar(
                "SELECT sum(amount) FROM ledger_lines GROUP BY account_id ORDER BY account_id",
            )
            .fetch_all(db.reader())
            .await
            .unwrap()
        };
        assert_eq!(balances().await, [400_000, -800_000]);
        let mut tx = db.write().await.unwrap();
        sqlx::query("INSERT INTO repayment_interest VALUES (2, '2026-01-01', 3000)")
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(balances().await, [400_000, -830_000]);
    }

    #[tokio::test]
    async fn balances_stay_the_same_with_pay_details() {
        let dir = tempfile::tempdir().unwrap();
        let earlier: Vec<_> = MIGRATIONS
            .iter()
            .filter(|m| m.version < 10)
            .cloned()
            .collect();
        let db = Db::open_with(dir.path(), &Migrator::with_migrations(earlier))
            .await
            .unwrap();
        let mut tx = db.write().await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '');
             INSERT INTO accounts (name, name_key, currency, type)
                 VALUES ('Main', 'main', 'EUR', 'onBudget');
             INSERT INTO categories (type, name, name_key) VALUES ('income', 'Pay', 'pay');
             INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (1, '2026-01-01', 500000, 1), (1, '2026-01-02', 388000, 1);
             INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id)
                 VALUES (1, 0, 'opening', 500000, NULL), (2, 0, 'income', 388000, 1);",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        db.close().await;

        let db = Db::open(dir.path()).await.unwrap();
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
        let (balance, details): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT sum(amount) FROM ledger_lines), (SELECT count(*) FROM pay_details)",
        )
        .fetch_one(db.reader())
        .await
        .unwrap();
        assert_eq!((balance, details), (888_000, 0));
    }

    #[tokio::test]
    async fn an_upgrade_makes_a_backup_first() {
        let dir = tempfile::tempdir().unwrap();
        let old = Migrator::with_migrations(MIGRATIONS.iter().take(1).cloned().collect());
        Db::open_with(dir.path(), &old).await.unwrap().close().await;
        assert!(backup::copies(dir.path()).unwrap().is_empty());

        Db::open(dir.path()).await.unwrap().close().await;
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);

        // No upgrade, no extra backup.
        Db::open(dir.path()).await.unwrap().close().await;
        assert_eq!(backup::copies(dir.path()).unwrap().len(), 1);
    }
}
