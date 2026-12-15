//! The scenarios of the dashboard spec.

use serde_json::{Value, json};

use crate::support::{App, id, simple};

/// Adds an account that was opened on a given day.
async fn open(app: &App, name: &str, currency: &str, kind: &str, opening: &str, on: &str) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind,
        "openingBalance": opening, "openingDate": on,
    });
    id(&app.post("/accounts", body).await)
}

async fn transfer(app: &App, from: (i64, &str), to: (i64, &str), dates: (&str, &str)) -> Value {
    let body = json!({
        "from": { "accountId": from.0, "amount": from.1, "date": dates.0 },
        "to": { "accountId": to.0, "amount": to.1, "date": dates.1 },
    });
    app.post("/transfers", body).await
}

/// The dashboard of a year, seen in a current month.
async fn board(app: &App, year: i32, current: &str) -> Value {
    app.get(&format!("/dashboard?year={year}&month={current}"))
        .await
}

fn currencies(board: &Value) -> Vec<&str> {
    let all = board["currencies"].as_array().unwrap();
    all.iter()
        .map(|c| c["currency"].as_str().unwrap())
        .collect()
}

fn currency<'a>(board: &'a Value, code: &str) -> &'a Value {
    let all = board["currencies"].as_array().unwrap();
    all.iter()
        .find(|c| c["currency"] == code)
        .expect("the currency is shown")
}

/// `income costs balance exchange opened funds` of a month from 1 to 12, or of the year for 0.
fn row(board: &Value, code: &str, month: usize) -> String {
    let found = currency(board, code);
    let row = match month {
        0 => &found["total"],
        _ => &found["months"][month - 1],
    };
    let columns = ["income", "costs", "balance", "exchange", "opened", "funds"];
    let texts: Vec<&str> = columns.iter().map(|c| row[c].as_str().unwrap()).collect();
    texts.join(" ")
}

/// Months from 1 to 12 in which the currency has a line in the table.
fn used(board: &Value, code: &str) -> Vec<usize> {
    let months = currency(board, code)["months"].as_array().unwrap();
    (1..=12)
        .filter(|m| months[m - 1]["inUse"] == true)
        .collect()
}

/// `source total average` of a list, where the source is `c<id>` or `a<id>`.
fn list(board: &Value, code: &str, which: &str) -> Vec<String> {
    let all = currency(board, code)[which].as_array().unwrap();
    all.iter()
        .map(|s| {
            let source = match s["categoryId"].as_i64() {
                Some(category) => format!("c{category}"),
                None => format!("a{}", s["accountId"].as_i64().unwrap()),
            };
            format!("{source} {} {}", s["total"], s["average"]).replace('"', "")
        })
        .collect()
}

fn now(board: &Value) -> Vec<String> {
    let all = board["now"].as_array().unwrap();
    all.iter()
        .map(|n| {
            let parts = ["currency", "funds", "debts", "assets"];
            parts.map(|p| n[p].as_str().unwrap()).join(" ")
        })
        .collect()
}

#[tokio::test]
async fn three_parts_of_what_there_is() {
    let app = App::new().await;
    app.account("Bank", "EUR", "onBudget", "10000").await;
    app.account("Savings", "EUR", "onBudget", "2000").await;
    app.account("Mortgage", "EUR", "tracking", "-120000").await;
    app.account("House", "EUR", "tracking", "215000").await;
    app.account("Dacha", "RUB", "tracking", "4500000").await;
    let loan = app.account("Loan", "EUR", "tracking", "-1000").await;
    let rubles = app.account("Rubles", "RUB", "onBudget", "0").await;
    let shown = now(&board(&app, 2026, "2026-12").await);
    assert_eq!(
        shown,
        [
            "EUR 12000.00 -121000.00 215000.00",
            "RUB 0.00 0.00 4500000.00"
        ]
    );

    // A debt that is paid off is in neither part, also when it is archived.
    let bank = app.account("Old bank", "EUR", "onBudget", "1000").await;
    transfer(
        &app,
        (bank, "1000"),
        (loan, "1000"),
        ("2026-05-01", "2026-05-01"),
    )
    .await;
    let path = format!("/accounts/{loan}?version=1");
    app.ok("PATCH", &path, json!({ "archived": true })).await;
    // An archived account with money still counts.
    let path = format!("/accounts/{rubles}?version=1");
    app.simple(
        "income",
        rubles,
        "2026-05-01",
        "50",
        app.category("income", "Gift").await,
    )
    .await;
    app.ok("PATCH", &path, json!({ "archived": true })).await;
    let shown = now(&board(&app, 2026, "2026-12").await);
    assert_eq!(
        shown,
        [
            "EUR 12000.00 -120000.00 215000.00",
            "RUB 50.00 0.00 4500000.00"
        ]
    );
    app.check().await;
}

