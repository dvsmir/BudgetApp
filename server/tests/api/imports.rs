use std::time::{Duration, Instant};

use budget::auth;
use serde_json::{Value, json};

use crate::budget::assign;
use crate::support::{App, id, login, reply, request};

const HEADER: &str = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n";

struct Setup {
    app: App,
    joint: i64,
    rubles: i64,
    brokerage: i64,
    mortgage: i64,
    groceries: i64,
}

async fn setup() -> Setup {
    let app = App::new().await;
    let s = Setup {
        joint: app.account("Joint EUR", "EUR", "onBudget", "1000").await,
        rubles: app.account("Rubles cash", "RUB", "onBudget", "0").await,
        brokerage: app
            .account("Brokerage USD", "USD", "tracking", "10000")
            .await,
        mortgage: app.account("Mortgage", "EUR", "tracking", "-100000").await,
        groceries: app.category("expense", "Groceries").await,
        app,
    };
    s.app.category("income", "Salary").await;
    s.app.account("Savings", "EUR", "onBudget", "0").await;
    s
}

fn content(body: &str) -> String {
    format!("{HEADER}{body}")
}

async fn check_with(app: &App, body: &str, include: &[u64]) -> Value {
    let file = json!({ "fileName": "test.csv", "content": content(body), "include": include });
    app.post("/imports/check", file).await
}

async fn check(app: &App, body: &str) -> Value {
    check_with(app, body, &[]).await
}

fn new_import(body: &str, include: &[u64], checked: &Value) -> Value {
    json!({
        "fileName": "test.csv", "content": content(body), "include": include,
        "fingerprint": checked["fingerprint"],
    })
}

async fn import_with(app: &App, body: &str, include: &[u64]) -> Value {
    let checked = check_with(app, body, include).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    app.post("/imports", new_import(body, include, &checked))
        .await
}

async fn import(app: &App, body: &str) -> Value {
    import_with(app, body, &[]).await
}

fn row(checked: &Value, line: u64) -> &Value {
    checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["line"] == line)
        .unwrap_or_else(|| panic!("no line {line}"))
}

/// The errors of a line, such as `Amount: An expense is below zero.`
fn errors(checked: &Value, line: u64) -> Vec<String> {
    row(checked, line)["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{}: {}",
                e["column"].as_str().unwrap(),
                e["message"].as_str().unwrap()
            )
        })
        .collect()
}

fn has_error(checked: &Value, line: u64, column: &str, text: &str) {
    let found = errors(checked, line);
    assert!(
        found
            .iter()
            .any(|e| e.starts_with(&format!("{column}: ")) && e.contains(text)),
        "line {line}, {column}, {text}: {found:?}"
    );
}

fn summary<'a>(checked: &'a Value, name: &str) -> &'a Value {
    checked["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no summary of {name}"))
}

async fn entries(app: &App, account: i64) -> Vec<Value> {
    let page = app.get(&format!("/transactions?account={account}")).await;
    page["entries"].as_array().unwrap().clone()
}

async fn count(app: &App, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(app.db.reader())
        .await
        .unwrap()
}

#[tokio::test]
async fn an_expense_and_income_with_the_summary() {
    let s = setup().await;
    let body = "2026-03-02,Joint EUR,-42.10,expense,Groceries,Albert Heijn,,,\n\
                2026-03-05,joint eur,2500.00,income,Salary,,,,\n";
    let checked = check(&s.app, body).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(checked["transactions"], 2);
    assert_eq!(checked["firstDate"], "2026-03-02");
    assert_eq!(checked["lastDate"], "2026-03-05");
    let joint = summary(&checked, "Joint EUR");
    assert_eq!(joint["transactions"], 2);
    assert_eq!(joint["income"], "2500.00");
    assert_eq!(joint["expenses"], "-42.10");
    assert_eq!(joint["balanceNow"], "1000.00");
    assert_eq!(joint["balanceAfter"], "3457.90");
    assert_eq!(row(&checked, 2)["accountId"], s.joint);
    assert_eq!(row(&checked, 2)["values"][5], "Albert Heijn");

    // Nothing is saved by a check.
    assert_eq!(s.app.balance(s.joint).await, "1000.00");
    assert_eq!(entries(&s.app, s.joint).await.len(), 1);

    let imported = import(&s.app, body).await;
    assert_eq!(imported["transactions"], 2);
    assert_eq!(s.app.balance(s.joint).await, "3457.90");
    assert_eq!(s.app.totals("").await[0], "EUR +2500.00 -42.10");
    let listed = entries(&s.app, s.joint).await;
    let expense = listed.iter().find(|e| e["amount"] == "-42.10").unwrap();
    assert_eq!(expense["payee"], "Albert Heijn");
    assert_eq!(expense["createdBy"], "Anna");
    assert_eq!(expense["lines"][0]["categoryId"], s.groceries);
    s.app.check().await;
}

