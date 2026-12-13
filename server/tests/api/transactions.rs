use serde_json::{Value, json};

use crate::support::{App, id, simple};

struct Setup {
    app: App,
    main: i64,
    salary: i64,
    food: i64,
    household: i64,
    pets: i64,
}

async fn setup() -> Setup {
    let app = App::new().await;
    Setup {
        main: app.account("Main", "EUR", "onBudget", "0").await,
        salary: app.category("income", "Salary").await,
        food: app.category("expense", "Food").await,
        household: app.category("expense", "Household").await,
        pets: app.category("expense", "Pets").await,
        app,
    }
}

#[tokio::test]
async fn a_simple_expense() {
    let s = setup().await;
    let mut body = simple("expense", s.main, "2026-12-10", "12.5", s.food);
    body["payee"] = json!(" Lidl ");
    body["note"] = json!("  ");
    let entry = s.app.post("/transactions", body).await;
    assert_eq!(entry["kind"], "transaction");
    assert_eq!(entry["amount"], "-12.50");
    assert_eq!(entry["currency"], "EUR");
    assert_eq!(entry["payee"], "Lidl");
    assert_eq!(entry["note"], Value::Null);
    assert_eq!(entry["createdBy"], "Anna");
    assert_eq!(
        entry["lines"],
        json!([{ "type": "expense", "amount": "12.50", "categoryId": s.food,
                 "tagIds": [], "note": null }])
    );
    assert_eq!(s.app.balance(s.main).await, "-12.50");
    s.app.check().await;
}

#[tokio::test]
async fn a_refund_reduces_spending_and_is_not_income() {
    let s = setup().await;
    s.app
        .simple("expense", s.main, "2026-12-10", "100", s.food)
        .await;
    s.app
        .simple("refund", s.main, "2026-12-11", "30", s.food)
        .await;
    assert_eq!(s.app.balance(s.main).await, "-70.00");
    let totals = s.app.totals(&format!("?category={}", s.food)).await;
    assert_eq!(totals, ["EUR +0.00 -70.00"]);
    s.app.check().await;
}

#[tokio::test]
async fn amounts_are_exact() {
    let s = setup().await;
    for amount in ["0.10", "0.20"] {
        s.app
            .simple("expense", s.main, "2026-12-10", amount, s.food)
            .await;
    }
    assert_eq!(s.app.totals("").await, ["EUR +0.00 -0.30"]);

    let rub = s.app.account("Rubles", "RUB", "onBudget", "0").await;
    let income = s
        .app
        .simple("income", rub, "2026-12-10", "25000000.55", s.salary)
        .await;
    assert_eq!(income["amount"], "25000000.55");
    assert_eq!(s.app.balance(rub).await, "25000000.55");
    s.app.check().await;
}

#[tokio::test]
async fn wrong_input_is_refused_and_saves_nothing() {
    let s = setup().await;
    let good = simple("expense", s.main, "2026-12-10", "10", s.food);
    let with = |path: &str, value: Value| {
        let mut body = good.clone();
        *body.pointer_mut(path).unwrap() = value;
        body
    };
    let without = |name: &str| {
        let mut body = good.clone();
        body["lines"][0].as_object_mut().unwrap().remove(name);
        body
    };
    for (what, body) in [
        ("no lines", with("/lines", json!([]))),
        ("no type", without("type")),
        ("no category", without("categoryId")),
        ("no amount", without("amount")),
        ("a transfer", with("/lines/0/type", json!("transfer"))),
        ("a negative line", with("/lines/0/amount", json!("-10"))),
        ("a zero line", with("/lines/0/amount", json!("0"))),
        ("three decimals", with("/amount", json!("-10.005"))),
        ("a number", with("/amount", json!(-10))),
        ("a wrong total", with("/amount", json!("-11"))),
        ("a wrong direction", with("/amount", json!("10"))),
        ("a wrong date", with("/date", json!("2026-02-30"))),
        ("an unknown account", with("/accountId", json!(99))),
        (
            "an unknown category",
            with("/lines/0/categoryId", json!(99)),
        ),
        ("no body", json!([])),
    ] {
        let refused = s.app.refused("POST", "/transactions", body).await;
        assert_eq!((refused.0, refused.1.as_str()), (422, "invalid"), "{what}");
    }
    assert_eq!(s.app.listed("").await.len(), 1, "only the opening balance");
    s.app.check().await;
}

#[tokio::test]
async fn a_receipt_with_several_categories() {
    let s = setup().await;
    let line = |amount: &str, category: i64| json!({ "type": "expense", "amount": amount, "categoryId": category, "note": amount });
    let mut body = json!({
        "accountId": s.main, "date": "2026-12-10", "amount": "-87.40",
        "lines": [line("60.00", s.food), line("20.00", s.household), line("7.40", s.pets)],
    });
    let entry = s.app.post("/transactions", body.clone()).await;
    assert_eq!(entry["amount"], "-87.40");
    let lines = entry["lines"].as_array().unwrap();
    let amounts: Vec<&str> = lines
        .iter()
        .map(|l| l["amount"].as_str().unwrap())
        .collect();
    assert_eq!(amounts, ["60.00", "20.00", "7.40"]);
    assert_eq!(lines[2]["note"], "7.40");
    let totals = s.app.totals(&format!("?category={}", s.pets)).await;
    assert_eq!(totals, ["EUR +0.00 -7.40"]);

    body["lines"].as_array_mut().unwrap().pop();
    let refused = s.app.refused("POST", "/transactions", body).await;
    assert_eq!(refused, (422, "invalid".into(), "amount".into()));
    s.app.check().await;
}

