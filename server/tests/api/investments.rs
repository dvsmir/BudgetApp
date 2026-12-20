//! The dashboard's section Investments and interest, and that value updates stay out of the
//! cash flow.

use serde_json::{Value, json};

use crate::budget::view;
use crate::support::{App, id, simple};

async fn open(app: &App, name: &str, currency: &str, kind: &str, opening: &str, on: &str) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind,
        "openingBalance": opening, "openingDate": on,
    });
    id(&app.post("/accounts", body).await)
}

async fn transfer(app: &App, from: i64, to: i64, amount: &str, date: &str) {
    let body = json!({
        "from": { "accountId": from, "amount": amount, "date": date },
        "to": { "accountId": to, "amount": amount, "date": date },
    });
    app.post("/transfers", body).await;
}

/// Records a change of a tracking account with a reason.
async fn change(app: &App, account: i64, date: &str, amount: &str, reason: &str) {
    let body = json!({ "date": date, "change": amount, "reason": reason });
    app.post(&format!("/accounts/{account}/value-updates"), body)
        .await;
}

async fn board(app: &App, year: i32) -> Value {
    app.get(&format!("/dashboard?year={year}&month=2026-12"))
        .await
}

const COLUMNS: [&str; 8] = [
    "start",
    "transfers",
    "interest",
    "dividend",
    "costs",
    "market",
    "end",
    "result",
];

fn columns(row: &Value) -> String {
    COLUMNS.map(|c| row[c].as_str().unwrap()).join(" ")
}

/// `name start transfers interest dividend costs market end result` of each row of a currency,
/// with `*` after an archived name.
fn rows(board: &Value, code: &str) -> Vec<String> {
    let section = board["investments"].as_array().unwrap();
    let found = section.iter().find(|s| s["currency"] == code).unwrap();
    found["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let mark = if r["archived"] == true { "*" } else { "" };
            format!("{}{mark} {}", r["name"].as_str().unwrap(), columns(r))
        })
        .collect()
}

fn total(board: &Value, code: &str) -> String {
    let section = board["investments"].as_array().unwrap();
    let found = section.iter().find(|s| s["currency"] == code).unwrap();
    columns(&found["total"])
}

fn sections(board: &Value) -> Vec<&str> {
    let section = board["investments"].as_array().unwrap();
    section
        .iter()
        .map(|s| s["currency"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn savings_in_a_year() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "10000", "2025-01-01").await;
    let savings = open(&app, "Savings", "EUR", "tracking", "5000", "2025-01-01").await;
    transfer(&app, joint, savings, "1000", "2026-03-01").await;
    change(&app, savings, "2026-06-30", "-12", "costs").await;
    change(&app, savings, "2026-12-31", "148.20", "interest").await;

    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "EUR"),
        ["Savings 5000.00 1000.00 148.20 0.00 -12.00 0.00 6136.20 136.20"]
    );
    assert_eq!(
        total(&shown, "EUR"),
        "5000.00 1000.00 148.20 0.00 -12.00 0.00 6136.20 136.20"
    );
    // End is the balance shown under assets now.
    assert_eq!(app.balance(savings).await, "6136.20");
    assert_eq!(shown["now"][0]["assets"], "6136.20");

    // The year it was opened starts with the opening balance.
    let opened = board(&app, 2025).await;
    assert_eq!(
        rows(&opened, "EUR"),
        ["Savings 5000.00 0.00 0.00 0.00 0.00 0.00 5000.00 0.00"]
    );
    // The next year starts with the end of this one.
    let next = board(&app, 2027).await;
    assert_eq!(
        rows(&next, "EUR"),
        ["Savings 6136.20 0.00 0.00 0.00 0.00 0.00 6136.20 0.00"]
    );
}

#[tokio::test]
async fn a_loan() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "20000", "2025-01-01").await;
    let mortgage = open(&app, "Mortgage", "EUR", "tracking", "-180000", "2025-01-01").await;
    for month in 1..=12 {
        let date = format!("2026-{month:02}-28");
        transfer(&app, joint, mortgage, "780", &date).await;
        change(&app, mortgage, &date, "-310", "interest").await;
    }
    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "EUR"),
        ["Mortgage -180000.00 9360.00 -3720.00 0.00 0.00 0.00 -174360.00 -3720.00"]
    );
    assert_eq!(shown["now"][0]["debts"], "-174360.00");
}

#[tokio::test]
async fn a_year_without_tracking_accounts() {
    let app = App::new().await;
    open(&app, "Joint EUR", "EUR", "onBudget", "1000", "2025-01-01").await;
    open(&app, "Later", "EUR", "tracking", "500", "2027-02-01").await;
    let shown = board(&app, 2026).await;
    assert_eq!(shown["investments"], json!([]));
    assert_eq!(sections(&board(&app, 2027).await), ["EUR"]);
}

#[tokio::test]
async fn opened_this_year_with_a_stated_value() {
    let app = App::new().await;
    let brokerage = open(&app, "Brokerage", "USD", "tracking", "2000", "2026-03-01").await;
    let path = format!("/accounts/{brokerage}/value-updates");
    // Recorded as a stated value, which is a market change, as the ones from before reasons.
    app.post(&path, json!({ "date": "2026-12-31", "value": "2800" }))
        .await;
    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "USD"),
        ["Brokerage 2000.00 0.00 0.00 0.00 0.00 800.00 2800.00 800.00"]
    );
}