#[tokio::test]
async fn rows_must_fit_their_accounts() {
    let s = setup().await;
    let old = s.app.account("Old", "EUR", "onBudget", "0").await;
    let path = format!("/accounts/{old}?version=1");
    s.app.ok("PATCH", &path, json!({ "archived": true })).await;
    let body = "2026-03-02,Joint EURO,-1,expense,Groceries,,,,\n\
                2026-03-02,Old,-1,expense,Groceries,,,,\n\
                2026-03-02,Mortgage,-1,expense,Groceries,,,,\n\
                2026-03-02,Joint EUR,5,value,,,,,\n\
                2026-03-02,Joint EUR,-1,expense,Groceries,,,,\n";
    let checked = check(&s.app, body).await;
    has_error(
        &checked,
        2,
        "Account",
        "There is no account with this name.",
    );
    has_error(&checked, 3, "Account", "archived");
    has_error(&checked, 4, "Account", "tracking account");
    has_error(&checked, 5, "Account", "Only a tracking account");
    assert!(errors(&checked, 6).is_empty());
    assert_eq!(checked["errors"], 4);

    // Errors block the import.
    let (status, _, field) = s
        .app
        .refused("POST", "/imports", new_import(body, &[], &checked))
        .await;
    assert_eq!((status, field.as_str()), (422, "content"));
    assert_eq!(s.app.balance(s.joint).await, "1000.00");
}

#[tokio::test]
async fn problems_of_the_whole_file() {
    let s = setup().await;
    for (file, text) in [
        (
            "Date,Account,Amount,Type,Catgory\n2026-01-01,A,1,income,B\n",
            "Catgory",
        ),
        ("Date,Account\n2026-01-01,A\n", "needs the columns"),
        ("Date,Account,Amount,Type\n", "no rows"),
    ] {
        let body = json!({ "fileName": "a.csv", "content": file });
        let reply = s.app.call("POST", "/imports/check", body).await;
        assert_eq!(reply.status, 422, "{file}");
        assert_eq!(reply.body["field"], "content");
        assert!(
            reply.body["message"].as_str().unwrap().contains(text),
            "{}",
            reply.body
        );
    }
    let body = json!({ "fileName": " ", "content": content("2026-01-01,A,1,income,B,,,,\n") });
    let (status, _, field) = s.app.refused("POST", "/imports/check", body).await;
    assert_eq!((status, field.as_str()), (422, "fileName"));
}

#[tokio::test]
async fn a_split_transaction() {
    let s = setup().await;
    s.app.category("expense", "Household").await;
    let body = "2026-03-04,Joint EUR,-80.00,expense,Groceries,Lidl,,,S1\n\
                2026-03-04,Joint EUR,-25.00,expense,Household,,detergent,,S1\n";
    let imported = import(&s.app, body).await;
    assert_eq!(imported["transactions"], 1);
    let listed = entries(&s.app, s.joint).await;
    let split = listed.iter().find(|e| e["amount"] == "-105.00").unwrap();
    assert_eq!(split["payee"], "Lidl");
    assert_eq!(split["note"], Value::Null);
    assert_eq!(split["lines"].as_array().unwrap().len(), 2);
    assert_eq!(split["lines"][1]["note"], "detergent");

    // A single row keeps its note on the transaction.
    import(
        &s.app,
        "2026-03-05,Joint EUR,-1,expense,Groceries,,rent,,\n",
    )
    .await;
    let listed = entries(&s.app, s.joint).await;
    let single = listed.iter().find(|e| e["amount"] == "-1.00").unwrap();
    assert_eq!(single["note"], "rent");
    assert_eq!(single["lines"][0]["note"], Value::Null);
    s.app.check().await;
}

#[tokio::test]
async fn euros_into_rubles() {
    let s = setup().await;
    let body = "2026-03-09,Joint EUR,-300.00,transfer,,,to rubles,,T7\n\
                2026-03-10,Rubles cash,27000,transfer,,,,,T7\n";
    let checked = check(&s.app, body).await;
    assert_eq!(summary(&checked, "Rubles cash")["transfers"], "27000.00");
    import(&s.app, body).await;
    assert_eq!(s.app.balance(s.joint).await, "700.00");
    assert_eq!(s.app.balance(s.rubles).await, "27000.00");
    for total in s.app.totals("").await {
        assert!(total.ends_with("+0.00 -0.00"), "{total}");
    }
    let side = &entries(&s.app, s.rubles).await[0];
    assert_eq!(side["date"], "2026-03-10");
    let transfer = s
        .app
        .get(&format!("/transfers/{}", side["transfer"]["id"]))
        .await;
    assert_eq!(transfer["from"]["accountId"], s.joint);
    assert_eq!(transfer["note"], "to rubles");
    s.app.check().await;
}

#[tokio::test]
async fn rules_of_a_transfer() {
    let s = setup().await;
    let body = "2026-03-09,Joint EUR,-3,transfer,,,,,A\n\
                2026-03-09,Joint EUR,3,transfer,,,,,A\n\
                2026-03-09,Joint EUR,-3,transfer,,,,,B\n\
                2026-03-09,Savings,-3,transfer,,,,,B\n\
                2026-03-09,Joint EUR,-3,transfer,,,,,C\n\
                2026-03-09,Savings,4,transfer,,,,,C\n\
                2026-03-09,Joint EUR,-3,transfer,,,x,,D\n\
                2026-03-09,Savings,3,transfer,,,y,,D\n\
                2026-03-09,Joint EUR,-3,transfer,Groceries,,,,E\n\
                2026-03-09,Savings,3,transfer,,,,,E\n\
                2026-03-09,Joint EUR,-3,transfer,Travel,,,,F\n\
                2026-03-09,Mortgage,3,transfer,Holiday,,,,F\n\
                2026-03-09,Joint EUR,-500,transfer,Travel,,,,G\n\
                2026-03-09,Mortgage,500,transfer,,,,,G\n";
    let checked = check(&s.app, body).await;
    for line in [2, 3] {
        has_error(&checked, line, "Account", "different accounts");
    }
    for line in [4, 5] {
        has_error(&checked, line, "Amount", "below zero and the other above");
    }
    for line in [6, 7] {
        has_error(&checked, line, "Amount", "same amount");
    }
    for line in [8, 9] {
        has_error(&checked, line, "Note", "same note");
    }
    has_error(
        &checked,
        10,
        "Category",
        "does not change what the money is for",
    );
    assert!(errors(&checked, 11).is_empty());
    for line in [12, 13] {
        has_error(&checked, line, "Category", "same category");
    }
    assert!(errors(&checked, 14).is_empty() && errors(&checked, 15).is_empty());

    // A mortgage payment with the category of one row.
    let body =
        "2026-03-09,Joint EUR,-500,transfer,Travel,,,,G\n2026-03-09,Mortgage,500,transfer,,,,,G\n";
    let checked = check(&s.app, body).await;
    assert_eq!(
        checked["newCategories"],
        json!([{ "name": "Travel", "type": "expense" }])
    );
    import(&s.app, body).await;
    let side = &entries(&s.app, s.mortgage).await[0];
    let transfer = s
        .app
        .get(&format!("/transfers/{}", side["transfer"]["id"]))
        .await;
    assert!(transfer["categoryId"].is_i64());
    assert_eq!(s.app.balance(s.mortgage).await, "-99500.00");
    s.app.check().await;
}

