//! Tests that the database itself refuses wrong data, and that the check finds what it cannot.

use crate::db::Db;
use crate::ledger;

/// A database with a user, accounts 1 (on-budget EUR) and 2 (tracking EUR), categories
/// 1 (income) and 2 (expense), tag 1, transfer 1 between the accounts, and one expense.
const SETUP: &str = "
    INSERT INTO users (name, name_key, password_hash) VALUES ('A', 'a', '');
    INSERT INTO accounts (name, name_key, currency, type)
        VALUES ('Main', 'main', 'EUR', 'onBudget'), ('Car', 'car', 'EUR', 'tracking');
    INSERT INTO categories (type, name, name_key)
        VALUES ('income', 'Salary', 'salary'), ('expense', 'Food', 'food');
    INSERT INTO tags (name, name_key) VALUES ('Trip', 'trip');
    INSERT INTO transfers (created_by) VALUES (1);
    INSERT INTO transactions (account_id, date, amount, created_by)
        VALUES (1, '2026-01-01', 0, 1), (2, '2026-01-01', 0, 1),
               (1, '2026-01-02', -500, 1), (2, '2026-01-02', 500, 1),
               (1, '2026-01-03', -300, 1);
    INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id, transfer_id)
        VALUES (1, 0, 'opening', 0, NULL, NULL), (2, 0, 'opening', 0, NULL, NULL),
               (3, 0, 'transfer', -500, NULL, 1), (4, 0, 'transfer', 500, NULL, 1),
               (5, 0, 'expense', -300, 2, NULL);
";

async fn database() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(dir.path()).await.unwrap();
    run(&db, SETUP).await.unwrap();
    (dir, db)
}

async fn run(db: &Db, sql: &'static str) -> sqlx::Result<()> {
    let mut tx = db.write().await?;
    sqlx::raw_sql(sql).execute(&mut *tx).await?;
    tx.commit().await
}

#[tokio::test]
async fn the_database_refuses_wrong_lines() {
    let (_dir, db) = database().await;
    for values in [
        // Wrong signs.
        "(5, 1, 'income', -100, 1, NULL)",
        "(5, 1, 'refund', -100, 2, NULL)",
        "(5, 1, 'expense', 100, 2, NULL)",
        "(5, 1, 'expense', 0, 2, NULL)",
        // No category.
        "(5, 1, 'income', 100, NULL, NULL)",
        "(5, 1, 'expense', -100, NULL, NULL)",
        "(5, 1, 'refund', 100, NULL, NULL)",
        // A category where there is none.
        "(5, 1, 'transfer', 100, 2, 1)",
        "(5, 1, 'opening', 100, 2, NULL)",
        "(5, 1, 'revaluation', 100, 2, NULL)",
        // A transfer line without a transfer, and the reverse.
        "(5, 1, 'transfer', 100, NULL, NULL)",
        "(5, 1, 'expense', -100, 2, 1)",
        // Unknown kinds and records, and a fraction.
        "(5, 1, 'gift', 100, 1, NULL)",
        "(5, 1, 'expense', -100, 99, NULL)",
        "(99, 1, 'expense', -100, 2, NULL)",
        "(5, 1, 'expense', -1.5, 2, NULL)",
    ] {
        let sql = format!(
            "INSERT INTO transaction_lines
                 (transaction_id, position, kind, amount, category_id, transfer_id) VALUES {values}"
        );
        let mut tx = db.write().await.unwrap();
        let sql = sqlx::AssertSqlSafe(sql);
        let result = sqlx::raw_sql(sql).execute(&mut *tx).await;
        assert!(result.is_err(), "{values}");
    }
}

