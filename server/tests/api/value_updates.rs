//! Value updates with their reasons: stated values, changes, and changing them later.

use serde_json::{Value, json};

use crate::support::App;

async fn record(app: &App, account: i64, body: Value) -> Value {
    app.post(&format!("/accounts/{account}/value-updates"), body)
        .await
}

async fn refused(app: &App, account: i64, body: Value) -> String {
    let path = format!("/accounts/{account}/value-updates");
    let (status, _, field) = app.refused("POST", &path, body).await;
    assert_eq!(status, 422);
    field
}

async fn listed(app: &App, account: i64) -> Vec<Value> {
    let list = app.get(&format!("/accounts/{account}/value-updates")).await;
    list.as_array().unwrap().clone()
}

/// Date, amount, reason and payee of each value update of an account, newest first.
async fn shown(app: &App, account: i64) -> Vec<String> {
    listed(app, account)
        .await
        .iter()
        .map(|u| {
            let payee = u["payee"].as_str().unwrap_or("-");
            format!("{} {} {} {payee}", u["date"], u["amount"], u["reason"]).replace('"', "")
        })
        .collect()
}

#[tokio::test]
async fn a_stated_value_is_a_market_change() {
    let app = App::new().await;
    let brokerage = app.account("Brokerage", "USD", "tracking", "10000").await;
    let body = json!({ "date": "2026-06-30", "value": "10800", "note": "Statement of June" });
    assert_eq!(record(&app, brokerage, body).await["balance"], "10800.00");
    assert_eq!(shown(&app, brokerage).await, ["2026-06-30 800.00 market -"]);
    assert_eq!(
        listed(&app, brokerage).await[0]["note"],
        "Statement of June"
    );
    // Another reason may be given with a stated value.
    let body = json!({ "date": "2026-07-31", "value": "10850", "reason": "interest" });
    record(&app, brokerage, body).await;
    assert_eq!(
        shown(&app, brokerage).await[0],
        "2026-07-31 50.00 interest -"
    );
    assert_eq!(app.totals("").await, ["USD +0.00 -0.00"]);
    app.check().await;
}

#[tokio::test]
async fn changes_with_their_reasons() {
    let app = App::new().await;
    let savings = app.account("Savings", "EUR", "tracking", "5000").await;
    let mortgage = app.account("Mortgage", "EUR", "tracking", "-180000").await;
    let brokerage = app.account("Brokerage USD", "USD", "tracking", "100").await;

    let interest = json!({
        "date": "2026-12-31", "change": "12.34", "reason": "interest", "payee": "ABN AMRO",
    });
    assert_eq!(record(&app, savings, interest).await["balance"], "5012.34");
    assert_eq!(
        shown(&app, savings).await,
        ["2026-12-31 12.34 interest ABN AMRO"]
    );

    let loan = json!({ "date": "2026-01-31", "change": "-310.25", "reason": "interest" });
    assert_eq!(record(&app, mortgage, loan).await["balance"], "-180310.25");

    let costs = json!({ "date": "2026-02-01", "change": "-2.50", "reason": "costs" });
    assert_eq!(record(&app, brokerage, costs).await["balance"], "97.50");
    let dividend = json!({ "date": "2026-02-02", "change": "40", "reason": "dividend" });
    record(&app, brokerage, dividend).await;
    assert_eq!(
        shown(&app, brokerage).await,
        ["2026-02-02 40.00 dividend -", "2026-02-01 -2.50 costs -"]
    );
    // None of them is income or spending.
    assert_eq!(app.totals("").await, ["EUR +0.00 -0.00", "USD +0.00 -0.00"]);
    app.check().await;
}