#[tokio::test]
async fn value_updates() {
    let s = setup().await;
    let dollars = s.app.account("Dollars", "USD", "onBudget", "1000").await;
    let checked = check(&s.app, "2026-03-31,Brokerage USD,10800.00,value,,,,,\n").await;
    assert_eq!(row(&checked, 2)["recorded"], "800.00");
    assert_eq!(summary(&checked, "Brokerage USD")["values"], "800.00");
    assert_eq!(
        summary(&checked, "Brokerage USD")["balanceAfter"],
        "10800.00"
    );
    import(&s.app, "2026-03-31,Brokerage USD,10800.00,value,,,,,\n").await;
    assert_eq!(s.app.balance(s.brokerage).await, "10800.00");

    // The rows of the same file count, also on the same date, whatever their order.
    let body = "2026-04-30,Brokerage USD,11000,value,,,,,\n\
                2026-04-30,Dollars,-200,transfer,,,,,T\n\
                2026-04-30,Brokerage USD,200,transfer,,,,,T\n";
    let checked = check(&s.app, body).await;
    assert_eq!(row(&checked, 2)["recorded"], "0.00");
    assert_eq!(checked["transactions"], 1);
    import(&s.app, body).await;
    assert_eq!(s.app.balance(s.brokerage).await, "11000.00");
    assert_eq!(s.app.balance(dollars).await, "800.00");
    // The opening balance, the first update and the transfer. The second value changed nothing.
    assert_eq!(entries(&s.app, s.brokerage).await.len(), 3);

    // Two value rows in a row: the second counts the first.
    let body =
        "2026-05-31,Brokerage USD,12000,value,,,,,\n2026-06-30,Brokerage USD,11500,value,,,,,\n";
    let checked = check(&s.app, body).await;
    assert_eq!(row(&checked, 2)["recorded"], "1000.00");
    assert_eq!(row(&checked, 3)["recorded"], "-500.00");
    import(&s.app, body).await;
    assert_eq!(s.app.balance(s.brokerage).await, "11500.00");
    for total in s.app.totals("").await {
        assert!(total.ends_with("+0.00 -0.00"), "{total}");
    }
    s.app.check().await;
}

#[tokio::test]
async fn new_categories_and_tags() {
    let s = setup().await;
    let old = s.app.category("expense", "Old stuff").await;
    s.app
        .ok(
            "PATCH",
            &format!("/categories/{old}?version=1"),
            json!({ "archived": true }),
        )
        .await;
    s.app.tag("Trip").await;
    let gone = s.app.tag("Gone").await;
    s.app
        .ok(
            "PATCH",
            &format!("/tags/{gone}?version=1"),
            json!({ "archived": true }),
        )
        .await;
    let (categories, tags) = (
        count(&s.app, "categories").await,
        count(&s.app, "tags").await,
    );

    let good = "2026-03-02,Joint EUR,-1,expense,groceries,,,,\n\
                2026-03-02,Joint EUR,-1,expense,Bikes,,,trip;New tag,\n\
                2026-03-02,Joint EUR,5,income,Bikes,,,,\n";
    let body = format!(
        "{good}2026-03-02,Joint EUR,-1,expense,Old stuff,,,,\n\
         2026-03-02,Joint EUR,-1,expense,Groceries,,,Gone,\n"
    );
    let checked = check(&s.app, &body).await;
    assert_eq!(
        checked["newCategories"],
        json!([{ "name": "Bikes", "type": "expense" }, { "name": "Bikes", "type": "income" }])
    );
    assert_eq!(checked["newTags"], json!(["New tag"]));
    assert_eq!(row(&checked, 2)["newNames"], false);
    assert_eq!(row(&checked, 3)["newNames"], true);
    has_error(&checked, 5, "Category", "This category is archived.");
    has_error(&checked, 6, "Tags", "\"Gone\" is archived");
    assert_eq!(count(&s.app, "categories").await, categories);
    assert_eq!(count(&s.app, "tags").await, tags);

    import(&s.app, good).await;
    assert_eq!(count(&s.app, "categories").await, categories + 2);
    assert_eq!(count(&s.app, "tags").await, tags + 1);
    let listed = s.app.get("/categories").await;
    let bikes = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Bikes" && c["type"] == "expense")
        .unwrap();
    assert_eq!(bikes["groupId"], Value::Null);
    s.app.check().await;
}