#[tokio::test]
async fn the_database_refuses_wrong_budget_data() {
    let (_dir, db) = database().await;
    run(
        &db,
        "INSERT INTO category_groups (name, name_key, position) VALUES ('Home', 'home', 0);
         UPDATE categories SET group_id = 1 WHERE type = 'expense';
         INSERT INTO budget_settings VALUES (1, '2026-01');
         INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-01', -100);
         INSERT INTO planned_income VALUES (1, 'EUR', '2026-01', 100);
         INSERT INTO planned_savings VALUES (1, 'EUR', '2026-01', 100);",
    )
    .await
    .unwrap();
    for sql in [
        "INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-02', 0)",
        "INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-13', 100)",
        "INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-2', 100)",
        "INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-01', 100)",
        "INSERT INTO budget_assignments VALUES (2, 'GBP', '2026-02', 100)",
        "INSERT INTO budget_assignments VALUES (99, 'EUR', '2026-02', 100)",
        "INSERT INTO budget_settings VALUES (2, '2026-01')",
        "UPDATE budget_settings SET first_month = '2026-00'",
        "UPDATE categories SET group_id = 1 WHERE type = 'income'",
        "UPDATE categories SET group_id = 99 WHERE type = 'expense'",
        "DELETE FROM category_groups",
        "DELETE FROM categories WHERE id = 2",
        "INSERT INTO planned_income VALUES (1, 'EUR', '2026-02', 0)",
        "INSERT INTO planned_income VALUES (1, 'EUR', '2026-02', -100)",
        "INSERT INTO planned_income VALUES (1, 'EUR', '2026-13', 100)",
        "INSERT INTO planned_income VALUES (1, 'EUR', '2026-01', 100)",
        "INSERT INTO planned_income VALUES (1, 'GBP', '2026-02', 100)",
        "INSERT INTO planned_income VALUES (99, 'EUR', '2026-02', 100)",
        "INSERT INTO planned_savings VALUES (1, 'EUR', '2026-02', 0)",
        "INSERT INTO planned_savings VALUES (1, 'EUR', '2026-2', 100)",
        "INSERT INTO planned_savings VALUES (1, 'EUR', '2026-01', 100)",
        "INSERT INTO planned_savings VALUES (1, 'GBP', '2026-02', 100)",
        "INSERT INTO planned_savings VALUES (99, 'EUR', '2026-02', 100)",
        "DELETE FROM categories WHERE id = 1",
    ] {
        assert!(run(&db, sql).await.is_err(), "{sql}");
    }
}

#[tokio::test]
async fn only_a_tracking_account_has_repayments() {
    let (_dir, db) = database().await;
    run(&db, "UPDATE accounts SET repayments = 1 WHERE id = 2")
        .await
        .unwrap();
    for sql in [
        "UPDATE accounts SET repayments = 1 WHERE id = 1",
        "UPDATE accounts SET type = 'onBudget' WHERE id = 2",
        "UPDATE accounts SET repayments = 2 WHERE id = 2",
    ] {
        assert!(run(&db, sql).await.is_err(), "{sql}");
    }
}

#[tokio::test]
async fn the_database_refuses_wrong_percentages() {
    let (_dir, db) = database().await;
    run(
        &db,
        "INSERT INTO repayment_interest VALUES (2, '2026-01-01', 0), (2, '2027-01-01', 10000)",
    )
    .await
    .unwrap();
    for values in [
        "(2, '2026-01-01', 3000)",
        "(2, '2028-01-01', -1)",
        "(2, '2028-01-01', 10001)",
        "(2, '2028-01-01', 1.5)",
        "(2, NULL, 3000)",
        "(99, '2028-01-01', 3000)",
    ] {
        let sql = format!("INSERT INTO repayment_interest VALUES {values}");
        let mut tx = db.write().await.unwrap();
        let result = sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&mut *tx)
            .await;
        assert!(result.is_err(), "{values}");
    }
}

