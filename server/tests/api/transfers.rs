use serde_json::{Value, json};

use crate::support::{App, id, simple};

const DAY: &str = "2026-12-10";

type Side<'a> = (i64, &'a str, &'a str);

fn transfer(from: Side, to: Side) -> Value {
    let side = |(account, amount, date): Side| json!({ "accountId": account, "amount": amount, "date": date });
    json!({ "from": side(from), "to": side(to) })
}

struct Setup {
    app: App,
    main: i64,
    savings: i64,
    rubles: i64,
    stocks: i64,
    house: i64,
}

async fn setup() -> Setup {
    let app = App::new().await;
    Setup {
        main: app.account("Main", "EUR", "onBudget", "1000").await,
        savings: app.account("Savings", "EUR", "onBudget", "0").await,
        rubles: app.account("Rubles", "RUB", "onBudget", "100000").await,
        stocks: app.account("Stocks", "EUR", "tracking", "0").await,
        house: app.account("House", "RUB", "tracking", "0").await,
        app,
    }
}

impl Setup {
    /// Nothing in these tests is income or spending.
    async fn finish(self) {
        let nothing = ["EUR +0.00 -0.00", "RUB +0.00 -0.00"];
        assert_eq!(self.app.totals("").await, nothing);
        self.app.check().await;
    }
}

#[tokio::test]
async fn a_transfer_in_one_currency() {
    let s = setup().await;
    let mut body = transfer((s.main, "500", DAY), (s.savings, "500", "2026-12-12"));
    body["note"] = json!("holiday");
    let saved = s.app.post("/transfers", body).await;
    assert_eq!(saved["rate"], Value::Null);
    assert_eq!(saved["createdBy"], "Anna");
    assert_eq!(s.app.balance(s.main).await, "500.00");
    assert_eq!(s.app.balance(s.savings).await, "500.00");

    // Each side is listed in its account on its own date.
    for (account, date, amount, other) in [
        (s.main, DAY, "-500.00", s.savings),
        (s.savings, "2026-12-12", "500.00", s.main),
    ] {
        let path = format!("/transactions?account={account}");
        let entry = s.app.get(&path).await["entries"][0].clone();
        assert_eq!(entry["kind"], "transfer");
        assert_eq!(entry["date"], date);
        assert_eq!(entry["amount"], amount);
        assert_eq!(entry["transfer"]["id"], saved["id"]);
        assert_eq!(entry["transfer"]["otherAccountId"], other);
        assert_eq!(entry["note"], "holiday");
        assert_eq!(entry["lines"], json!([]));
    }
    s.finish().await;
}

#[tokio::test]
async fn an_exchange_is_not_income_or_spending() {
    let s = setup().await;
    let savings = s.app.category("expense", "Savings").await;
    let mut body = transfer((s.rubles, "100000", DAY), (s.main, "950", DAY));
    body["categoryId"] = json!(savings);
    let saved = s.app.post("/transfers", body).await;
    assert_eq!(s.app.balance(s.rubles).await, "0.00");
    assert_eq!(s.app.balance(s.main).await, "1950.00");
    assert_eq!(saved["categoryId"], savings);
    let rate = json!({ "value": "105.2632", "currency": "RUB", "per": "EUR" });
    assert_eq!(saved["rate"], rate);
    // The entered amounts stay as they are.
    assert_eq!(saved["from"]["amount"], "100000.00");
    assert_eq!(saved["to"]["amount"], "950.00");

    let totals = s.app.totals(&format!("?category={savings}")).await;
    assert_eq!(totals, ["EUR +0.00 -0.00", "RUB +0.00 -0.00"]);
    s.finish().await;
}

#[tokio::test]
async fn a_fee_is_the_only_spending_of_an_exchange() {
    let s = setup().await;
    let fees = s.app.category("expense", "Bank fees").await;
    let body = transfer((s.rubles, "100000", DAY), (s.main, "950", DAY));
    s.app.post("/transfers", body).await;
    s.app.simple("expense", s.main, DAY, "5", fees).await;
    let totals = s.app.totals("").await;
    assert_eq!(totals, ["EUR +0.00 -5.00", "RUB +0.00 -0.00"]);
    s.app.check().await;
}