#[tokio::test]
async fn possible_duplicates() {
    let s = setup().await;
    let mut coffee = crate::support::simple("expense", s.joint, "2026-03-02", "3.50", s.groceries);
    coffee["payee"] = json!("CAFÉ");
    s.app.post("/transactions", coffee).await;
    let body = "2026-03-02,Joint EUR,-3.50,expense,Groceries,Café,,,\n\
                2026-03-02,Joint EUR,-3.50,expense,Groceries, café ,,,\n\
                2026-03-09,Joint EUR,-300,transfer,,,,,T\n\
                2026-03-10,Rubles cash,27000,transfer,,,,,T\n";
    let checked = check(&s.app, body).await;
    assert_eq!(checked["duplicates"], 1);
    assert_eq!(row(&checked, 2)["duplicate"], true);
    assert_eq!(row(&checked, 3)["duplicate"], false);
    assert_eq!(checked["transactions"], 2);
    assert_eq!(summary(&checked, "Joint EUR")["balanceAfter"], "693.00");
    import(&s.app, body).await;
    assert_eq!(s.app.balance(s.joint).await, "693.00");

    // The same file again adds nothing.
    let checked = check(&s.app, body).await;
    assert_eq!(checked["duplicates"], 3);
    assert_eq!(checked["transactions"], 0);
    assert_eq!(import(&s.app, body).await["transactions"], 0);
    assert_eq!(s.app.balance(s.joint).await, "693.00");

    // Unless the user includes one.
    let checked = check_with(&s.app, body, &[3]).await;
    assert_eq!(row(&checked, 3)["included"], true);
    assert_eq!(checked["transactions"], 1);
    import_with(&s.app, body, &[3]).await;
    assert_eq!(s.app.balance(s.joint).await, "689.50");
    s.app.check().await;
}

#[tokio::test]
async fn data_changed_after_the_check() {
    let s = setup().await;
    let body = "2026-03-02,Joint EUR,-42.10,expense,Groceries,Lidl,,,\n";
    let checked = check(&s.app, body).await;
    assert_eq!(
        check(&s.app, body).await["fingerprint"],
        checked["fingerprint"]
    );

    // The other person enters the expense by hand meanwhile.
    let mut expense =
        crate::support::simple("expense", s.joint, "2026-03-02", "42.10", s.groceries);
    expense["payee"] = json!("Lidl");
    s.app.post("/transactions", expense).await;
    let reply = s
        .app
        .call("POST", "/imports", new_import(body, &[], &checked))
        .await;
    assert_eq!(reply.status, 409);
    assert_eq!(reply.body["rows"][0]["duplicate"], true);
    assert_eq!(s.app.balance(s.joint).await, "957.90");
    s.app.check().await;
}

#[tokio::test]
async fn imported_transactions_are_ordinary() {
    let s = setup().await;
    auth::add_user(&s.app.db, "Boris", "secret").await.unwrap();
    let boris = login(&s.app.router, "Boris", "secret").await.ok().unwrap();
    let body = "2026-03-02,Joint EUR,-42.10,expense,Groceries,Lidl,,,\n";
    let checked = check(&s.app, body).await;
    let call = request(
        "POST",
        "/imports",
        Some(&boris),
        new_import(body, &[], &checked),
    );
    let answer = reply(
        tower::ServiceExt::oneshot(s.app.router.clone(), call)
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    let expense = entries(&s.app, s.joint)
        .await
        .into_iter()
        .find(|e| e["amount"] == "-42.10")
        .unwrap();
    assert_eq!(expense["createdBy"], "Boris");

    let food = s.app.category("expense", "Food").await;
    let path = format!("/transactions/{}?version=1", id(&expense));
    let changed = crate::support::simple("expense", s.joint, "2026-03-02", "42.10", food);
    s.app.ok("PUT", &path, changed).await;
    assert_eq!(s.app.get("/imports").await[0]["changed"], 1);
    s.app.check().await;
}

#[tokio::test]
async fn list_and_undo_imports() {
    let s = setup().await;
    let first = import(&s.app, "2026-02-01,Joint EUR,-1,expense,Groceries,,,,\n").await;
    let before = s.app.balance(s.joint).await;
    let body = "2026-03-02,Joint EUR,-10,expense,Bikes,,,Holiday,\n\
                2026-03-02,Joint EUR,-20,expense,Toys,,,,\n\
                2026-03-02,Joint EUR,-30,expense,Gifts,,,,\n\
                2026-03-03,Joint EUR,100,income,Salary,,,,\n\
                2026-03-09,Joint EUR,-500,transfer,,,,,T\n\
                2026-03-09,Mortgage,500,transfer,,,,,T\n\
                2026-03-31,Brokerage USD,10800,value,,,,,\n";
    let imported = import(&s.app, body).await;
    assert_eq!(imported["transactions"], 6);
    let listed = s.app.get("/imports").await;
    assert_eq!(listed.as_array().unwrap().len(), 2);
    assert_eq!(listed[1]["id"], first["id"], "newest first");
    assert_eq!(listed[0]["fileName"], "test.csv");
    assert_eq!(listed[0]["createdBy"], "Anna");
    assert_eq!(listed[0]["transactions"], 6);
    assert_eq!(listed[0]["changed"], 0);
    assert!(listed[0]["createdAt"].as_str().unwrap().ends_with('Z'));

    // Later, "Bikes" gets an expense by hand and "Toys" money in the budget.
    let categories = s.app.get("/categories").await;
    let find = |name: &str| {
        id(categories
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap())
    };
    s.app
        .simple("expense", s.joint, "2026-03-04", "5", find("Bikes"))
        .await;
    s.app
        .ok(
            "PUT",
            "/budget/first-month",
            json!({ "month": "2026-03", "expected": null }),
        )
        .await;
    assign(&s.app, find("Toys"), "EUR", "2026-03", "20").await;

    // And two imported entries are changed: an expense and a transfer.
    let listed = entries(&s.app, s.joint).await;
    let toys = listed.iter().find(|e| e["amount"] == "-20.00").unwrap();
    let path = format!("/transactions/{}?version=1", id(toys));
    let changed = crate::support::simple("expense", s.joint, "2026-03-02", "25", find("Toys"));
    s.app.ok("PUT", &path, changed).await;
    let side = &entries(&s.app, s.mortgage).await[0];
    let transfer = s
        .app
        .get(&format!("/transfers/{}", side["transfer"]["id"]))
        .await;
    let path = format!("/transfers/{}?version=1", transfer["id"]);
    let body = json!({ "from": transfer["from"], "to": transfer["to"], "note": "mortgage" });
    s.app.ok("PUT", &path, body).await;
    let listed = s.app.get("/imports").await;
    assert_eq!(listed[0]["changed"], 2);
    assert_eq!(listed[0]["transactions"], 6);

    let path = format!("/imports/{}", imported["id"]);
    let reply = s.app.call("DELETE", &path, Value::Null).await;
    assert_eq!(reply.status, 204);
    let left = s.app.get("/imports").await;
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(left[0]["id"], first["id"]);
    assert_eq!(
        s.app.balance(s.joint).await,
        "994.00",
        "from {before}, minus the bikes"
    );
    assert_eq!(s.app.balance(s.mortgage).await, "-100000.00");
    assert_eq!(s.app.balance(s.brokerage).await, "10000.00");
    let left: Vec<String> = s
        .app
        .get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_owned())
        .collect();
    assert!(left.contains(&"Bikes".to_owned()) && left.contains(&"Toys".to_owned()));
    assert!(!left.contains(&"Gifts".to_owned()));
    assert_eq!(s.app.get("/tags").await, json!([]));
    assert_eq!(count(&s.app, "transfers").await, 0);
    s.app.check().await;

    let reply = s.app.call("DELETE", &path, Value::Null).await;
    assert_eq!(reply.status, 404);
}