#[tokio::test]
async fn years_from_the_first_to_the_latest_entry() {
    let app = App::new().await;
    let empty = board(&app, 2026, "2026-12").await;
    assert_eq!(
        (&empty["firstYear"], &empty["lastYear"]),
        (&json!(2026), &json!(2026))
    );
    assert_eq!(currencies(&empty), Vec::<&str>::new());
    assert_eq!(empty["now"], json!([]));

    let bank = open(&app, "Bank", "EUR", "onBudget", "100", "2025-03-01").await;
    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(
        (&shown["firstYear"], &shown["lastYear"]),
        (&json!(2025), &json!(2026))
    );
    let food = app.category("expense", "Food").await;
    app.simple("expense", bank, "2027-02-01", "10", food).await;
    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(shown["lastYear"], 2027);
    // Without a year, the year of the current month.
    let shown = app.get("/dashboard?month=2026-12").await;
    assert_eq!(shown["year"], 2026);
    let (status, _, field) = app
        .refused("GET", "/dashboard?year=0&month=2026-12", Value::Null)
        .await;
    assert_eq!((status, field.as_str()), (422, "year"));
}

#[tokio::test]
async fn a_month_and_a_change_of_an_old_entry() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "1000", "2025-12-01").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    app.simple("income", bank, "2026-01-05", "3000", salary)
        .await;
    app.simple("expense", bank, "2026-01-06", "800", food).await;
    app.simple("refund", bank, "2026-01-07", "50", food).await;
    let march = app.simple("expense", bank, "2026-03-10", "20", food).await;

    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(currency(&shown, "EUR")["start"], "1000.00");
    assert_eq!(
        row(&shown, "EUR", 1),
        "3000.00 750.00 2250.00 0.00 0.00 3250.00"
    );
    assert_eq!(row(&shown, "EUR", 3), "0.00 20.00 -20.00 0.00 0.00 3230.00");
    assert_eq!(row(&shown, "EUR", 12), "0.00 0.00 0.00 0.00 0.00 3230.00");
    assert_eq!(
        row(&shown, "EUR", 0),
        "3000.00 770.00 2230.00 0.00 0.00 3230.00"
    );
    assert_eq!(currency(&shown, "EUR")["months"][2]["change"], "-20.00");
    assert_eq!(currency(&shown, "EUR")["total"]["change"], "2230.00");

    let path = format!("/transactions/{}?version=1", id(&march));
    let body = simple("expense", bank, "2026-03-10", "30", food);
    app.ok("PUT", &path, body).await;
    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(row(&shown, "EUR", 2), "0.00 0.00 0.00 0.00 0.00 3250.00");
    assert_eq!(row(&shown, "EUR", 3), "0.00 30.00 -30.00 0.00 0.00 3220.00");
    assert_eq!(row(&shown, "EUR", 12), "0.00 0.00 0.00 0.00 0.00 3220.00");
    app.check().await;
}