#[tokio::test]
async fn money_moved_into_an_asset_is_not_spending() {
    let s = setup().await;
    let body = transfer((s.main, "1000", DAY), (s.stocks, "1000", DAY));
    s.app.post("/transfers", body).await;
    assert_eq!(s.app.balance(s.stocks).await, "1000.00");
    s.finish().await;
}

#[tokio::test]
async fn wrong_transfers_are_refused() {
    let s = setup().await;
    let (main, savings, rubles) = (s.main, s.savings, s.rubles);
    for (from, to, field) in [
        ((main, "5", DAY), (main, "5", DAY), "to.accountId"),
        ((main, "500", DAY), (savings, "498", DAY), "to.amount"),
        ((main, "0", DAY), (savings, "0", DAY), "from.amount"),
        ((main, "5", DAY), (rubles, "-5", DAY), "to.amount"),
        ((99, "5", DAY), (main, "5", DAY), "from.accountId"),
    ] {
        let refused = s
            .app
            .refused("POST", "/transfers", transfer(from, to))
            .await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    // The second amount of an exchange is never guessed.
    let mut body = transfer((main, "5", DAY), (rubles, "500", DAY));
    body["to"].as_object_mut().unwrap().remove("amount");
    assert_eq!(s.app.refused("POST", "/transfers", body).await.0, 422);
    assert_eq!(s.app.balance(main).await, "1000.00");
    s.finish().await;
}

#[tokio::test]
async fn category_only_where_it_means_something() {
    let s = setup().await;
    let savings = s.app.category("expense", "Savings").await;
    let salary = s.app.category("income", "Salary").await;
    let body = |from: i64, to: i64, category: i64| {
        let mut body = transfer((from, "5", DAY), (to, "5", DAY));
        body["categoryId"] = json!(category);
        body
    };
    for (from, to) in [(s.rubles, s.main), (s.main, s.stocks), (s.house, s.main)] {
        s.app.post("/transfers", body(from, to, savings)).await;
    }
    for (from, to, category) in [
        (s.main, s.savings, savings),
        (s.stocks, s.house, savings),
        (s.rubles, s.main, salary),
    ] {
        let body = body(from, to, category);
        let refused = s.app.refused("POST", "/transfers", body).await;
        assert_eq!(refused.2, "categoryId");
    }
    s.finish().await;
}

#[tokio::test]
async fn both_sides_change_and_disappear_together() {
    let s = setup().await;
    let body = transfer((s.main, "500", DAY), (s.savings, "500", DAY));
    let saved = s.app.post("/transfers", body).await;
    let path = |version: i64| format!("/transfers/{}?version={version}", id(&saved));

    // Reverse the direction and turn it into an exchange.
    let body = transfer((s.rubles, "20000", DAY), (s.main, "190", "2026-12-11"));
    let changed = s.app.ok("PUT", &path(1), body).await;
    assert_eq!(changed["from"]["accountId"], s.rubles);
    assert_eq!(changed["version"], 2);
    for (account, balance) in [
        (s.main, "1190.00"),
        (s.savings, "0.00"),
        (s.rubles, "80000.00"),
    ] {
        assert_eq!(s.app.balance(account).await, balance);
    }
    s.app.check().await;

    // One side on its own cannot change.
    let category = s.app.category("expense", "Food").await;
    let single = simple("expense", s.main, DAY, "1", category);
    for entry in s.app.listed(&format!("?from={DAY}")).await {
        let path = format!("/transactions/{entry}?version=2");
        for (method, body) in [("PUT", single.clone()), ("DELETE", Value::Null)] {
            let reply = s.app.call(method, &path, body).await;
            assert_eq!(reply.status, 409);
            assert_eq!(reply.body["code"], "part_of_transfer");
            assert_eq!(reply.body["transferId"], saved["id"]);
        }
    }

    s.app.ok("DELETE", &path(2), Value::Null).await;
    assert_eq!(s.app.balance(s.main).await, "1000.00");
    assert_eq!(s.app.balance(s.rubles).await, "100000.00");
    let gone = format!("/transfers/{}", id(&saved));
    assert_eq!(s.app.refused("GET", &gone, Value::Null).await.0, 404);
    assert_eq!(s.app.listed("").await.len(), 5, "only opening balances");
    s.finish().await;
}