#[tokio::test]
async fn the_database_refuses_wrong_keywords() {
    let (_dir, db) = database().await;
    run(
        &db,
        "INSERT INTO keywords (text, text_key, category_id) VALUES ('JUMBO', 'jumbo', 2);
         INSERT INTO keywords (text, text_key, category_id) VALUES ('JUMBO', 'jumbo', 1);
         INSERT INTO keywords (text, text_key, account_id) VALUES ('ICS', 'ics', 1);",
    )
    .await
    .unwrap();
    for sql in [
        // Two owners, or none.
        "INSERT INTO keywords (text, text_key, category_id, account_id) VALUES ('A', 'a', 2, 1)",
        "INSERT INTO keywords (text, text_key) VALUES ('A', 'a')",
        // The same keyword twice for one owner.
        "INSERT INTO keywords (text, text_key, category_id) VALUES ('Jumbo', 'jumbo', 2)",
        "INSERT INTO keywords (text, text_key, account_id) VALUES ('ics', 'ics', 1)",
        // Empty, padded, or of something that does not exist.
        "INSERT INTO keywords (text, text_key, category_id) VALUES ('', '', 2)",
        "INSERT INTO keywords (text, text_key, category_id) VALUES (' A', 'a', 2)",
        "INSERT INTO keywords (text, text_key, category_id) VALUES ('A', 'a', 99)",
    ] {
        assert!(run(&db, sql).await.is_err(), "{sql}");
    }

    // Keywords go with their category or account.
    run(&db, "DELETE FROM categories WHERE id = 1")
        .await
        .unwrap();
    let mut conn = db.reader().acquire().await.unwrap();
    let left: Vec<String> = sqlx::query_scalar("SELECT text FROM keywords ORDER BY id")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    assert_eq!(left, ["JUMBO", "ICS"]);
}

#[tokio::test]
async fn the_database_refuses_wrong_pay_details() {
    let (_dir, db) = database().await;
    run(
        &db,
        "INSERT INTO pay_details (payer, payer_key, date, currency, reference, created_by)
             VALUES ('Works', 'works', '2026-01-02', 'EUR', 'a', 1),
                    ('Studio', 'studio', '2026-01-02', 'EUR', NULL, 1),
                    ('Studio', 'studio', '2026-01-02', 'EUR', NULL, 1);
         INSERT INTO pay_lines VALUES (1, 0, 'Salary', 'pay', 100), (1, 1, 'Back', 'tax', -10);
         INSERT INTO pay_transactions VALUES (1, 1), (3, 1), (5, 2);",
    )
    .await
    .unwrap();
    for sql in [
        // A transaction belongs to at most one.
        "INSERT INTO pay_transactions VALUES (5, 1)",
        "INSERT INTO pay_transactions VALUES (99, 1)",
        "INSERT INTO pay_transactions VALUES (4, 99)",
        "INSERT INTO pay_lines VALUES (1, 2, 'Salary', 'pay', 0)",
        "INSERT INTO pay_lines VALUES (1, 2, 'Salary', 'gift', 100)",
        "INSERT INTO pay_lines VALUES (1, 2, '', 'pay', 100)",
        "INSERT INTO pay_lines VALUES (1, 1, 'Salary', 'pay', 100)",
        "INSERT INTO pay_lines VALUES (99, 0, 'Salary', 'pay', 100)",
        // The same payslip.
        "UPDATE pay_details SET reference = 'a' WHERE id = 2",
        "UPDATE pay_details SET currency = 'GBP'",
        "UPDATE pay_details SET payer = ''",
    ] {
        assert!(run(&db, sql).await.is_err(), "{sql}");
    }

    // Deleting on either side keeps the other.
    let counts = async || -> (i64, i64, i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM transactions), (SELECT count(*) FROM pay_details),
                 (SELECT count(*) FROM pay_lines), (SELECT count(*) FROM pay_transactions)",
        )
        .fetch_one(db.reader())
        .await
        .unwrap()
    };
    assert_eq!(counts().await, (5, 3, 2, 3));
    run(&db, "DELETE FROM transactions WHERE id = 5")
        .await
        .unwrap();
    assert_eq!(counts().await, (4, 3, 2, 2));
    run(&db, "DELETE FROM pay_details WHERE id = 1")
        .await
        .unwrap();
    assert_eq!(counts().await, (4, 2, 0, 0));
}