#[tokio::test]
async fn months_after_the_current_one_have_not_started() {
    let app = App::new().await;
    app.account("Bank", "EUR", "onBudget", "100").await;
    let food = app.category("expense", "Food").await;
    let shown = board(&app, 2026, "2026-08").await;
    let months = currency(&shown, "EUR")["months"].as_array().unwrap();
    let started: Vec<bool> = months.iter().map(|m| m["started"] == true).collect();
    assert_eq!(started, [[true; 8].as_slice(), &[false; 4]].concat());
    assert_eq!(used(&shown, "EUR"), (1..=8).collect::<Vec<_>>());
    // A past year has started everywhere.
    let old = open(&app, "Old", "EUR", "onBudget", "5", "2025-06-01").await;
    let shown = board(&app, 2025, "2026-08").await;
    assert!(
        currency(&shown, "EUR")["months"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["started"] == true)
    );
    // An entry after the current month starts it and every month before.
    app.simple("expense", old, "2026-10-03", "10", food).await;
    let shown = board(&app, 2026, "2026-08").await;
    assert_eq!(used(&shown, "EUR"), (1..=10).collect::<Vec<_>>());
    assert_eq!(currency(&shown, "EUR")["months"][10]["started"], false);
}

#[tokio::test]
async fn transfers_to_and_from_debts_and_assets_are_income_and_costs() {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "10000").await;
    let mortgage = app.account("Mortgage", "EUR", "tracking", "-120000").await;
    let brokerage = app.account("Brokerage", "EUR", "tracking", "5000").await;
    let housing = app.category("expense", "Housing").await;

    transfer(
        &app,
        (bank, "780"),
        (mortgage, "780"),
        ("2026-03-01", "2026-03-01"),
    )
    .await;
    transfer(
        &app,
        (brokerage, "500"),
        (bank, "500"),
        ("2026-03-02", "2026-03-02"),
    )
    .await;
    let with_category = json!({
        "from": { "accountId": bank, "amount": "100", "date": "2026-03-03" },
        "to": { "accountId": mortgage, "amount": "100", "date": "2026-03-03" },
        "categoryId": housing,
    });
    app.post("/transfers", with_category).await;
    let update = json!({ "date": "2026-03-04", "value": "5300" });
    app.post(&format!("/accounts/{brokerage}/value-updates"), update)
        .await;

    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(
        row(&shown, "EUR", 3),
        "500.00 880.00 -380.00 0.00 0.00 9620.00"
    );
    assert_eq!(
        list(&shown, "EUR", "costs"),
        [
            format!("a{mortgage} 780.00 78.00"),
            format!("c{housing} 100.00 10.00"),
        ]
    );
    // From March, the first month with income or costs.
    assert_eq!(
        list(&shown, "EUR", "income"),
        [format!("a{brokerage} 500.00 50.00")]
    );
    assert_eq!(now(&shown), ["EUR 9620.00 -119120.00 5300.00"]);
    // Elsewhere, transfers are never spending.
    let totals = app.totals("?from=2026-03-01&to=2026-03-31").await;
    assert_eq!(totals, ["EUR +0.00 -0.00"]);
    app.check().await;
}

#[tokio::test]
async fn exchange_is_neither_income_nor_cost() {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "1000").await;
    let savings = app.account("Savings", "EUR", "onBudget", "0").await;
    let rubles = app.account("Rubles", "RUB", "onBudget", "0").await;
    transfer(
        &app,
        (bank, "650"),
        (rubles, "60000"),
        ("2026-01-10", "2026-01-10"),
    )
    .await;
    transfer(
        &app,
        (bank, "100"),
        (savings, "100"),
        ("2026-02-10", "2026-02-10"),
    )
    .await;
    transfer(
        &app,
        (bank, "200"),
        (savings, "200"),
        ("2026-03-31", "2026-04-02"),
    )
    .await;

    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(
        row(&shown, "EUR", 1),
        "0.00 0.00 0.00 -650.00 1000.00 350.00"
    );
    assert_eq!(
        row(&shown, "RUB", 1),
        "0.00 0.00 0.00 60000.00 0.00 60000.00"
    );
    assert_eq!(row(&shown, "EUR", 2), "0.00 0.00 0.00 0.00 0.00 350.00");
    assert_eq!(row(&shown, "EUR", 3), "0.00 0.00 0.00 -200.00 0.00 150.00");
    assert_eq!(row(&shown, "EUR", 4), "0.00 0.00 0.00 200.00 0.00 350.00");
    assert_eq!(list(&shown, "EUR", "costs"), Vec::<String>::new());
    app.check().await;
}