/// Ten years of a busy household: 25000 rows.
#[tokio::test]
async fn a_large_file_is_fast() {
    let s = setup().await;
    let mut body = String::new();
    for i in 0..25_000 {
        let date = format!("{}-{:02}-{:02}", 2016 + i % 10, 1 + i % 12, 1 + i % 28);
        body.push_str(&format!(
            "{date},Joint EUR,-1.{:02},expense,Groceries,Shop {},,,\n",
            i % 100,
            i % 50
        ));
    }
    let begin = Instant::now();
    let checked = check(&s.app, &body).await;
    let checking = begin.elapsed();
    assert_eq!(checked["transactions"], 25_000);
    let begin = Instant::now();
    s.app
        .post("/imports", new_import(&body, &[], &checked))
        .await;
    let importing = begin.elapsed();
    eprintln!("check {checking:?}, import {importing:?}");
    assert!(checking < Duration::from_secs(2), "check took {checking:?}");
    assert!(
        importing < Duration::from_secs(5),
        "import took {importing:?}"
    );
    s.app.check().await;
}

/// Every error case of the ledger's forms, with the same case as a row of a file. The import
/// saves in batches, so its check must report everything that the forms refuse.
#[tokio::test]
async fn the_check_reports_everything_the_ledger_refuses() {
    let s = setup().await;
    let app = &s.app;
    let old = app.account("Old", "EUR", "onBudget", "0").await;
    app.ok(
        "PATCH",
        &format!("/accounts/{old}?version=1"),
        json!({ "archived": true }),
    )
    .await;
    let old_stocks = app.account("Old stocks", "EUR", "tracking", "0").await;
    let path = format!("/accounts/{old_stocks}?version=1");
    app.ok("PATCH", &path, json!({ "archived": true })).await;
    let stale = app.category("expense", "Old stuff").await;
    app.ok(
        "PATCH",
        &format!("/categories/{stale}?version=1"),
        json!({ "archived": true }),
    )
    .await;
    let gone = app.tag("Gone").await;
    app.ok(
        "PATCH",
        &format!("/tags/{gone}?version=1"),
        json!({ "archived": true }),
    )
    .await;
    let trip = app.tag("Trip").await;
    let salary = id(app
        .get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Salary")
        .unwrap());
    let savings = id(app
        .get("/accounts")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Savings")
        .unwrap());
    let long_note = "n".repeat(2001);
    let long_payee = "p".repeat(201);
    let expense = |account: i64, amount: &str, category: i64| {
        crate::support::simple("expense", account, "2026-03-02", amount, category)
    };
    let with = |mut body: Value, path: &str, value: Value| {
        let mut target = &mut body;
        let parts: Vec<&str> = path.split('.').collect();
        for part in &parts[..parts.len() - 1] {
            target = match part.parse::<usize>() {
                Ok(index) => &mut target[index],
                Err(_) => &mut target[*part],
            };
        }
        target[*parts.last().unwrap()] = value;
        body
    };
    let lines: Vec<Value> = (0..101)
        .map(|_| json!({ "type": "expense", "amount": "1", "categoryId": s.groceries }))
        .collect();
    let many =
        json!({ "accountId": s.joint, "date": "2026-03-02", "amount": "-101", "lines": lines });
    let side = |account: i64, amount: &str| json!({ "accountId": account, "amount": amount, "date": "2026-03-02" });
    let transfer = |from: Value, to: Value| json!({ "from": from, "to": to });
    let value = |amount: &str| json!({ "date": "2026-03-02", "value": amount });
    let many_rows: String = (0..101)
        .map(|_| "2026-03-02,Joint EUR,-1,expense,Groceries,,,,M\n".to_owned())
        .collect();

    // The request the ledger refuses, and the file with the same mistake.
    let joint_value = format!("/accounts/{}/value-updates", s.joint);
    let old_value = format!("/accounts/{old_stocks}/value-updates");
    let cases: Vec<(&str, &str, Value, String)> = vec![
        ("expense in a tracking account", "/transactions", expense(s.mortgage, "1", s.groceries),
            "2026-03-02,Mortgage,-1,expense,Groceries,,,,\n".into()),
        ("archived account", "/transactions", expense(old, "1", s.groceries),
            "2026-03-02,Old,-1,expense,Groceries,,,,\n".into()),
        ("zero amount", "/transactions", with(expense(s.joint, "0", s.groceries), "amount", json!("0")),
            "2026-03-02,Joint EUR,0,expense,Groceries,,,,\n".into()),
        ("archived category", "/transactions", expense(s.joint, "1", stale),
            "2026-03-02,Joint EUR,-1,expense,Old stuff,,,,\n".into()),
        ("tags on income", "/transactions",
            with(crate::support::simple("income", s.joint, "2026-03-02", "1", salary), "lines.0.tagIds", json!([trip])),
            "2026-03-02,Joint EUR,1,income,Salary,,,Trip,\n".into()),
        ("archived tag", "/transactions", with(expense(s.joint, "1", s.groceries), "lines.0.tagIds", json!([gone])),
            "2026-03-02,Joint EUR,-1,expense,Groceries,,,Gone,\n".into()),
        ("long note", "/transactions", with(expense(s.joint, "1", s.groceries), "note", json!(long_note)),
            format!("2026-03-02,Joint EUR,-1,expense,Groceries,,{long_note},,\n")),
        ("long note of a line", "/transactions", with(expense(s.joint, "1", s.groceries), "lines.0.note", json!(long_note)),
            format!("2026-03-02,Joint EUR,-1,expense,Groceries,,{long_note},,S\n2026-03-02,Joint EUR,-1,expense,Groceries,,,,S\n")),
        ("long payee", "/transactions", with(expense(s.joint, "1", s.groceries), "payee", json!(long_payee)),
            format!("2026-03-02,Joint EUR,-1,expense,Groceries,{long_payee},,,\n")),
        ("too many lines", "/transactions", many, many_rows),
        ("transfer within one account", "/transfers", transfer(side(s.joint, "1"), side(s.joint, "1")),
            "2026-03-02,Joint EUR,-1,transfer,,,,,T\n2026-03-02,Joint EUR,1,transfer,,,,,T\n".into()),
        ("transfer of zero", "/transfers", transfer(side(s.joint, "0"), side(savings, "0")),
            "2026-03-02,Joint EUR,0,transfer,,,,,T\n2026-03-02,Savings,0,transfer,,,,,T\n".into()),
        ("transfer from an archived account", "/transfers", transfer(side(old, "1"), side(s.joint, "1")),
            "2026-03-02,Old,-1,transfer,,,,,T\n2026-03-02,Joint EUR,1,transfer,,,,,T\n".into()),
        ("unequal amounts in one currency", "/transfers", transfer(side(s.joint, "1"), side(savings, "2")),
            "2026-03-02,Joint EUR,-1,transfer,,,,,T\n2026-03-02,Savings,2,transfer,,,,,T\n".into()),
        ("category on a transfer that keeps the purpose", "/transfers",
            with(transfer(side(s.joint, "1"), side(savings, "1")), "categoryId", json!(s.groceries)),
            "2026-03-02,Joint EUR,-1,transfer,Groceries,,,,T\n2026-03-02,Savings,1,transfer,,,,,T\n".into()),
        ("archived category on a transfer", "/transfers",
            with(transfer(side(s.joint, "1"), side(s.mortgage, "1")), "categoryId", json!(stale)),
            "2026-03-02,Joint EUR,-1,transfer,Old stuff,,,,T\n2026-03-02,Mortgage,1,transfer,,,,,T\n".into()),
        ("income category on a transfer", "/transfers",
            with(transfer(side(s.joint, "1"), side(s.mortgage, "1")), "categoryId", json!(salary)),
            String::new()),
        ("value of a budget account", &joint_value, value("5"),
            "2026-03-02,Joint EUR,5,value,,,,,\n".into()),
        ("value of an archived account", &old_value, value("5"),
            "2026-03-02,Old stocks,5,value,,,,,\n".into()),
    ];
    // An income category named on a transfer is not a mistake in a file: the import creates
    // an expense category with that name, as for any category it does not know.
    let mut leaked = Vec::new();
    for (case, path, body, rows) in cases {
        let (status, _, _) = app.refused("POST", path, body).await;
        assert_eq!(status, 422, "{case}");
        if rows.is_empty() {
            continue;
        }
        let checked = check(app, &rows).await;
        if checked["errors"] == 0 {
            leaked.push(case.to_owned());
        }
    }
    assert!(leaked.is_empty(), "the check misses: {leaked:?}");
    app.check().await;
}

