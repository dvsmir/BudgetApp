use serde_json::{Value, json};

use crate::support::{App, find, id};

/// A receipt of 87.40 with 60.00 for food and 27.40 for the household.
fn receipt(account: i64, food: i64, household: i64, household_tags: &[i64]) -> Value {
    json!({
        "accountId": account, "date": "2026-12-10", "amount": "-87.40",
        "lines": [
            { "type": "expense", "amount": "60.00", "categoryId": food },
            { "type": "expense", "amount": "27.40", "categoryId": household,
              "tagIds": household_tags },
        ],
    })
}

#[tokio::test]
async fn names_are_unique_and_can_change() {
    let app = App::new().await;
    let tag = app.tag("Renovation").await;
    app.tag("Trip").await;
    let refused = app
        .refused("POST", "/tags", json!({ "name": "renovation" }))
        .await;
    assert_eq!(refused, (409, "name_taken".into(), "name".into()));
    let path = format!("/tags/{tag}?version=1");
    assert_eq!(
        app.refused("PATCH", &path, json!({ "name": "trip" }))
            .await
            .0,
        409
    );
    app.ok("PATCH", &path, json!({ "name": "Kitchen" })).await;
    assert_eq!(find(&app.get("/tags").await, tag)["name"], "Kitchen");
}

#[tokio::test]
async fn tags_attribute_single_lines() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let food = app.category("expense", "Food").await;
    let household = app.category("expense", "Household").await;
    let renovation = app.tag("Renovation").await;
    let trip = app.tag("Trip").await;

    let entry = app
        .post("/transactions", receipt(main, food, household, &[]))
        .await;
    let path = |version: i64| format!("/transactions/{}?version={version}", id(&entry));
    let before = (app.balance(main).await, app.totals("").await);

    // Part of the receipt, with two projects and a repeated tag.
    let tagged = receipt(main, food, household, &[renovation, trip, renovation]);
    let changed = app.ok("PUT", &path(1), tagged).await;
    assert_eq!(changed["lines"][0]["tagIds"], json!([]));
    assert_eq!(changed["lines"][1]["tagIds"], json!([renovation, trip]));
    for tag in [renovation, trip] {
        let totals = app.totals(&format!("?tag={tag}")).await;
        assert_eq!(totals, ["EUR +0.00 -27.40"]);
    }
    // Nothing else changes.
    assert_eq!(changed["lines"][1]["type"], "expense");
    assert_eq!(changed["lines"][1]["categoryId"], household);
    assert_eq!((app.balance(main).await, app.totals("").await), before);

    // Tags can be removed again.
    app.ok("PUT", &path(2), receipt(main, food, household, &[]))
        .await;
    assert!(app.listed(&format!("?tag={trip}")).await.is_empty());
    app.check().await;
}

#[tokio::test]
async fn refunds_reduce_the_cost_of_a_project() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let household = app.category("expense", "Household").await;
    let renovation = app.tag("Renovation").await;
    for (kind, amount) in [("expense", "50"), ("refund", "20")] {
        let mut body = crate::support::simple(kind, main, "2026-12-01", amount, household);
        body["lines"][0]["tagIds"] = json!([renovation]);
        app.post("/transactions", body).await;
    }
    let totals = app.totals(&format!("?tag={renovation}")).await;
    assert_eq!(totals, ["EUR +0.00 -30.00"]);
    app.check().await;
}

#[tokio::test]
async fn income_has_no_tags_and_tags_must_exist() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    let tag = app.tag("Renovation").await;
    for (kind, category, tag) in [("income", salary, tag), ("expense", food, 999)] {
        let mut body = crate::support::simple(kind, main, "2026-12-01", "5", category);
        body["lines"][0]["tagIds"] = json!([tag]);
        let refused = app.refused("POST", "/transactions", body).await;
        assert_eq!(refused, (422, "invalid".into(), "lines.0.tagIds".into()));
    }
    app.check().await;
}

#[tokio::test]
async fn archived_tags_stay_for_filtering_but_not_for_new_lines() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let household = app.category("expense", "Household").await;
    let tag = app.tag("Renovation").await;
    let body = receipt(main, food, household, &[tag]);
    let entry = app.post("/transactions", body.clone()).await;
    let path = format!("/tags/{tag}?version=1");
    app.ok("PATCH", &path, json!({ "archived": true })).await;

    let refused = app.refused("POST", "/transactions", body.clone()).await;
    assert_eq!(refused.2, "lines.1.tagIds");
    assert_eq!(app.listed(&format!("?tag={tag}")).await, [id(&entry)]);
    assert_eq!(
        app.totals(&format!("?tag={tag}")).await,
        ["EUR +0.00 -27.40"]
    );

    // The old entry keeps the tag when it changes.
    let path = format!("/transactions/{}?version=1", id(&entry));
    app.ok("PUT", &path, body).await;

    let path = format!("/tags/{tag}?version=2");
    app.ok("PATCH", &path, json!({ "archived": false })).await;
    app.check().await;
}

#[tokio::test]
async fn only_unused_tags_can_be_deleted() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let used = app.tag("Renovation").await;
    let unused = app.tag("Trip").await;
    app.post("/transactions", receipt(main, food, food, &[used]))
        .await;
    let path = format!("/tags/{used}?version=1");
    assert_eq!(app.refused("DELETE", &path, Value::Null).await.1, "in_use");
    let path = format!("/tags/{unused}?version=1");
    app.ok("DELETE", &path, Value::Null).await;
    app.check().await;
}