#[tokio::test]
async fn accounts_opened_during_the_year() {
    let app = App::new().await;
    open(&app, "Bank", "EUR", "onBudget", "10000", "2026-12-01").await;
    open(&app, "Savings", "EUR", "onBudget", "2000", "2026-12-14").await;
    open(&app, "House", "EUR", "tracking", "215000", "2026-12-14").await;
    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(currency(&shown, "EUR")["start"], "0.00");
    assert_eq!(
        row(&shown, "EUR", 12),
        "0.00 0.00 0.00 0.00 12000.00 12000.00"
    );
    assert_eq!(used(&shown, "EUR"), [12]);

    let next = board(&app, 2027, "2027-01").await;
    assert_eq!(currency(&next, "EUR")["start"], "12000.00");
    assert_eq!(row(&next, "EUR", 0), "0.00 0.00 0.00 0.00 0.00 12000.00");
    assert_eq!(used(&next, "EUR"), [1]);
}

#[tokio::test]
async fn only_currencies_in_use() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "5000", "2025-01-01").await;
    let dollars = open(&app, "Dollars", "USD", "onBudget", "0", "2025-01-01").await;
    let trip = app.category("expense", "Trip").await;
    transfer(
        &app,
        (bank, "900"),
        (dollars, "1000"),
        ("2025-03-05", "2025-03-05"),
    )
    .await;
    app.simple("expense", dollars, "2025-06-10", "820", trip)
        .await;
    transfer(
        &app,
        (dollars, "180"),
        (bank, "165"),
        ("2025-10-01", "2025-10-01"),
    )
    .await;

    let shown = board(&app, 2025, "2026-12").await;
    assert_eq!(currencies(&shown), ["EUR", "USD"]);
    assert_eq!(used(&shown, "USD"), (3..=10).collect::<Vec<_>>());
    assert_eq!(row(&shown, "USD", 8), "0.00 0.00 0.00 0.00 0.00 180.00");
    assert_eq!(
        row(&shown, "USD", 0),
        "0.00 820.00 -820.00 820.00 0.00 0.00"
    );
    assert_eq!(currencies(&board(&app, 2026, "2026-12").await), ["EUR"]);
    app.check().await;
}

#[tokio::test]
async fn income_and_costs_by_category() {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "100000").await;
    let mortgage = app.account("Mortgage", "EUR", "tracking", "-200000").await;
    let groceries = app.category("expense", "Groceries").await;
    let fun = app.category("expense", "Fun").await;
    let salary = app.category("income", "Salary").await;
    for month in 1..=12 {
        let date = format!("2026-{month:02}-15");
        app.simple("expense", bank, &date, "500", groceries).await;
        transfer(&app, (bank, "780"), (mortgage, "780"), (&date, &date)).await;
        app.simple("income", bank, &date, "4000", salary).await;
    }
    app.simple("refund", bank, "2026-02-01", "100", groceries)
        .await;
    app.simple("expense", bank, "2026-02-02", "20", fun).await;
    app.simple("refund", bank, "2026-02-03", "50", fun).await;

    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(
        list(&shown, "EUR", "costs"),
        [
            format!("a{mortgage} 9360.00 780.00"),
            format!("c{groceries} 5900.00 491.67"),
            format!("c{fun} -30.00 -2.50"),
        ]
    );
    let found = currency(&shown, "EUR");
    assert_eq!(found["costsSum"]["total"], "15230.00");
    assert_eq!(found["costsSum"]["average"], "1269.17");
    assert_eq!(found["total"]["costs"], "15230.00");
    assert_eq!(found["incomeSum"]["total"], found["total"]["income"]);
    for (sum, column) in [("costsSum", "costs"), ("incomeSum", "income")] {
        for month in 0..12 {
            assert_eq!(found[sum]["months"][month], found["months"][month][column]);
        }
    }
    assert_eq!(found["costs"][1]["months"][1], "400.00");
    assert_eq!(found["costs"][2]["months"][1], "-30.00");
}

