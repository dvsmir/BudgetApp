//! Copies of the database in `backups/` inside the data folder.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sqlx::sqlite::SqliteConnection;
use sqlx::{ConnectOptions, Connection};
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;
use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use crate::db;

const KEEP: usize = 30;
/// A little less than a day, so that hourly checks never leave a gap of more than 24 hours.
const DUE_AFTER: Duration = Duration::hours(23);
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);
const FILE_NAME: &[BorrowedFormatItem] =
    format_description!("budget-[year][month][day]T[hour][minute][second]Z.sqlite");

/// Makes backups for as long as the service runs.
pub async fn run(data_dir: PathBuf) {
    let mut timer = tokio::time::interval(CHECK_EVERY);
    loop {
        timer.tick().await;
        match make_if_due(&data_dir, OffsetDateTime::now_utc()).await {
            Ok(Some(copy)) => tracing::info!("backup: {}", copy.display()),
            Ok(None) => {}
            Err(error) => tracing::error!("backup failed: {error:#}"),
        }
    }
}

pub async fn make_if_due(data_dir: &Path, now: OffsetDateTime) -> Result<Option<PathBuf>> {
    // Ignores copies from the future, which appear when the clock was wrong.
    let latest = copies(data_dir)?
        .into_iter()
        .map(|(made, _)| made)
        .filter(|made| *made <= now)
        .max();
    match latest {
        Some(made) if now - made < DUE_AFTER => Ok(None),
        _ => make(data_dir, now).await.map(Some),
    }
}

/// Makes a copy, then deletes the oldest ones above the limit.
pub async fn make(data_dir: &Path, now: OffsetDateTime) -> Result<PathBuf> {
    let dir = dir(data_dir);
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let name = now.to_offset(UtcOffset::UTC).format(FILE_NAME)?;
    let copy = dir.join(&name);
    // The final name appears only when the copy is complete.
    let partial = dir.join(format!("{name}.partial"));

    let written = write_copy(&db::file(data_dir), &partial)
        .await
        .and_then(|()| Ok(std::fs::rename(&partial, &copy)?));
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(error).with_context(|| format!("cannot write {}", copy.display()));
    }

    let mut all = copies(data_dir)?;
    while all.len() > KEEP {
        let (_, oldest) = all.remove(0);
        std::fs::remove_file(&oldest)
            .with_context(|| format!("cannot delete the old backup {}", oldest.display()))?;
    }
    Ok(copy)
}

async fn write_copy(database: &Path, target: &Path) -> Result<()> {
    if target.exists() {
        std::fs::remove_file(target)?;
    }
    let mut conn: SqliteConnection = db::options(database).connect().await?;
    sqlx::query("VACUUM INTO ?")
        .bind(target.to_str().context("the path is not valid text")?)
        .execute(&mut conn)
        .await?;
    conn.close().await?;
    std::fs::File::options()
        .write(true)
        .open(target)?
        .sync_all()?;
    Ok(())
}

/// All complete copies, oldest first.
pub fn copies(data_dir: &Path) -> Result<Vec<(OffsetDateTime, PathBuf)>> {
    let dir = dir(data_dir);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut copies = vec![];
    for file in std::fs::read_dir(&dir)? {
        let path = file?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Ok(made) = PrimitiveDateTime::parse(&name, FILE_NAME) {
            copies.push((made.assume_utc(), path));
        }
    }
    copies.sort();
    Ok(copies)
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    async fn database() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path()).await.unwrap();
        (dir, db)
    }

    #[tokio::test]
    async fn a_start_after_a_long_stop_makes_a_backup() {
        let (dir, _db) = database().await;
        let first = OffsetDateTime::now_utc();
        let hours = Duration::hours;
        let due = async |now| make_if_due(dir.path(), now).await.unwrap().is_some();

        assert!(due(first).await);
        assert!(!due(first + hours(1)).await);
        assert!(!due(first + hours(22)).await);
        assert!(due(first + hours(25)).await);
        assert!(!due(first + hours(26)).await);
        assert_eq!(copies(dir.path()).unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_copy_has_the_data_including_recent_writes() {
        let (dir, db) = database().await;
        let mut tx = db.write().await.unwrap();
        sqlx::query("INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '')")
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        // The database stays open and in use.
        let copy = make(dir.path(), OffsetDateTime::now_utc()).await.unwrap();

        let restored = tempfile::tempdir().unwrap();
        std::fs::copy(copy, db::file(restored.path())).unwrap();
        let restored = Db::open(restored.path()).await.unwrap();
        let name: String = sqlx::query_scalar("SELECT name FROM users")
            .fetch_one(restored.reader())
            .await
            .unwrap();
        assert_eq!(name, "A");
    }

    #[tokio::test]
    async fn the_31st_copy_replaces_the_oldest() {
        let (dir, _db) = database().await;
        let start = OffsetDateTime::now_utc();
        for day in 0..30 {
            make(dir.path(), start + Duration::days(day)).await.unwrap();
        }
        let before = copies(dir.path()).unwrap();
        assert_eq!(before.len(), 30);

        make(dir.path(), start + Duration::days(30)).await.unwrap();
        let after = copies(dir.path()).unwrap();
        assert_eq!(after.len(), 30);
        assert_eq!(after[..29], before[1..]);
    }

    #[tokio::test]
    async fn a_failed_copy_deletes_nothing() {
        let (dir, _db) = database().await;
        let start = OffsetDateTime::now_utc();
        for day in 0..30 {
            make(dir.path(), start + Duration::days(day)).await.unwrap();
        }
        let before = copies(dir.path()).unwrap();

        // A folder in the way of the new file makes the write fail.
        let next = start + Duration::days(30);
        let name = next.format(FILE_NAME).unwrap();
        std::fs::create_dir(dir.path().join("backups").join(format!("{name}.partial"))).unwrap();
        assert!(make(dir.path(), next).await.is_err());
        assert_eq!(copies(dir.path()).unwrap(), before);
    }
}
