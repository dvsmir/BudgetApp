use serde_json::{Value, json};

use crate::support::{App, id};

#[tokio::test]
async fn create_accounts() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "3000").await;
    let loan = app.account("Loan", "RUB", "tracking", "-120000.00").await;
    assert_eq!(app.balance(main).await, "3000.00");
    assert_eq!(app.balance(loan).await, "-120000.00");
    let listed = app.find_account(main).await;
    assert_eq!(listed["currency"], "EUR");
    assert_eq!(listed["openingDate"], "2026-01-01");
    assert_eq!(listed["used"], false);

    let pound = json!({
        "name": "London", "currency": "GBP", "type": "onBudget",
        "openingBalance": "0", "openingDate": "2026-01-01",
    });
    assert_eq!(app.refused("POST", "/accounts", pound).await.0, 422);
    let taken = json!({
        "name": "MAIN", "currency": "USD", "type": "onBudget",
        "openingBalance": "0", "openingDate": "2026-01-01",
    });
    let (status, code, _) = app.refused("POST", "/accounts", taken).await;
    assert_eq!((status, code.as_str()), (409, "name_taken"));
    assert_eq!(app.get("/accounts").await.as_array().unwrap().len(), 2);
    app.check().await;
}

#[tokio::test]
async fn balance_is_the_exact_sum_of_entries() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    app.simple("income", main, "2026-12-01", "50.10", salary)
        .await;
    let expense = app
        .simple("expense", main, "2026-12-02", "20.05", food)
        .await;
    assert_eq!(app.balance(main).await, "130.05");

    let path = format!("/transactions/{}?version=1", id(&expense));
    app.ok("DELETE", &path, Value::Null).await;
    assert_eq!(app.balance(main).await, "150.10");
    app.check().await;
}

#[tokio::test]
async fn opening_balance_is_not_income_and_can_be_corrected() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "3000").await;
    assert_eq!(app.totals("").await, ["EUR +0.00 -0.00"]);

    let change = json!({ "openingBalance": "3100", "openingDate": "2025-12-31" });
    let path = format!("/accounts/{main}?version=1");
    let changed = app.ok("PATCH", &path, change).await;
    assert_eq!(changed["balance"], "3100.00");
    assert_eq!(changed["openingDate"], "2025-12-31");
    assert_eq!(app.totals("").await, ["EUR +0.00 -0.00"]);

    // It is listed, but it is not changed or deleted as a transaction.
    let page = app.get("/transactions").await;
    let opening = &page["entries"][0];
    assert_eq!(opening["kind"], "opening");
    let path = format!("/transactions/{}?version=2", id(opening));
    let (status, code, _) = app.refused("DELETE", &path, Value::Null).await;
    assert_eq!((status, code.as_str()), (409, "part_of_account"));
    app.check().await;
}

#[tokio::test]
async fn value_updates_record_the_difference() {
    let app = App::new().await;
    let stocks = app.account("Stocks", "USD", "tracking", "10000").await;
    let path = format!("/accounts/{stocks}/value-updates");

    let gain = json!({ "date": "2026-06-30", "value": "10800" });
    assert_eq!(app.post(&path, gain.clone()).await["balance"], "10800.00");
    let entries = app.get("/transactions").await["entries"].clone();
    assert_eq!(entries[0]["kind"], "revaluation");
    assert_eq!(entries[0]["amount"], "800.00");

    let loss = json!({ "date": "2026-09-30", "value": "10500" });
    assert_eq!(app.post(&path, loss).await["balance"], "10500.00");

    // No change, nothing recorded.
    let count = app.listed("").await.len();
    app.post(&path, gain).await;
    assert_eq!(app.listed("").await.len(), count);

    // A past date uses the balance of that date. Later updates keep their difference.
    let past = json!({ "date": "2026-03-31", "value": "10100" });
    assert_eq!(app.post(&path, past).await["balance"], "10600.00");

    assert_eq!(app.totals("").await, ["USD +0.00 -0.00"]);
    app.check().await;
}

#[tokio::test]
async fn value_updates_can_be_deleted() {
    let app = App::new().await;
    let stocks = app.account("Stocks", "USD", "tracking", "10000").await;
    let other = app.account("Other", "USD", "tracking", "0").await;
    let update = json!({ "date": "2026-06-30", "value": "10800" });
    app.post(&format!("/accounts/{stocks}/value-updates"), update)
        .await;
    let entry = app.listed("").await[0];

    let wrong = format!("/accounts/{other}/value-updates/{entry}?version=1");
    assert_eq!(app.refused("DELETE", &wrong, Value::Null).await.0, 404);
    let path = format!("/accounts/{stocks}/value-updates/{entry}?version=1");
    app.ok("DELETE", &path, Value::Null).await;
    assert_eq!(app.balance(stocks).await, "10000.00");
    app.check().await;
}

