//! Keywords of categories and accounts.

use serde_json::{Value, json};

use crate::configuration::{HEADER, saved};
use crate::support::App;

pub async fn category_named(app: &App, kind: &str, name: &str) -> Value {
    app.get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == kind && c["name"] == name)
        .unwrap_or_else(|| panic!("no {kind} category {name}"))
        .clone()
}

pub async fn account_named(app: &App, name: &str) -> Value {
    app.get("/accounts")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no account {name}"))
        .clone()
}

/// Gives a category or account its keywords, at its current version.
pub async fn give(app: &App, path: &str, item: &Value, keywords: &[&str]) -> Value {
    let path = format!("/{path}/{}?version={}", item["id"], item["version"]);
    app.ok("PATCH", &path, json!({ "keywords": keywords }))
        .await
}

#[tokio::test]
async fn keywords_of_a_category() {
    let app = App::new().await;
    let groceries = app.category("expense", "Groceries").await;
    app.category("expense", "Delivery").await;

    let path = format!("/categories/{groceries}?version=1");
    let changed = app
        .ok(
            "PATCH",
            &path,
            json!({ "keywords": ["ALBERT   HEIJN", " JUMBO ", "VOMAR"] }),
        )
        .await;
    assert_eq!(
        changed["keywords"],
        json!(["ALBERT HEIJN", "JUMBO", "VOMAR"])
    );
    assert_eq!(changed["version"], 2);
    let listed = category_named(&app, "expense", "Groceries").await;
    assert_eq!(listed["keywords"], changed["keywords"]);
    assert_eq!(
        category_named(&app, "expense", "Delivery").await["keywords"],
        json!([])
    );

    // The same keyword twice, ignoring letter case.
    let reply = app
        .call(
            "PATCH",
            &format!("/categories/{groceries}?version=2"),
            json!({ "keywords": ["JUMBO", "jumbo"] }),
        )
        .await;
    assert_eq!(reply.status, 422);
    assert_eq!(reply.body["field"], "keywords");
    assert_eq!(
        reply.body["message"],
        "The category has the keyword \u{201c}jumbo\u{201d} already."
    );
    for wrong in [json!([" "]), json!(["A;B"]), json!(["x".repeat(101)])] {
        let reply = app
            .call(
                "PATCH",
                &format!("/categories/{groceries}?version=2"),
                json!({ "keywords": wrong }),
            )
            .await;
        assert_eq!(reply.status, 422, "{wrong}");
    }
    // An old version is a conflict.
    let reply = app
        .call("PATCH", &path, json!({ "keywords": ["LIDL"] }))
        .await;
    assert_eq!(reply.status, 409);

    // Another category may have the same keyword, and a rename keeps them.
    let delivery = category_named(&app, "expense", "Delivery").await;
    give(
        &app,
        "categories",
        &delivery,
        &["ALBERT HEIJN ONLINE", "JUMBO"],
    )
    .await;
    let path = format!("/categories/{groceries}?version=2");
    let renamed = app.ok("PATCH", &path, json!({ "name": "Food" })).await;
    assert_eq!(
        renamed["keywords"],
        json!(["ALBERT HEIJN", "JUMBO", "VOMAR"])
    );

    // Deleting an unused category removes its keywords.
    let delivery = category_named(&app, "expense", "Delivery").await;
    let path = format!(
        "/categories/{}?version={}",
        delivery["id"], delivery["version"]
    );
    assert_eq!(app.call("DELETE", &path, Value::Null).await.status, 204);
    assert_eq!(
        saved(&app).await,
        format!("{HEADER}expense,Food,,ALBERT HEIJN; JUMBO; VOMAR,,,,,,\n")
    );
    app.check().await;
}

#[tokio::test]
async fn keywords_of_an_account() {
    let app = App::new().await;
    app.account("Credit card", "EUR", "onBudget", "0").await;
    let card = account_named(&app, "Credit card").await;
    assert_eq!(card["keywords"], json!([]));
    let changed = give(&app, "accounts", &card, &["ICS"]).await;
    assert_eq!(changed["keywords"], json!(["ICS"]));
    assert_eq!(
        account_named(&app, "Credit card").await["keywords"],
        json!(["ICS"])
    );
    let reply = app
        .call(
            "PATCH",
            &format!("/accounts/{}?version=2", card["id"]),
            json!({ "keywords": ["ICS", "Ics"] }),
        )
        .await;
    assert_eq!(reply.status, 422);
    assert_eq!(
        reply.body["message"],
        "The account has the keyword \u{201c}Ics\u{201d} already."
    );
    // Deleting the unused account removes them.
    let reply = app
        .call(
            "DELETE",
            &format!("/accounts/{}?version=2", card["id"]),
            Value::Null,
        )
        .await;
    assert_eq!(reply.status, 204);
    assert_eq!(saved(&app).await, HEADER);
}