#[tokio::test]
async fn lines_of_different_types() {
    let s = setup().await;
    let body = json!({
        "accountId": s.main, "date": "2026-12-10", "amount": "3150.00",
        "lines": [
            { "type": "income", "amount": "3000.00", "categoryId": s.salary },
            { "type": "refund", "amount": "150.00", "categoryId": s.food },
        ],
    });
    s.app.post("/transactions", body).await;
    assert_eq!(s.app.totals("").await, ["EUR +3000.00 --150.00"]);
    assert_eq!(s.app.balance(s.main).await, "3150.00");
    s.app.check().await;
}

#[tokio::test]
async fn every_line_has_a_category_of_its_type() {
    let s = setup().await;
    let income = s
        .app
        .simple("income", s.main, "2026-12-10", "3000", s.salary)
        .await;
    assert_eq!(income["lines"][0]["categoryId"], s.salary);

    for (kind, category) in [
        ("income", s.food),
        ("expense", s.salary),
        ("refund", s.salary),
    ] {
        let body = simple(kind, s.main, "2026-12-10", "5", category);
        let refused = s.app.refused("POST", "/transactions", body).await;
        assert_eq!(refused.2, "lines.0.categoryId", "{kind}");
    }
    let one_without = json!({
        "accountId": s.main, "date": "2026-12-10", "amount": "-10",
        "lines": [
            { "type": "expense", "amount": "5", "categoryId": s.food },
            { "type": "expense", "amount": "5" },
        ],
    });
    let refused = s.app.refused("POST", "/transactions", one_without).await;
    assert_eq!(refused.0, 422);
    assert_eq!(s.app.listed("").await.len(), 2);
    s.app.check().await;
}

#[tokio::test]
async fn an_expense_can_be_split_later_and_deleted() {
    let s = setup().await;
    let entry = s
        .app
        .simple("expense", s.main, "2026-12-10", "50", s.food)
        .await;
    let path = |version: i64| format!("/transactions/{}?version={version}", id(&entry));
    let split = json!({
        "accountId": s.main, "date": "2026-12-10", "amount": "-50",
        "lines": [
            { "type": "expense", "amount": "30", "categoryId": s.food },
            { "type": "expense", "amount": "20", "categoryId": s.pets },
        ],
    });
    let changed = s.app.ok("PUT", &path(1), split).await;
    assert_eq!(changed["lines"].as_array().unwrap().len(), 2);
    assert_eq!(changed["version"], 2);
    assert_eq!(s.app.balance(s.main).await, "-50.00");

    // Everything can change, also the account.
    let cash = s.app.account("Cash", "EUR", "onBudget", "0").await;
    let moved = simple("income", cash, "2026-12-11", "9", s.salary);
    s.app.ok("PUT", &path(2), moved).await;
    assert_eq!(s.app.balance(s.main).await, "0.00");
    assert_eq!(s.app.balance(cash).await, "9.00");

    s.app.ok("DELETE", &path(3), Value::Null).await;
    assert_eq!(s.app.balance(cash).await, "0.00");
    let refused = s.app.refused("DELETE", &path(3), Value::Null).await;
    assert_eq!(refused.0, 404);
    s.app.check().await;
}

#[tokio::test]
async fn outdated_versions_change_nothing() {
    let s = setup().await;
    let a = &s.app;
    let cash = a.account("Cash", "EUR", "onBudget", "0").await;
    let tag = a.tag("Trip").await;
    let expense = a
        .simple("expense", s.main, "2026-12-10", "50", s.food)
        .await;
    let transfer = json!({
        "from": { "accountId": s.main, "amount": "1", "date": "2026-12-02" },
        "to": { "accountId": cash, "amount": "1", "date": "2026-12-02" },
    });
    let transfer_id = id(&a.post("/transfers", transfer.clone()).await);
    let transaction = simple("expense", s.main, "2026-12-10", "60", s.food);
    let (name_a, name_b) = (json!({ "name": "A" }), json!({ "name": "B" }));

    for (path, method, first, second) in [
        (format!("/accounts/{cash}"), "PATCH", &name_a, &name_b),
        (format!("/categories/{}", s.pets), "PATCH", &name_a, &name_b),
        (format!("/tags/{tag}"), "PATCH", &name_a, &name_b),
        (
            format!("/transactions/{}", id(&expense)),
            "PUT",
            &transaction,
            &transaction,
        ),
        (
            format!("/transfers/{transfer_id}"),
            "PUT",
            &transfer,
            &transfer,
        ),
    ] {
        let versioned = format!("{path}?version=1");
        let saved = a.ok(method, &versioned, first.clone()).await;
        assert_eq!(saved["version"], 2, "{path}");

        for (method, body) in [(method, second.clone()), ("DELETE", Value::Null)] {
            let (status, code, _) = a.refused(method, &versioned, body).await;
            assert_eq!((status, code.as_str()), (409, "version_conflict"), "{path}");
        }
        // A change without a version is not accepted at all.
        assert_eq!(a.refused("DELETE", &path, Value::Null).await.0, 422);
    }
    assert_eq!(a.find_account(cash).await["name"], "A");
    assert_eq!(a.balance(s.main).await, "-61.00");
    a.check().await;
}