#[tokio::test]
async fn the_check_finds_every_kind_of_damage() {
    let (_dir, db) = database().await;
    assert_eq!(ledger::check(&db).await.unwrap(), Vec::<String>::new());

    for (damage, rule) in [
        (
            "UPDATE transactions SET amount = -301 WHERE id = 5",
            "add up",
        ),
        (
            "DELETE FROM transaction_lines WHERE transaction_id = 5",
            "add up",
        ),
        (
            "UPDATE transaction_lines SET category_id = 1 WHERE transaction_id = 5",
            "income categories",
        ),
        (
            "UPDATE transactions SET account_id = 2 WHERE id = 5",
            "only on-budget accounts",
        ),
        (
            "INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id)
             VALUES (3, 1, 'expense', -100, 2);
             UPDATE transactions SET amount = -600 WHERE id = 3",
            "single line",
        ),
        ("DELETE FROM transactions WHERE id = 4", "from one account"),
        (
            "UPDATE transactions SET account_id = 1 WHERE id = 4",
            "from one account",
        ),
        (
            "UPDATE transaction_lines SET amount = 499 WHERE transaction_id = 4;
             UPDATE transactions SET amount = 499 WHERE id = 4",
            "in one currency",
        ),
        ("INSERT INTO line_tags VALUES (1, 1)", "have tags"),
        (
            "INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (2, '2026-01-04', 100, 1);
             INSERT INTO transaction_lines (transaction_id, position, kind, amount)
                 VALUES (6, 0, 'revaluation', 100)",
            "have a reason",
        ),
        (
            "UPDATE transaction_lines SET reason = 'interest' WHERE transaction_id = 5",
            "have a reason",
        ),
        (
            "INSERT INTO transactions (account_id, date, amount, created_by)
                 VALUES (2, '2026-01-04', -100, 1);
             INSERT INTO transaction_lines (transaction_id, position, kind, amount, reason)
                 VALUES (6, 0, 'revaluation', -100, 'dividend')",
            "dividend is above zero",
        ),
        (
            "INSERT INTO imports (file_name, created_by) VALUES ('a.csv', 1);
             UPDATE transactions SET import_id = 1 WHERE id = 3",
            "same import",
        ),
        ("DELETE FROM transactions WHERE id = 1", "opening balance"),
        (
            "INSERT INTO repayment_interest VALUES (1, '2026-01-01', 3000)",
            "have interest percentages",
        ),
        (
            "INSERT INTO budget_settings VALUES (1, '2026-01');
             INSERT INTO budget_assignments VALUES (1, 'EUR', '2026-01', 100)",
            "only to expense categories",
        ),
        (
            "INSERT INTO budget_settings VALUES (1, '2026-02');
             INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-01', 100)",
            "before the first budget month",
        ),
        (
            "INSERT INTO budget_assignments VALUES (2, 'EUR', '2026-01', 100)",
            "before the first budget month",
        ),
        (
            "INSERT INTO budget_settings VALUES (1, '2026-01');
             INSERT INTO planned_income VALUES (2, 'EUR', '2026-01', 100)",
            "only for income categories",
        ),
        (
            "INSERT INTO budget_settings VALUES (1, '2026-01');
             INSERT INTO planned_savings VALUES (1, 'EUR', '2026-01', 100)",
            "only for tracking accounts",
        ),
        (
            "INSERT INTO budget_settings VALUES (1, '2026-02');
             INSERT INTO planned_income VALUES (1, 'EUR', '2026-01', 100)",
            "nothing is planned before",
        ),
    ] {
        let (_dir, db) = database().await;
        run(&db, damage).await.unwrap();
        let found = ledger::check(&db).await.unwrap();
        assert!(
            found.iter().any(|v| v.contains(rule)),
            "{damage}: {found:?}"
        );
    }
}
