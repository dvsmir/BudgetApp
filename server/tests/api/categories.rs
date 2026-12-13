use serde_json::{Value, json};

use crate::support::{App, find, id};

#[tokio::test]
async fn categories_work_in_every_currency() {
    let app = App::new().await;
    let food = app.category("expense", "Groceries").await;
    let salary = app.category("income", "Salary").await;
    for currency in ["EUR", "USD", "RUB"] {
        let account = app.account(currency, currency, "onBudget", "0").await;
        app.simple("expense", account, "2026-12-01", "5", food)
            .await;
        app.simple("refund", account, "2026-12-01", "1", food).await;
        app.simple("income", account, "2026-12-01", "9", salary)
            .await;
    }
    app.check().await;
}

#[tokio::test]
async fn names_are_unique_within_each_list() {
    let app = App::new().await;
    app.category("expense", "Groceries").await;
    let gifts = app.category("expense", "Gifts").await;
    app.category("income", "Gifts").await;

    let same = json!({ "type": "expense", "name": "groceries" });
    let refused = app.refused("POST", "/categories", same).await;
    assert_eq!(refused, (409, "name_taken".into(), "name".into()));
    let path = format!("/categories/{gifts}?version=1");
    let refused = app
        .refused("PATCH", &path, json!({ "name": "GROCERIES" }))
        .await;
    assert_eq!(refused.1, "name_taken");
    assert_eq!(app.get("/categories").await.as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn renaming_applies_to_existing_entries() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Groceries").await;
    let expense = app.simple("expense", main, "2026-12-01", "5", food).await;
    let path = format!("/categories/{food}?version=1");
    app.ok("PATCH", &path, json!({ "name": "Food" })).await;

    let entry = app.get(&format!("/transactions/{}", id(&expense))).await;
    assert_eq!(entry["lines"][0]["categoryId"], food);
    let category = find(&app.get("/categories").await, food);
    assert_eq!(category["name"], "Food");
    assert_eq!(category["version"], 2);
}

#[tokio::test]
async fn a_category_stays_in_its_list() {
    let app = App::new().await;
    let interest = app.category("income", "Interest").await;
    let path = format!("/categories/{interest}?version=1");
    let refused = app
        .refused("PATCH", &path, json!({ "type": "expense" }))
        .await;
    assert_eq!(refused.0, 422);
    let category = find(&app.get("/categories").await, interest);
    assert_eq!(category["type"], "income");
    assert_eq!(category["version"], 1);
}

#[tokio::test]
async fn archived_categories_stay_on_entries_but_take_no_new_ones() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let expense = app.simple("expense", main, "2026-12-01", "5", food).await;
    let path = format!("/categories/{food}?version=1");
    app.ok("PATCH", &path, json!({ "archived": true })).await;

    let body = crate::support::simple("expense", main, "2026-12-02", "5", food);
    let refused = app.refused("POST", "/transactions", body.clone()).await;
    assert_eq!(refused.2, "lines.0.categoryId");

    // An old entry keeps it when something else changes.
    let mut change = body.clone();
    change["note"] = json!("corrected");
    let path = format!("/transactions/{}?version=1", id(&expense));
    let changed = app.ok("PUT", &path, change).await;
    assert_eq!(changed["lines"][0]["categoryId"], food);

    let path = format!("/categories/{food}?version=2");
    app.ok("PATCH", &path, json!({ "archived": false })).await;
    app.post("/transactions", body).await;
    app.check().await;
}

#[tokio::test]
async fn only_unused_categories_can_be_deleted() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let dollars = app.account("Dollars", "USD", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let savings = app.category("expense", "Savings").await;
    let unused = app.category("income", "Unused").await;
    app.simple("expense", main, "2026-12-01", "5", food).await;
    let exchange = json!({
        "from": { "accountId": main, "amount": "1", "date": "2026-12-02" },
        "to": { "accountId": dollars, "amount": "1.09", "date": "2026-12-02" },
        "categoryId": savings,
    });
    app.post("/transfers", exchange).await;

    for used in [food, savings] {
        let path = format!("/categories/{used}?version=1");
        assert_eq!(app.refused("DELETE", &path, Value::Null).await.1, "in_use");
    }
    let path = format!("/categories/{unused}?version=1");
    app.ok("DELETE", &path, Value::Null).await;
    app.check().await;
}