#[tokio::test]
async fn accounts_that_are_listed() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "1000", "2025-01-01").await;
    let old = open(&app, "Old car", "EUR", "tracking", "3000", "2025-01-01").await;
    let empty = open(&app, "Closed", "EUR", "tracking", "0", "2025-01-01").await;
    let pension = open(&app, "Pension", "EUR", "tracking", "0", "2025-01-01").await;
    open(
        &app,
        "Brokerage USD",
        "USD",
        "tracking",
        "100",
        "2025-01-01",
    )
    .await;
    for account in [old, empty] {
        let path = format!("/accounts/{account}?version=1");
        app.ok("PATCH", &path, json!({ "archived": true })).await;
    }
    // The only line of the year is a transfer.
    transfer(&app, joint, pension, "500", "2026-05-01").await;

    let shown = board(&app, 2026).await;
    assert_eq!(sections(&shown), ["EUR", "USD"]);
    // Sorted by name. The archived account with a balance is listed, the empty one is not.
    assert_eq!(
        rows(&shown, "EUR"),
        [
            "Old car* 3000.00 0.00 0.00 0.00 0.00 0.00 3000.00 0.00",
            "Pension 0.00 500.00 0.00 0.00 0.00 0.00 500.00 0.00",
        ]
    );
    assert_eq!(
        total(&shown, "EUR"),
        "3000.00 500.00 0.00 0.00 0.00 0.00 3500.00 0.00"
    );
    assert_eq!(
        rows(&shown, "USD"),
        ["Brokerage USD 100.00 0.00 0.00 0.00 0.00 0.00 100.00 0.00"]
    );
}

#[tokio::test]
async fn totals_add_up_each_column_of_a_currency() {
    let app = App::new().await;
    let savings = open(&app, "Savings", "EUR", "tracking", "5000", "2025-01-01").await;
    let brokerage = open(&app, "Brokerage", "EUR", "tracking", "8000", "2025-01-01").await;
    change(&app, savings, "2026-12-31", "50", "interest").await;
    change(&app, brokerage, "2026-04-01", "40", "dividend").await;
    change(&app, brokerage, "2026-04-02", "-3", "costs").await;
    change(&app, brokerage, "2026-12-31", "-400", "market").await;
    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "EUR"),
        [
            "Brokerage 8000.00 0.00 0.00 40.00 -3.00 -400.00 7637.00 -363.00",
            "Savings 5000.00 0.00 50.00 0.00 0.00 0.00 5050.00 50.00",
        ]
    );
    assert_eq!(
        total(&shown, "EUR"),
        "13000.00 0.00 50.00 40.00 -3.00 -400.00 12687.00 -313.00"
    );
}

/// Everything of the dashboard but the section itself and the balances of tracking accounts,
/// and the budget of every currency.
async fn cash_flow(app: &App) -> Value {
    let mut shown = board(app, 2026).await;
    let shown = shown.as_object_mut().unwrap();
    shown.remove("investments");
    let funds: Vec<Value> = shown["now"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| json!([n["currency"], n["funds"]]))
        .collect();
    shown.insert("now".to_owned(), json!(funds));
    let mut budgets = vec![];
    for month in ["2026-01", "2026-06", "2026-12"] {
        for code in ["EUR", "USD"] {
            budgets.push(view(app, month, code).await);
        }
    }
    json!({ "board": shown, "budgets": budgets, "summary": app.get("/summary").await })
}

#[tokio::test]
async fn value_updates_stay_outside_the_cash_flow() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "3000", "2025-12-01").await;
    let dollars = open(&app, "Joint USD", "USD", "onBudget", "1000", "2025-12-01").await;
    let savings = open(&app, "Savings", "EUR", "tracking", "5000", "2025-12-01").await;
    let brokerage = open(
        &app,
        "Brokerage USD",
        "USD",
        "tracking",
        "2000",
        "2025-12-01",
    )
    .await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    let start = json!({ "month": "2026-01", "expected": null });
    app.ok("PUT", "/budget/first-month", start).await;
    app.post(
        "/transactions",
        simple("income", joint, "2026-01-25", "2500", salary),
    )
    .await;
    app.post(
        "/transactions",
        simple("expense", joint, "2026-02-03", "80", food),
    )
    .await;
    app.post(
        "/transactions",
        simple("expense", dollars, "2026-02-04", "15", food),
    )
    .await;
    let assign = json!({
        "categoryId": food, "currency": "EUR", "month": "2026-02", "amount": "300", "expected": "0",
    });
    app.ok("PUT", "/budget/assignments", assign).await;
    transfer(&app, joint, savings, "500", "2026-03-01").await;
    transfer(&app, brokerage, dollars, "100", "2026-04-01").await;

    let before = cash_flow(&app).await;
    change(&app, savings, "2026-02-28", "12.34", "interest").await;
    change(&app, savings, "2026-02-28", "-1.50", "costs").await;
    change(&app, brokerage, "2026-02-15", "40", "dividend").await;
    change(&app, brokerage, "2026-02-28", "-250", "market").await;
    let path = format!("/accounts/{brokerage}/value-updates");
    app.post(&path, json!({ "date": "2026-12-31", "value": "3000" }))
        .await;
    assert_eq!(cash_flow(&app).await, before);

    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "USD"),
        ["Brokerage USD 2000.00 -100.00 0.00 40.00 0.00 1060.00 3000.00 1100.00"]
    );
    assert_eq!(
        rows(&shown, "EUR"),
        ["Savings 5000.00 500.00 12.34 0.00 -1.50 0.00 5510.84 10.84"]
    );
    app.check().await;
}