#[tokio::test]
async fn wrong_value_updates_are_rejected() {
    let app = App::new().await;
    let savings = app.account("Savings", "EUR", "tracking", "5000").await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let date = "2026-12-31";
    let cases = [
        (
            json!({ "date": date, "change": "-5", "reason": "dividend" }),
            "reason",
        ),
        (
            json!({ "date": date, "change": "0", "reason": "interest" }),
            "change",
        ),
        (json!({ "date": date, "change": "1" }), "reason"),
        (
            json!({ "date": date, "value": "1", "change": "1", "reason": "interest" }),
            "value",
        ),
        (json!({ "date": date, "reason": "interest" }), "value"),
        (
            json!({ "date": date, "value": "4000", "reason": "dividend" }),
            "reason",
        ),
        (
            json!({ "date": date, "change": "1", "reason": "interest", "payee": "p".repeat(201) }),
            "payee",
        ),
        (
            json!({ "date": date, "change": "1", "reason": "interest", "note": "n".repeat(2001) }),
            "note",
        ),
    ];
    for (body, field) in cases {
        assert_eq!(refused(&app, savings, body.clone()).await, field, "{body}");
    }
    let body = json!({ "date": date, "change": "1", "reason": "gift" });
    let path = format!("/accounts/{savings}/value-updates");
    assert_eq!(app.call("POST", &path, body).await.status, 422);
    let body = json!({ "date": date, "change": "1", "reason": "interest" });
    assert_eq!(refused(&app, main, body).await, "change");
    assert_eq!(app.balance(savings).await, "5000.00");
    assert!(listed(&app, savings).await.is_empty());
    app.check().await;
}

#[tokio::test]
async fn reason_payee_and_note_can_be_changed() {
    let app = App::new().await;
    let brokerage = app.account("Brokerage", "USD", "tracking", "100").await;
    let other = app.account("Other", "USD", "tracking", "0").await;
    let body = json!({
        "date": "2026-03-01", "change": "40", "reason": "interest", "payee": "Broker",
    });
    record(&app, brokerage, body).await;
    let body = json!({ "date": "2026-03-02", "change": "-3", "reason": "costs" });
    record(&app, brokerage, body).await;
    let list = listed(&app, brokerage).await;
    let (costs, payout) = (list[0].clone(), list[1].clone());
    let path = |entry: &Value, version: i64| {
        format!(
            "/accounts/{brokerage}/value-updates/{}?version={version}",
            entry["id"]
        )
    };

    let change = json!({ "reason": "dividend", "note": "Q1" });
    app.ok("PATCH", &path(&payout, 1), change).await;
    let changed = &listed(&app, brokerage).await[1];
    assert_eq!(changed["reason"], "dividend");
    assert_eq!(changed["note"], "Q1");
    assert_eq!(changed["payee"], "Broker");
    assert_eq!(changed["amount"], "40.00");
    assert_eq!(changed["version"], 2);
    assert_eq!(app.balance(brokerage).await, "137.00");

    // The other person changed it meanwhile.
    let late = app
        .call("PATCH", &path(&payout, 1), json!({ "reason": "market" }))
        .await;
    assert_eq!(late.status, 409);
    // An empty payee removes it.
    app.ok("PATCH", &path(&payout, 2), json!({ "payee": "" }))
        .await;
    assert_eq!(listed(&app, brokerage).await[1]["payee"], Value::Null);

    let dividend = json!({ "reason": "dividend" });
    let (status, _, field) = app
        .refused("PATCH", &path(&costs, 1), dividend.clone())
        .await;
    assert_eq!((status, field.as_str()), (422, "reason"));
    let wrong = format!("/accounts/{other}/value-updates/{}?version=1", costs["id"]);
    assert_eq!(app.refused("PATCH", &wrong, dividend).await.0, 404);
    assert_eq!(listed(&app, brokerage).await[0]["reason"], "costs");
    app.check().await;
}

#[tokio::test]
async fn the_list_is_newest_first() {
    let app = App::new().await;
    let savings = app.account("Savings", "EUR", "tracking", "0").await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    for (date, change) in [
        ("2026-02-01", "1"),
        ("2026-03-01", "2"),
        ("2026-01-01", "3"),
    ] {
        let body = json!({ "date": date, "change": change, "reason": "interest" });
        record(&app, savings, body).await;
    }
    let dates: Vec<Value> = listed(&app, savings)
        .await
        .iter()
        .map(|u| u["date"].clone())
        .collect();
    assert_eq!(dates, ["2026-03-01", "2026-02-01", "2026-01-01"]);
    assert!(listed(&app, main).await.is_empty());
    let (status, _, _) = app
        .refused("GET", "/accounts/99/value-updates", Value::Null)
        .await;
    assert_eq!(status, 404);
}