#[tokio::test]
async fn on_budget_accounts_have_no_value_updates() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let update = json!({ "date": "2026-06-30", "value": "200" });
    let path = format!("/accounts/{main}/value-updates");
    assert_eq!(app.refused("POST", &path, update).await.0, 422);
    assert_eq!(app.balance(main).await, "100.00");
}

#[tokio::test]
async fn tracking_accounts_have_no_expenses() {
    let app = App::new().await;
    let stocks = app.account("Stocks", "USD", "tracking", "100").await;
    let food = app.category("expense", "Food").await;
    let body = crate::support::simple("expense", stocks, "2026-12-01", "5", food);
    let reply = app.call("POST", "/transactions", body).await;
    assert_eq!(reply.status, 422);
    assert_eq!(reply.body["field"], "accountId");
    assert!(reply.body["message"].as_str().unwrap().contains("tracking"));
}

#[tokio::test]
async fn currency_and_type_are_fixed_once_used() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let path = |version: i64| format!("/accounts/{main}?version={version}");

    let changed = app
        .ok("PATCH", &path(1), json!({ "currency": "USD" }))
        .await;
    assert_eq!(changed["currency"], "USD");
    assert_eq!(changed["balance"], "100.00");

    let food = app.category("expense", "Food").await;
    app.simple("expense", main, "2026-12-01", "5", food).await;
    for (field, value) in [("currency", "EUR"), ("type", "tracking")] {
        let refused = app
            .refused("PATCH", &path(2), json!({ field: value }))
            .await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    // The same values and a new name are fine.
    let change = json!({ "name": "Card", "currency": "USD", "type": "onBudget" });
    assert_eq!(app.ok("PATCH", &path(2), change).await["name"], "Card");
    app.check().await;
}

#[tokio::test]
async fn archived_accounts_keep_entries_but_take_no_new_ones() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let cash = app.account("Cash", "EUR", "onBudget", "0").await;
    let stocks = app.account("Stocks", "EUR", "tracking", "0").await;
    let food = app.category("expense", "Food").await;
    let expense = app.simple("expense", main, "2026-12-01", "5", food).await;
    for account in [main, stocks] {
        let path = format!("/accounts/{account}?version=1");
        app.ok("PATCH", &path, json!({ "archived": true })).await;
    }

    let body = crate::support::simple("expense", main, "2026-12-02", "5", food);
    assert_eq!(
        app.refused("POST", "/transactions", body).await.2,
        "accountId"
    );
    let transfer = json!({
        "from": { "accountId": cash, "amount": "1", "date": "2026-12-02" },
        "to": { "accountId": main, "amount": "1", "date": "2026-12-02" },
    });
    let refused = app.refused("POST", "/transfers", transfer).await;
    assert_eq!(refused.2, "to.accountId");
    let update = json!({ "date": "2026-12-02", "value": "5" });
    let path = format!("/accounts/{stocks}/value-updates");
    assert_eq!(app.refused("POST", &path, update).await.0, 422);

    // Existing entries stay, count, and can be corrected.
    assert_eq!(app.totals("").await, ["EUR +0.00 -5.00"]);
    let body = crate::support::simple("expense", main, "2026-12-01", "6", food);
    let path = format!("/transactions/{}?version=1", id(&expense));
    app.ok("PUT", &path, body.clone()).await;
    assert_eq!(app.balance(main).await, "94.00");

    let path = format!("/accounts/{main}?version=2");
    app.ok("PATCH", &path, json!({ "archived": false })).await;
    app.post("/transactions", body).await;
    app.check().await;
}

#[tokio::test]
async fn only_unused_accounts_can_be_deleted() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let cash = app.account("Cash", "EUR", "onBudget", "0").await;
    let unused = app.account("Unused", "EUR", "onBudget", "7").await;
    let transfer = json!({
        "from": { "accountId": main, "amount": "1", "date": "2026-12-02" },
        "to": { "accountId": cash, "amount": "1", "date": "2026-12-02" },
    });
    app.post("/transfers", transfer).await;

    let path = format!("/accounts/{main}?version=1");
    let reply = app.call("DELETE", &path, Value::Null).await;
    assert_eq!(reply.status, 409);
    assert_eq!(reply.body["code"], "in_use");
    assert!(reply.body["message"].as_str().unwrap().contains("Archive"));
    // The refused deletion did not count as a change.
    assert_eq!(app.find_account(main).await["version"], 1);

    let path = format!("/accounts/{unused}?version=1");
    app.ok("DELETE", &path, Value::Null).await;
    assert_eq!(app.refused("DELETE", &path, Value::Null).await.0, 404);
    app.check().await;
}