/// Import requests may carry a whole file, more than other requests may.
#[tokio::test]
async fn a_file_up_to_ten_megabytes() {
    let s = setup().await;
    let row = "2026-03-02,Joint EUR,-1,expense,Groceries,Some shop with a long name,,,\n";
    let rows = |megabytes: usize| row.repeat(megabytes * 1024 * 1024 / row.len());
    // Above the limit of the request, the body is not read at all, so no field is named.
    for (megabytes, status, field) in [(3, 200, None), (11, 422, Some("content")), (17, 422, None)]
    {
        let file = json!({ "fileName": "big.csv", "content": content(&rows(megabytes)) });
        let reply = s.app.call("POST", "/imports/check", file).await;
        assert_eq!(reply.status, status, "{megabytes} MB");
        if status == 422 {
            assert_eq!(reply.body["field"].as_str(), field, "{megabytes} MB");
        }
    }
}

/// The example of docs/import.md, which people and AIs follow, passes the check and imports.
#[tokio::test]
async fn the_example_of_the_documentation() {
    let app = App::new().await;
    let joint = app.account("Joint EUR", "EUR", "onBudget", "1000").await;
    let rubles = app.account("Rubles cash", "RUB", "onBudget", "0").await;
    let brokerage = app
        .account("Brokerage USD", "USD", "tracking", "10000")
        .await;
    let mortgage = app.account("Mortgage", "EUR", "tracking", "-100000").await;
    app.category("income", "Salary").await;
    app.category("expense", "Groceries").await;

    let document = std::fs::read_to_string("../docs/import.md").unwrap();
    let example = document
        .split("```csv\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("an example file in docs/import.md");
    let file = json!({ "fileName": "example.csv", "content": example });
    let checked = app.post("/imports/check", file.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(checked["transactions"], 10);
    let names = |list: &Value| {
        let mut names: Vec<String> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.get("name").unwrap_or(n).as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        names(&checked["newCategories"]),
        ["Eating out", "Household", "Housing", "Travel"]
    );
    assert_eq!(names(&checked["newTags"]), ["Holiday", "Kids"]);

    let mut body = file;
    body["fingerprint"] = checked["fingerprint"].clone();
    app.post("/imports", body).await;
    // 1000 + 3200 - 42.10 - 105 - 120 + 35 - 300 - 1250
    assert_eq!(app.balance(joint).await, "2417.90");
    assert_eq!(app.balance(rubles).await, "25500.00");
    assert_eq!(app.balance(brokerage).await, "10800.00");
    assert_eq!(app.balance(mortgage).await, "-98750.00");
    // The dividend, and the rest of the difference with the note of the value row.
    assert_eq!(
        listed_updates(&app, brokerage).await,
        [
            "2026-03-31 760.00 market - Statement of March",
            "2026-03-31 40.00 dividend Broker first quarter",
        ]
    );
    // Neither is income.
    let totals = app.totals("").await;
    assert!(
        totals
            .iter()
            .all(|t| !t.starts_with("USD") || t.ends_with("+0.00 -0.00"))
    );
    app.check().await;
}

#[tokio::test]
async fn missing_accounts_are_listed_and_never_created() {
    let s = setup().await;
    let old = s.app.account("Old", "EUR", "onBudget", "0").await;
    s.app
        .ok(
            "PATCH",
            &format!("/accounts/{old}?version=1"),
            json!({ "archived": true }),
        )
        .await;
    let accounts = s.app.get("/accounts").await.as_array().unwrap().len();
    let body = "2026-01-05,Emergency fund,-1.00,expense,Groceries,,,,\n\
                2026-01-02,emergency fund ,-2.00,,Groceries,,,,\n\
                2026-01-03,Gift card,-100,expense,Groceries,,,,\n\
                2026-01-04,Old,-1.00,expense,Groceries,,,,\n\
                2026-01-04,Joint EUR,-1.00,expense,Groceries,,,,\n";
    let checked = check(&s.app, body).await;
    assert_eq!(
        checked["missingAccounts"],
        json!([
            { "name": "Emergency fund", "rows": 2, "firstDate": "2026-01-02", "number": null,
              "currency": null, "openingBalance": null },
            { "name": "Gift card", "rows": 1, "firstDate": "2026-01-03", "number": null,
              "currency": null, "openingBalance": null },
        ])
    );
    has_error(
        &checked,
        2,
        "Account",
        "There is no account with this name.",
    );
    has_error(&checked, 5, "Account", "archived");
    // Checking creates nothing.
    assert_eq!(
        s.app.get("/accounts").await.as_array().unwrap().len(),
        accounts
    );

    // Created by the user, the account is found when the file is checked again.
    s.app
        .account("Emergency fund", "EUR", "onBudget", "0")
        .await;
    let checked = check(&s.app, body).await;
    assert_eq!(
        checked["missingAccounts"],
        json!([{ "name": "Gift card", "rows": 1, "firstDate": "2026-01-03", "number": null,
                 "currency": null, "openingBalance": null }])
    );
    assert!(errors(&checked, 2).is_empty());
    assert!(
        errors(&checked, 3)
            .iter()
            .all(|e| !e.starts_with("Account"))
    );
    has_error(
        &checked,
        4,
        "Account",
        "There is no account with this name.",
    );
}

/// Date, amount, reason, payee and note of each value update of an account, newest first.
async fn listed_updates(app: &App, account: i64) -> Vec<String> {
    let list = app.get(&format!("/accounts/{account}/value-updates")).await;
    list.as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
            let parts = [
                &u["date"],
                &u["amount"],
                &u["reason"],
                &u["payee"],
                &u["note"],
            ];
            parts.map(text).join(" ")
        })
        .collect()
}