#[tokio::test]
async fn averages_over_the_months_of_the_ledger() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "100000", "2025-01-01").await;
    let groceries = app.category("expense", "Groceries").await;
    let salary = app.category("income", "Salary").await;
    // The ledger started last year.
    app.simple("income", bank, "2025-05-01", "100", salary)
        .await;
    for month in 1..=8 {
        let date = format!("2026-{month:02}-15");
        app.simple("expense", bank, &date, "600", groceries).await;
    }
    let shown = board(&app, 2026, "2026-08").await;
    assert_eq!(
        list(&shown, "EUR", "costs"),
        [format!("c{groceries} 4800.00 600.00")]
    );
    // From May to December in the first year.
    let first = board(&app, 2025, "2026-08").await;
    assert_eq!(
        list(&first, "EUR", "income"),
        [format!("c{salary} 100.00 12.50")]
    );
    // An entry dated ahead counts the months to it.
    app.simple("expense", bank, "2026-10-01", "200", groceries)
        .await;
    let shown = board(&app, 2026, "2026-08").await;
    assert_eq!(
        list(&shown, "EUR", "costs"),
        [format!("c{groceries} 5000.00 500.00")]
    );
    // No income or costs yet in a year: averages are zero.
    let later = board(&app, 2027, "2026-08").await;
    assert_eq!(currencies(&later), ["EUR"]);
    assert_eq!(currency(&later, "EUR")["costsSum"]["average"], "0.00");
}

#[tokio::test]
async fn the_first_year_of_the_ledger() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "1000", "2026-10-01").await;
    let groceries = app.category("expense", "Groceries").await;
    app.simple("expense", bank, "2026-11-10", "500", groceries)
        .await;
    app.simple("expense", bank, "2026-12-10", "700", groceries)
        .await;
    let shown = board(&app, 2026, "2026-12").await;
    assert_eq!(
        list(&shown, "EUR", "costs"),
        [format!("c{groceries} 1200.00 600.00")]
    );
}

#[tokio::test]
async fn ten_years_of_entries_are_fast() {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "1000000").await;
    let loan = app.account("Loan", "EUR", "tracking", "-500000").await;
    let food = app.category("expense", "Food").await;
    let home = app.category("expense", "Home").await;
    // 40,000 expenses and 5,000 transfers to a loan, so 50,000 entries over ten years.
    let sql = format!(
        "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 40000)
         INSERT INTO transactions (id, account_id, date, amount, created_by)
         SELECT 100000 + i, {bank}, date('2027-01-01', (i % 3650) || ' days'), -100, 1 FROM n;
         INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id)
         SELECT id, 0, 'expense', -100, iif(id % 2, {food}, {home}) FROM transactions
         WHERE id > 100000;
         WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO transfers (id, created_by) SELECT 1000 + i, 1 FROM n;
         WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO transactions (id, account_id, date, amount, created_by)
         SELECT 200000 + i, {bank}, date('2027-01-01', (i * 2 % 3650) || ' days'), -1000, 1
         FROM n UNION ALL
         SELECT 300000 + i, {loan}, date('2027-01-01', (i * 2 % 3650) || ' days'), 1000, 1
         FROM n;
         INSERT INTO transaction_lines (transaction_id, position, kind, amount, transfer_id)
         SELECT id, 0, 'transfer', amount, 1000 + id % 100000 FROM transactions
         WHERE id > 200000;"
    );
    let mut tx = app.db.write().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // The best of a few runs, because other tests run at the same time.
    let mut best = std::time::Duration::MAX;
    for _ in 0..5 {
        let begin = std::time::Instant::now();
        let shown = board(&app, 2036, "2036-12").await;
        best = best.min(begin.elapsed());
        // 1,000,000.00 at the start, 40,000.00 spent and 50,000.00 paid to the loan.
        assert_eq!(currency(&shown, "EUR")["total"]["funds"], "910000.00");
        assert_eq!(now(&shown), ["EUR 910000.00 -450000.00 0.00"]);
    }
    println!("dashboard with 50,000 entries: {best:?}");
    assert!(best < std::time::Duration::from_millis(200), "{best:?}");
    app.check().await;
}
