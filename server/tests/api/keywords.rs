//! Keywords of categories and accounts, and the file of all keywords.

use serde_json::{Value, json};

use crate::support::App;

async fn category_named(app: &App, kind: &str, name: &str) -> Value {
    app.get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == kind && c["name"] == name)
        .unwrap_or_else(|| panic!("no {kind} category {name}"))
        .clone()
}

async fn account_named(app: &App, name: &str) -> Value {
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

async fn load(app: &App, content: &str, apply: bool) -> Value {
    app.post(
        "/keywords/csv",
        json!({ "content": content, "apply": apply }),
    )
    .await
}

async fn saved(app: &App) -> String {
    app.get("/keywords/csv").await["content"]
        .as_str()
        .unwrap()
        .to_owned()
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
        "Type,Name,Keywords\nexpense,Food,ALBERT HEIJN; JUMBO; VOMAR\n"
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
    assert_eq!(saved(&app).await, "Type,Name,Keywords\n");
}

#[tokio::test]
async fn a_file_of_keywords() {
    let app = App::new().await;
    app.category("expense", "Groceries").await;
    app.category("income", "Salary").await;
    let clothes = app.category("expense", "Clothes").await;
    app.account("Credit card", "EUR", "onBudget", "0").await;
    let path = format!("/categories/{clothes}?version=1");
    app.ok("PATCH", &path, json!({ "keywords": ["ZARA"] }))
        .await;
    // An archived category is allowed.
    let sport = app.category("expense", "Sport").await;
    let path = format!("/categories/{sport}?version=1");
    app.ok("PATCH", &path, json!({ "archived": true })).await;

    let content = "Type,Name,Keywords\n\
                   expense,groceries,ALBERT HEIJN; JUMBO;\n\
                   \n\
                   income,Salary,SALARY\n\
                   account,Credit card,ICS\n\
                   expense,Sport,GYM\n";
    // Checked first, nothing changes.
    let checked = load(&app, content, false).await;
    assert_eq!(
        checked,
        json!({ "errors": [], "changed": 4, "cleared": 1, "applied": false })
    );
    assert_eq!(
        category_named(&app, "expense", "Clothes").await["keywords"],
        json!(["ZARA"])
    );

    let loaded = load(&app, content, true).await;
    assert_eq!(loaded["applied"], true);
    let groceries = category_named(&app, "expense", "Groceries").await;
    assert_eq!(groceries["keywords"], json!(["ALBERT HEIJN", "JUMBO"]));
    assert_eq!(groceries["version"], 2);
    let clothes = category_named(&app, "expense", "Clothes").await;
    assert_eq!(clothes["keywords"], json!([]));
    assert_eq!(clothes["version"], 3);
    assert_eq!(
        account_named(&app, "Credit card").await["keywords"],
        json!(["ICS"])
    );
    // Loading the same file again changes nothing.
    let again = load(&app, content, true).await;
    assert_eq!(
        again,
        json!({ "errors": [], "changed": 0, "cleared": 0, "applied": true })
    );
    assert_eq!(
        category_named(&app, "expense", "Groceries").await["version"],
        2
    );
    app.check().await;
}

#[tokio::test]
async fn a_file_with_errors_changes_nothing() {
    let app = App::new().await;
    let mut content = String::from("Type,Name,Keywords\n");
    for n in 1..=10 {
        app.category("expense", &format!("Shop {n}")).await;
        content.push_str(&format!("expense,Shop {n},SHOP{n}\n"));
    }
    content.push_str("expense,Eetwaren,AH\n");
    let loaded = load(&app, &content, true).await;
    assert_eq!(
        loaded,
        json!({
            "errors": [{
                "line": 12, "column": "Name",
                "message": "There is no expense category \u{201c}Eetwaren\u{201d}.",
            }],
            "changed": 10, "cleared": 0, "applied": false,
        })
    );
    assert_eq!(saved(&app).await, "Type,Name,Keywords\n");

    // An error in each column.
    let content = "Keywords,Name,Type\n\
                   X,Shop 1,shop\n\
                   X,,expense\n\
                   X,Shop 2,income\n\
                   X;x,Shop 3,expense\n\
                   Y,Shop 4,expense\n\
                   Z,Shop 4,expense\n\
                   \"A \"\"B\"\"\",Shop 5,expense\n";
    let errors: Vec<String> = load(&app, content, false).await["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| format!("{} {} {}", e["line"], e["column"], e["message"]))
        .collect();
    assert_eq!(
        errors,
        [
            "2 \"Type\" \"Write the type as expense, income or account.\"",
            "3 \"Name\" \"Write the name of the expense category.\"",
            "4 \"Name\" \"There is no income category \u{201c}Shop 2\u{201d}.\"",
            "5 \"Keywords\" \"The category has the keyword \u{201c}x\u{201d} already.\"",
            "7 \"Name\" \"This expense category is on line 6 already.\"",
        ]
    );

    let header = load(&app, "Category,Words\nShop 1,X\n", true).await;
    assert_eq!(
        header["errors"][0]["message"],
        "The first line names the columns Type, Name and Keywords."
    );
    assert_eq!(load(&app, "", true).await["errors"][0]["line"], 1);
}

#[tokio::test]
async fn keywords_are_saved_and_loaded_again() {
    let app = App::new().await;
    for (kind, name, keywords) in [
        ("expense", "Groceries", vec!["ALBERT HEIJN", "JUMBO"]),
        (
            "expense",
            "Eating out",
            vec!["MCDONALD", "\"QUOTED\", WITH COMMA"],
        ),
        ("income", "Salary", vec!["SALARY"]),
    ] {
        let id = app.category(kind, name).await;
        let path = format!("/categories/{id}?version=1");
        app.ok("PATCH", &path, json!({ "keywords": keywords }))
            .await;
    }
    let card = app.account("Credit card", "EUR", "onBudget", "0").await;
    let path = format!("/accounts/{card}?version=1");
    app.ok("PATCH", &path, json!({ "keywords": ["ICS"] })).await;
    let before = saved(&app).await;
    // Expenses, then income, in the order of the Categories page, then accounts.
    assert_eq!(
        before,
        "Type,Name,Keywords\n\
         expense,Groceries,ALBERT HEIJN; JUMBO\n\
         expense,Eating out,\"MCDONALD; \"\"QUOTED\"\", WITH COMMA\"\n\
         income,Salary,SALARY\n\
         account,Credit card,ICS\n"
    );

    let groceries = category_named(&app, "expense", "Groceries").await;
    give(&app, "categories", &groceries, &["LIDL"]).await;
    let card = account_named(&app, "Credit card").await;
    give(&app, "accounts", &card, &[]).await;
    let loaded = load(&app, &before, true).await;
    assert_eq!(loaded["changed"], 2);
    assert_eq!(saved(&app).await, before);
}

/// The example of docs/import.md loads into an app with the categories and accounts it names.
#[tokio::test]
async fn the_example_of_the_docs_loads() {
    let document = std::fs::read_to_string("../docs/import.md").unwrap();
    let example = document
        .split("```csv keywords\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("an example file of keywords in docs/import.md");
    let app = App::new().await;
    for name in ["Groceries", "Delivery", "Transport"] {
        app.category("expense", name).await;
    }
    app.category("income", "Salary").await;
    app.account("Credit card", "EUR", "onBudget", "0").await;

    let loaded = load(&app, example, true).await;
    assert_eq!(
        loaded,
        json!({ "errors": [], "changed": 5, "cleared": 0, "applied": true })
    );
    assert_eq!(
        category_named(&app, "expense", "Groceries").await["keywords"],
        json!(["ALBERT HEIJN", "JUMBO", "LIDL"])
    );
    assert_eq!(
        account_named(&app, "Credit card").await["keywords"],
        json!(["ICS"])
    );
    // Saved again, it is the same file.
    assert_eq!(saved(&app).await, example);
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