#[tokio::test]
async fn value_changes_in_a_tracking_account() {
    let app = App::new().await;
    app.account("Joint EUR", "EUR", "onBudget", "1000").await;
    let savings = app.account("Savings", "EUR", "tracking", "5000").await;
    let body = "2026-12-31,Savings,12.34,interest,,ABN AMRO,,,\n\
                2026-12-31,Savings,5100,value,,,Statement of December,,\n\
                2026-12-15,Savings,-1.50,costs,,,,,\n\
                2026-12-20,Savings,40,dividend,,Broker,Q4,,\n\
                2026-12-21,Savings,-0.50,change,,,,,\n";
    let checked = check(&app, body).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    // The value counts the changes of the file before it, also on the same date.
    assert_eq!(row(&checked, 3)["recorded"], "49.66");
    assert_eq!(row(&checked, 2)["categoryChoice"], "reason");
    assert_eq!(row(&checked, 3)["categoryChoice"], Value::Null);
    let account = summary(&checked, "Savings");
    assert_eq!(account["values"], "100.00");
    assert_eq!(account["transactions"], 5);
    assert_eq!(account["balanceAfter"], "5100.00");
    assert_eq!(checked["transactions"], 5);

    let imported = import(&app, body).await;
    assert_eq!(imported["transactions"], 5);
    assert_eq!(app.balance(savings).await, "5100.00");
    assert_eq!(
        listed_updates(&app, savings).await,
        [
            "2026-12-31 49.66 market - Statement of December",
            "2026-12-31 12.34 interest ABN AMRO -",
            "2026-12-21 -0.50 market - -",
            "2026-12-20 40.00 dividend Broker Q4",
            "2026-12-15 -1.50 costs - -",
        ]
    );
    assert_eq!(app.totals("").await, ["EUR +0.00 -0.00"]);
    app.check().await;

    // Undo removes them all.
    let path = format!("/imports/{}", imported["id"]);
    assert_eq!(app.call("DELETE", &path, Value::Null).await.status, 204);
    assert_eq!(app.balance(savings).await, "5000.00");
    assert!(listed_updates(&app, savings).await.is_empty());
    app.check().await;
}

