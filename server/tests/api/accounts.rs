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

#[tokio::test]
async fn bank_account_numbers() {
    let app = App::new().await;
    let joint = json!({
        "name": "Joint EUR", "currency": "EUR", "type": "onBudget",
        "openingBalance": "0", "openingDate": "2026-01-01", "bankNumber": "nl91 abna 0417 1643 00",
    });
    let joint = app.post("/accounts", joint).await;
    assert_eq!(joint["bankNumber"], "NL91ABNA0417164300");
    let joint = id(&joint);
    let other = app.account("Other", "EUR", "onBudget", "0").await;
    assert_eq!(app.find_account(other).await["bankNumber"], Value::Null);

    // The domestic number inside the IBAN is the same number.
    let path = format!("/accounts/{other}?version=1");
    let reply = app
        .call("PATCH", &path, json!({ "bankNumber": "417164300" }))
        .await;
    assert_eq!(reply.status.as_u16(), 422);
    assert_eq!(reply.body["field"], "bankNumber");
    let message = reply.body["message"].as_str().unwrap();
    assert!(message.contains("\"Joint EUR\""), "{message}");
    let taken = json!({
        "name": "New", "currency": "EUR", "type": "onBudget",
        "openingBalance": "0", "openingDate": "2026-01-01", "bankNumber": "0417164300",
    });
    assert_eq!(
        app.refused("POST", "/accounts", taken).await.2,
        "bankNumber"
    );
    assert_eq!(app.get("/accounts").await.as_array().unwrap().len(), 2);

    let (status, _, field) = app
        .refused("PATCH", &path, json!({ "bankNumber": "NL91-ABNA" }))
        .await;
    assert_eq!((status, field.as_str()), (422, "bankNumber"));
    let reply = app
        .call("PATCH", &path, json!({ "bankNumber": "NL91-ABNA" }))
        .await;
    assert!(
        reply.body["message"]
            .as_str()
            .unwrap()
            .contains("only letters and digits")
    );

    // Saving an account with its own number again is not a conflict.
    let mine = format!("/accounts/{joint}?version=1");
    let same = app
        .ok(
            "PATCH",
            &mine,
            json!({ "bankNumber": "NL91ABNA0417164300" }),
        )
        .await;
    assert_eq!(same["bankNumber"], "NL91ABNA0417164300");

    // Removing the number keeps the account's entries.
    let salary = app.category("income", "Salary").await;
    app.simple("income", joint, "2026-02-01", "100", salary)
        .await;
    let mine = format!("/accounts/{joint}?version=2");
    let cleared = app.ok("PATCH", &mine, json!({ "bankNumber": "" })).await;
    assert_eq!(cleared["bankNumber"], Value::Null);
    assert_eq!(cleared["balance"], "100.00");
    // Now the other account can have it.
    let given = app
        .ok("PATCH", &path, json!({ "bankNumber": "417164300" }))
        .await;
    assert_eq!(given["bankNumber"], "417164300");
    app.check().await;
}

#[tokio::test]
async fn used_and_archived_accounts_can_get_a_number() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let salary = app.category("income", "Salary").await;
    app.simple("income", main, "2026-02-01", "100", salary)
        .await;
    let path = format!("/accounts/{main}?version=1");
    let used = app
        .ok("PATCH", &path, json!({ "bankNumber": "123456789" }))
        .await;
    assert_eq!(
        (used["used"].clone(), used["bankNumber"].clone()),
        (json!(true), json!("123456789"))
    );

    let path = format!("/accounts/{main}?version=2");
    app.ok("PATCH", &path, json!({ "archived": true })).await;
    let path = format!("/accounts/{main}?version=3");
    let archived = app
        .ok(
            "PATCH",
            &path,
            json!({ "bankNumber": "NL02RABO0123456789" }),
        )
        .await;
    assert_eq!(archived["archived"], true);
    assert_eq!(archived["bankNumber"], "NL02RABO0123456789");
}

#[tokio::test]
async fn two_accounts_saved_at_once_cannot_share_a_number() {
    let app = App::new().await;
    let body = |name: &str| {
        json!({
            "name": name, "currency": "EUR", "type": "onBudget",
            "openingBalance": "0", "openingDate": "2026-01-01", "bankNumber": "417164300",
        })
    };
    let (a, b) = tokio::join!(
        app.call("POST", "/accounts", body("A")),
        app.call("POST", "/accounts", body("B"))
    );
    let statuses = [a.status.as_u16(), b.status.as_u16()];
    assert!(
        statuses.contains(&201) && statuses.contains(&422),
        "{statuses:?}"
    );
    assert_eq!(app.get("/accounts").await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn regular_repayments_of_a_tracking_account() {
    let app = App::new().await;
    let body = |kind: &str, repayments: bool| {
        json!({
            "name": format!("New {kind}"), "currency": "EUR", "type": kind,
            "openingBalance": "0", "openingDate": "2026-01-01", "repayments": repayments,
        })
    };
    // Off unless asked for.
    let loan = app.account("Loan", "EUR", "tracking", "-1000").await;
    assert_eq!(app.find_account(loan).await["repayments"], false);
    let made = app.post("/accounts", body("tracking", true)).await;
    assert_eq!(made["repayments"], true);

    let path = format!("/accounts/{loan}?version=1");
    let on = app.ok("PATCH", &path, json!({ "repayments": true })).await;
    assert_eq!(
        (&on["repayments"], &on["balance"]),
        (&json!(true), &json!("-1000.00"))
    );
    // Another change leaves it.
    let path = format!("/accounts/{loan}?version=2");
    let named = app
        .ok("PATCH", &path, json!({ "name": "Car credit" }))
        .await;
    assert_eq!(named["repayments"], true);

    // An on-budget account cannot have it.
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let expected = (422, "invalid".to_owned(), "repayments".to_owned());
    let refused = app
        .refused("POST", "/accounts", body("onBudget", true))
        .await;
    assert_eq!(refused, expected);
    let path = format!("/accounts/{main}?version=1");
    let refused = app
        .refused("PATCH", &path, json!({ "repayments": true }))
        .await;
    assert_eq!(refused, expected);
    app.post("/accounts", body("onBudget", false)).await;

    // It goes when the type changes.
    let path = format!("/accounts/{loan}?version=3");
    let changed = app.ok("PATCH", &path, json!({ "type": "onBudget" })).await;
    assert_eq!(changed["repayments"], false);
    let path = format!("/accounts/{loan}?version=4");
    let back = app.ok("PATCH", &path, json!({ "type": "tracking" })).await;
    assert_eq!(back["repayments"], false);
    app.check().await;
}