mod on_import {
    use serde_json::{Value, json};

    use super::{account_named, category_named, give};
    use crate::mt940::{
        JOINT, SAVINGS, account, card, entry, past, rows, sepa, sorting, statement,
    };
    use crate::support::App;

    async fn check(app: &App, content: &str, changes: &Value) -> Value {
        let file = json!({ "fileName": "a.sta", "content": content, "changes": changes });
        app.post("/imports/check", file).await
    }

    fn keywords(checked: &Value) -> Vec<Value> {
        checked["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["keyword"].clone())
            .collect()
    }

    /// Gives a category its keywords, creating it first.
    async fn category(app: &App, kind: &str, name: &str, words: &[&str]) -> i64 {
        app.category(kind, name).await;
        let item = category_named(app, kind, name).await;
        give(app, "categories", &item, words).await;
        item["id"].as_i64().unwrap()
    }

    #[tokio::test]
    async fn what_a_keyword_gives() {
        let app = App::new().await;
        let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
        let card_account = account(&app, "Credit card", "EUR", "onBudget", None).await;
        give(
            &app,
            "accounts",
            &account_named(&app, "Credit card").await,
            &["ICS"],
        )
        .await;
        category(&app, "expense", "Groceries", &["JUMBO"]).await;
        category(&app, "expense", "Car", &["BELASTINGDIENST"]).await;
        category(&app, "expense", "Clothes", &["ZALANDO"]).await;
        category(&app, "expense", "Transport", &["WWW.OVPAY.NL"]).await;
        category(&app, "income", "Salary", &["SALARY"]).await;
        let iban = "NL44RABO0987654321";
        let content = statement(
            "417164300",
            "EUR",
            ("2024-12-02", "1000.00"),
            &[
                entry(
                    "2024-12-03",
                    "-12.00",
                    &card("JUMBO AMSTELVEEN BUITE", "AMSTELVEEN"),
                ),
                entry(
                    "2024-12-03",
                    "300.00",
                    &sepa("BELASTINGDIENST", iban, "VOORSCHOT"),
                ),
                entry("2024-12-03", "25.00", &sepa("ZALANDO", iban, "Return")),
                entry(
                    "2024-12-03",
                    "-3.40",
                    &card("NLOVWRJVRWKXXPWJP4", "WWW.OVPAY.NL"),
                ),
                entry(
                    "2024-12-04",
                    "3000.00",
                    &sepa("ACME B.V.", iban, "SALARY DECEMBER"),
                ),
                entry(
                    "2024-12-04",
                    "-627.04",
                    &sepa("ICS", "NL08ABNA0000000000", "Card"),
                ),
            ],
        );
        let checked = check(&app, &content, &json!([])).await;
        assert_eq!(
            rows(&checked),
            [
                "2024-12-03,Joint EUR,-12.00,expense,Groceries,JUMBO AMSTELVEEN BUITE,AMSTELVEEN,,",
                "2024-12-03,Joint EUR,300.00,income,,BELASTINGDIENST,VOORSCHOT,,",
                "2024-12-03,Joint EUR,25.00,income,,ZALANDO,Return,,",
                "2024-12-03,Joint EUR,-3.40,expense,Transport,NLOVWRJVRWKXXPWJP4,WWW.OVPAY.NL,,",
                "2024-12-04,Joint EUR,3000.00,income,Salary,ACME B.V.,SALARY DECEMBER,,",
                "2024-12-04,Joint EUR,-627.04,transfer,,,Card,,T20",
                "2024-12-04,Credit card,627.04,transfer,,,,,T20",
            ]
        );
        assert_eq!(
            keywords(&checked),
            [
                json!("JUMBO"),
                Value::Null,
                Value::Null,
                json!("WWW.OVPAY.NL"),
                json!("SALARY"),
                json!("ICS"),
                Value::Null,
            ]
        );
        // Only the money in from the tax office and the shop waits for a category.
        assert_eq!(checked["errors"], 2, "{checked:#}");

        // A changed row no longer names the keyword.
        let line = checked["rows"][0]["line"].clone();
        let changes = json!([{
            "line": line, "category": { "name": "Car", "type": "expense" }, "tags": [],
        }]);
        let changed = check(&app, &content, &changes).await;
        assert_eq!(changed["rows"][0]["keyword"], Value::Null);
        assert_eq!(changed["rows"][3]["keyword"], "WWW.OVPAY.NL");

        // Imported, paying the card moves money and is no spending.
        let changes = sorting(&checked);
        let checked = check(&app, &content, &changes).await;
        assert_eq!(checked["errors"], 0, "{checked:#}");
        let body = json!({
            "fileName": "a.sta", "content": content, "changes": changes,
            "fingerprint": checked["fingerprint"],
        });
        app.post("/imports", body).await;
        assert_eq!(app.balance(card_account).await, "627.04");
        assert_eq!(app.balance(joint).await, "2682.56");
        assert_eq!(app.totals("").await[0], "EUR +3325.00 -15.40");

        // The next statement finds the payment of the card as a possible duplicate.
        let checked = check(&app, &content, &json!([])).await;
        let duplicate: Vec<&Value> = checked["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r["duplicate"])
            .collect();
        assert_eq!(duplicate[5..], [&json!(true), &json!(true)]);
        app.check().await;
    }

    #[tokio::test]
    async fn keywords_before_history() {
        let app = App::new().await;
        let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
        let household = app.category("expense", "Household").await;
        past(
            &app,
            joint,
            "2024-11-01",
            "Albert Heijn 5678",
            "expense",
            "10",
            household,
        )
        .await;
        category(&app, "expense", "Groceries", &["ALBERT HEIJN"]).await;
        category(&app, "expense", "Delivery", &["ALBERT HEIJN ONLINE"]).await;
        let sport = category(&app, "expense", "Sport", &["GYM"]).await;
        let path = format!("/categories/{sport}?version=2");
        app.ok("PATCH", &path, json!({ "archived": true })).await;
        let content = statement(
            "417164300",
            "EUR",
            ("2024-12-02", "1000.00"),
            &[
                entry("2024-12-03", "-12.00", &card("ALBERT HEIJN 1391", "DELFT")),
                entry(
                    "2024-12-03",
                    "-30.00",
                    &card("ALBERT HEIJN ONLINE", "ZAANDAM"),
                ),
                entry("2024-12-03", "-25.00", &card("GYM", "DELFT")),
            ],
        );
        let checked = check(&app, &content, &json!([])).await;
        let sorted: Vec<String> = rows(&checked)
            .iter()
            .map(|r| r.split(',').skip(3).take(2).collect::<Vec<_>>().join(" "))
            .collect();
        assert_eq!(
            sorted,
            ["expense Groceries", "expense Delivery", "expense "]
        );
        assert_eq!(checked["rows"][2]["keyword"], Value::Null);
    }

    #[tokio::test]
    async fn statements_of_tracking_accounts_keep_their_reasons() {
        let app = App::new().await;
        account(&app, "Savings", "EUR", "tracking", Some(SAVINGS)).await;
        category(&app, "expense", "Bank", &["BANK"]).await;
        category(&app, "income", "Interest", &["RENTE"]).await;
        let content = statement(
            "123456789",
            "EUR",
            ("2024-12-02", "1000.00"),
            &[
                entry(
                    "2024-12-03",
                    "-1.00",
                    &sepa("BANK", "NL44RABO0987654321", "Costs"),
                ),
                entry(
                    "2024-12-03",
                    "2.00",
                    &sepa("BANK", "NL44RABO0987654321", "RENTE"),
                ),
            ],
        );
        let checked = check(&app, &content, &json!([])).await;
        let kinds: Vec<String> = rows(&checked)
            .iter()
            .map(|r| r.split(',').nth(3).unwrap().to_owned())
            .collect();
        assert_eq!(kinds, ["costs", "interest"]);
        assert_eq!(keywords(&checked), [Value::Null, Value::Null]);
    }
}