#[tokio::test]
async fn value_changes_in_a_bank_account() {
    let app = App::new().await;
    app.account("Joint EUR", "EUR", "onBudget", "1000").await;
    let body = "2026-12-31,Joint EUR,1,interest,,,,,\n\
                2026-12-31,Joint EUR,1,dividend,,,,,\n\
                2026-12-31,Joint EUR,-1,costs,,,,,\n\
                2026-12-31,Joint EUR,1,change,,,,,\n";
    let checked = check(&app, body).await;
    has_error(
        &checked,
        2,
        "Account",
        "Interest and dividends in an on-budget account are income.",
    );
    has_error(&checked, 3, "Account", "are income");
    has_error(
        &checked,
        4,
        "Account",
        "Costs in an on-budget account are an expense.",
    );
    has_error(
        &checked,
        5,
        "Account",
        "Only a tracking account has value changes.",
    );
    assert_eq!(checked["errors"], 4);
}

#[tokio::test]
async fn duplicates_of_value_changes() {
    let app = App::new().await;
    let savings = app.account("Savings", "EUR", "tracking", "5000").await;
    let brokerage = app.account("Brokerage", "EUR", "tracking", "1000").await;
    // Interest entered by hand, without a payee.
    let hand = json!({ "date": "2026-12-31", "change": "12.34", "reason": "interest" });
    app.post(&format!("/accounts/{savings}/value-updates"), hand)
        .await;
    // Imported interest from the broker, which is corrected to a dividend since.
    import(&app, "2026-11-30,Brokerage,40,interest,,Broker,,,\n").await;
    let list = app
        .get(&format!("/accounts/{brokerage}/value-updates"))
        .await;
    let path = format!(
        "/accounts/{brokerage}/value-updates/{}?version=1",
        list[0]["id"]
    );
    app.ok("PATCH", &path, json!({ "reason": "dividend" }))
        .await;

    let body = "2026-12-31,Savings,12.34,interest,,,,,\n\
                2026-12-31,Savings,12.34,interest,,,,,\n\
                2026-11-30,Brokerage,40,interest,, broker ,,,\n\
                2026-11-30,Brokerage,40,interest,,Other bank,,,\n\
                2026-11-29,Brokerage,40,interest,,Broker,,,\n";
    let checked = check(&app, body).await;
    let duplicates: Vec<u64> = (2..=6)
        .filter(|line| row(&checked, *line)["duplicate"] == true)
        .collect();
    // Each existing value update matches one row, whatever its reason.
    assert_eq!(duplicates, [2, 4]);
    assert_eq!(checked["duplicates"], 2);
    import(&app, body).await;
    assert_eq!(app.balance(savings).await, "5024.68");
    assert_eq!(app.balance(brokerage).await, "1120.00");

    // The same file again adds no value update.
    let checked = check(&app, body).await;
    assert_eq!(checked["duplicates"], 5);
    assert_eq!(import(&app, body).await["transactions"], 0);
    // Unless the user includes one.
    import_with(&app, body, &[2]).await;
    assert_eq!(app.balance(savings).await, "5037.02");
    app.check().await;
}
