//! Categories and tags changed on the Import page, which travel with the file.

use serde_json::{Value, json};

use crate::mt940::{
    JOINT, SAVINGS, account, card, entry, ledger, saved_csv, sepa, sorting, statement,
};
use crate::support::{App, id};

const HEADER: &str = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n";

struct Setup {
    app: App,
    joint: i64,
    groceries: i64,
    clothes: i64,
}

async fn setup() -> Setup {
    let app = App::new().await;
    let joint = app.account("Joint EUR", "EUR", "onBudget", "1000").await;
    app.account("Savings", "EUR", "onBudget", "0").await;
    app.account("Mortgage", "EUR", "tracking", "-100000").await;
    let groceries = app.category("expense", "Groceries").await;
    let clothes = app.category("expense", "Clothes").await;
    for (kind, name) in [
        ("expense", "To sort"),
        ("income", "To sort"),
        ("income", "Gifts"),
    ] {
        app.category(kind, name).await;
    }
    app.tag("Holiday").await;
    app.tag("Kids").await;
    Setup {
        app,
        joint,
        groceries,
        clothes,
    }
}

fn file(body: &str, changes: Value) -> Value {
    json!({ "fileName": "test.csv", "content": format!("{HEADER}{body}"), "changes": changes })
}

async fn check(app: &App, body: &str, changes: Value) -> Value {
    app.post("/imports/check", file(body, changes)).await
}

/// Checks and imports with the changes, and gives the id of the import.
async fn import(app: &App, body: &str, changes: Value) -> i64 {
    let checked = check(app, body, changes.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    let mut request = file(body, changes);
    request["fingerprint"] = checked["fingerprint"].clone();
    id(&app.post("/imports", request).await)
}

fn change(line: u64, category: Option<(&str, &str)>, tags: &[&str]) -> Value {
    let category = category.map(|(name, kind)| json!({ "name": name, "type": kind }));
    json!({ "line": line, "category": category, "tags": tags })
}

fn row(checked: &Value, line: u64) -> &Value {
    checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["line"] == line && r["added"] == false)
        .unwrap_or_else(|| panic!("no line {line}"))
}

fn errors(row: &Value) -> Vec<String> {
    row["errors"]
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

/// The type, category and tags of a row, as its values have them.
fn sorted(row: &Value) -> [&str; 3] {
    [3, 4, 7].map(|at| row["values"][at].as_str().unwrap())
}

async fn refused(app: &App, body: &str, changes: Value) -> String {
    let (status, _, field) = app
        .refused("POST", "/imports/check", file(body, changes))
        .await;
    assert_eq!(status, 422);
    field
}

async fn line_of(app: &App, account: i64, amount: &str) -> Value {
    let page = app.get(&format!("/transactions?account={account}")).await;
    let entry = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["amount"] == amount)
        .unwrap_or_else(|| panic!("no entry of {amount}: {page:#}"))
        .clone();
    entry["lines"][0].clone()
}

async fn category_named(app: &App, kind: &str, name: &str) -> Option<i64> {
    let listed = app.get("/categories").await;
    listed
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name && c["type"] == kind)
        .map(id)
}

const SHOPPING: &str = "2026-03-02,Joint EUR,-42.10,expense,To sort,ALBERT HEIJN 1234,,,\n\
                        2026-03-03,Joint EUR,35.00,income,To sort,ZALANDO,,,\n\
                        2026-03-04,Joint EUR,12.00,refund,Clothes,ZALANDO,,Kids,\n\
                        2026-03-05,Mortgage,-99000,value,,,,,\n";

#[tokio::test]
async fn changes_name_rows_that_can_change() {
    let s = setup().await;
    let field = |at: usize, name: &str| format!("changes[{at}].{name}");

    assert_eq!(
        refused(
            &s.app,
            SHOPPING,
            json!([change(9, Some(("Groceries", "expense")), &[])])
        )
        .await,
        field(0, "line")
    );
    // The header is not a row.
    assert_eq!(
        refused(
            &s.app,
            SHOPPING,
            json!([change(1, Some(("Groceries", "expense")), &[])])
        )
        .await,
        field(0, "line")
    );
    assert_eq!(
        refused(&s.app, SHOPPING, json!([change(5, None, &[])])).await,
        field(0, "line")
    );
    let twice = json!([
        change(2, Some(("Groceries", "expense")), &[]),
        change(2, None, &[])
    ]);
    assert_eq!(refused(&s.app, SHOPPING, twice).await, field(1, "line"));
    assert_eq!(
        refused(
            &s.app,
            SHOPPING,
            json!([change(2, Some(("Gifts", "income")), &[])])
        )
        .await,
        field(0, "category")
    );
    assert_eq!(
        refused(
            &s.app,
            SHOPPING,
            json!([change(2, Some(("A", "expense")), &["a;b"])])
        )
        .await,
        field(0, "tags")
    );
    let unknown = json!([{ "line": 2, "category": null, "tags": [], "payee": "x" }]);
    assert_eq!(
        s.app
            .call("POST", "/imports/check", file(SHOPPING, unknown))
            .await
            .status,
        422
    );

    // Without changes, the check is that of before.
    let mut plain = file(SHOPPING, json!([]));
    plain.as_object_mut().unwrap().remove("changes");
    let before = s.app.post("/imports/check", plain).await;
    assert_eq!(check(&s.app, SHOPPING, json!([])).await, before);
    for row in before["rows"].as_array().unwrap() {
        assert_eq!(row["original"], Value::Null);
    }
}

#[tokio::test]
async fn a_change_on_the_line_of_an_added_side_changes_the_entry() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    account(
        &app,
        "Brokerage",
        "EUR",
        "tracking",
        Some("NL55INGB0001234567"),
    )
    .await;
    let text = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[entry(
            "2024-12-03",
            "-500.00",
            &sepa("ME", "NL55INGB0001234567", "Invest"),
        )],
    );
    let body = |changes: Value| json!({ "fileName": "a.sta", "content": text, "changes": changes });
    let checked = app.post("/imports/check", body(json!([]))).await;
    let line = checked["rows"][0]["line"].as_u64().unwrap();
    assert_eq!(checked["rows"][1]["added"], true);
    assert_eq!(checked["rows"][1]["line"], line);

    let changes = json!([change(line, Some(("Investments", "expense")), &[])]);
    let checked = app.post("/imports/check", body(changes)).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(checked["rows"][0]["values"][4], "Investments");
    assert_eq!(checked["rows"][0]["original"][4], "");
    assert_eq!(checked["rows"][1]["values"][4], "");
    assert_eq!(checked["rows"][1]["original"], Value::Null);
    assert_eq!(
        checked["newCategories"],
        json!([{ "name": "Investments", "type": "expense" }])
    );
}

#[tokio::test]
async fn change_the_category_and_tags_of_rows() {
    let s = setup().await;
    let body = &SHOPPING[..SHOPPING.rfind("2026-03-05").unwrap()];
    let changes = json!([
        change(2, Some(("Groceries", "expense")), &["Holiday"]),
        change(3, Some(("Clothes", "expense")), &[]),
        change(4, Some(("Gifts", "income")), &[]),
    ]);
    let checked = check(&s.app, body, changes.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(
        sorted(row(&checked, 2)),
        ["expense", "Groceries", "Holiday"]
    );
    let original: Vec<&str> = row(&checked, 2)["original"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(original[4], "To sort");
    assert_eq!(original[7], "");
    // Money back from a shop is a refund, and a refund in an income category is income.
    assert_eq!(sorted(row(&checked, 3)), ["refund", "Clothes", ""]);
    assert_eq!(sorted(row(&checked, 4)), ["income", "Gifts", ""]);
    assert_eq!(checked["newCategories"], json!([]));
    assert_eq!(checked["newTags"], json!([]));
    let summary = &checked["accounts"][0];
    assert_eq!(summary["refunds"], "35.00");
    assert_eq!(summary["income"], "12.00");

    import(&s.app, body, changes).await;
    let expense = line_of(&s.app, s.joint, "-42.10").await;
    assert_eq!(expense["categoryId"], s.groceries);
    let tags = s.app.get("/tags").await;
    let holiday = tags
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "Holiday")
        .unwrap();
    assert_eq!(expense["tagIds"], json!([id(holiday)]));
    let refund = line_of(&s.app, s.joint, "35.00").await;
    assert_eq!(refund["type"], "refund");
    assert_eq!(refund["categoryId"], s.clothes);
    let income = line_of(&s.app, s.joint, "12.00").await;
    assert_eq!(income["type"], "income");
    assert_eq!(income["tagIds"], json!([]));
    s.app.check().await;
}

#[tokio::test]
async fn a_change_follows_the_rules_of_the_file() {
    let s = setup().await;
    // Tags on income, as a file would have them.
    let checked = check(
        &s.app,
        SHOPPING,
        json!([change(4, Some(("Gifts", "income")), &["Kids"])]),
    )
    .await;
    let file = check(
        &s.app,
        "2026-03-04,Joint EUR,12.00,income,Gifts,ZALANDO,,Kids,\n",
        json!([]),
    )
    .await;
    assert_eq!(errors(row(&checked, 4)), errors(row(&file, 2)));
    assert_eq!(
        errors(row(&checked, 4)),
        ["Tags: Only expenses and refunds have tags."]
    );
    // No category for an expense.
    let checked = check(&s.app, SHOPPING, json!([change(2, None, &[])])).await;
    assert_eq!(errors(row(&checked, 2)), ["Category: Enter a category."]);
    // A transfer between two budget accounts in one currency.
    let transfer =
        "2026-03-06,Joint EUR,-100,transfer,,,,,T1\n2026-03-06,Savings,100,transfer,,,,,T1\n";
    let checked = check(
        &s.app,
        transfer,
        json!([change(2, Some(("Groceries", "expense")), &[])]),
    )
    .await;
    assert_eq!(
        errors(row(&checked, 2)),
        ["Category: This transfer does not change what the money is for, so it has no category."]
    );
    // The same values as the file are no change.
    let checked = check(
        &s.app,
        SHOPPING,
        json!([change(2, Some(("To sort", "expense")), &[])]),
    )
    .await;
    assert_eq!(row(&checked, 2)["original"], Value::Null);
}

#[tokio::test]
async fn an_archived_category_is_fixed_on_the_page() {
    let s = setup().await;
    let old = s.app.category("expense", "Old stuff").await;
    s.app
        .ok(
            "PATCH",
            &format!("/categories/{old}?version=1"),
            json!({ "archived": true }),
        )
        .await;
    let body = "2026-03-02,Joint EUR,-42.10,expense,Old stuff,Lidl,,,\n";
    let checked = check(&s.app, body, json!([])).await;
    assert_eq!(checked["errors"], 1);
    assert_eq!(
        errors(row(&checked, 2)),
        ["Category: This category is archived."]
    );
    let changes = json!([change(2, Some(("Groceries", "expense")), &[])]);
    assert_eq!(check(&s.app, body, changes.clone()).await["errors"], 0);
    import(&s.app, body, changes).await;
    assert_eq!(
        line_of(&s.app, s.joint, "-42.10").await["categoryId"],
        s.groceries
    );
}

#[tokio::test]
async fn new_names_typed_on_the_page() {
    let s = setup().await;
    let body = "2026-03-02,Joint EUR,-42.10,expense,To sort,BIKE SHOP,,,\n\
                2026-03-03,Joint EUR,-10.00,expense,To sort,LIDL,,,\n";
    let changes = json!([
        change(2, Some(("Bikes", "expense")), &["Cycling"]),
        change(3, Some(("groceries", "expense")), &["holiday"]),
    ]);
    let checked = check(&s.app, body, changes.clone()).await;
    assert_eq!(
        checked["newCategories"],
        json!([{ "name": "Bikes", "type": "expense" }])
    );
    assert_eq!(checked["newTags"], json!(["Cycling"]));
    assert_eq!(row(&checked, 2)["newNames"], true);
    assert_eq!(row(&checked, 3)["newNames"], false);
    // Nothing is created by a check.
    assert_eq!(category_named(&s.app, "expense", "Bikes").await, None);

    let first = import(&s.app, body, changes.clone()).await;
    let bikes = category_named(&s.app, "expense", "Bikes")
        .await
        .expect("created");
    assert_eq!(
        line_of(&s.app, s.joint, "-42.10").await["categoryId"],
        bikes
    );
    assert_eq!(
        line_of(&s.app, s.joint, "-10.00").await["categoryId"],
        s.groceries
    );
    s.app
        .ok("DELETE", &format!("/imports/{first}"), Value::Null)
        .await;
    assert_eq!(category_named(&s.app, "expense", "Bikes").await, None);
    let tags = s.app.get("/tags").await;
    assert!(
        tags.as_array()
            .unwrap()
            .iter()
            .all(|t| t["name"] != "Cycling")
    );

    // Kept when something else uses it.
    let second = import(&s.app, body, changes).await;
    let bikes = category_named(&s.app, "expense", "Bikes").await.unwrap();
    s.app
        .post(
            "/transactions",
            crate::support::simple("expense", s.joint, "2026-03-09", "5.00", bikes),
        )
        .await;
    s.app
        .ok("DELETE", &format!("/imports/{second}"), Value::Null)
        .await;
    assert_eq!(
        category_named(&s.app, "expense", "Bikes").await,
        Some(bikes)
    );
    s.app.check().await;
}

#[tokio::test]
async fn what_each_row_can_get() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    account(
        &app,
        "Brokerage",
        "EUR",
        "tracking",
        Some("NL55INGB0001234567"),
    )
    .await;
    let text = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[
            entry(
                "2024-12-03",
                "-42.10",
                &card("ALBERT HEIJN 1234", "AMSTERDAM"),
            ),
            entry(
                "2024-12-03",
                "35.00",
                &sepa("Zalando SE", "NL44RABO0987654321", "Retour"),
            ),
            entry("2024-12-03", "-100.00", &sepa("ME", SAVINGS, "Saving")),
            entry(
                "2024-12-03",
                "-200.00",
                &sepa("ME", "NL55INGB0001234567", "Invest"),
            ),
        ],
    );
    let checked = app
        .post(
            "/imports/check",
            json!({ "fileName": "a.sta", "content": text }),
        )
        .await;
    let rows = checked["rows"].as_array().unwrap();
    let choices: Vec<&Value> = rows.iter().map(|r| &r["categoryChoice"]).collect();
    assert_eq!(
        choices,
        [
            &json!("expense"),
            &json!("both"),
            &Value::Null,
            &Value::Null,
            &json!("transfer"),
            &Value::Null,
        ],
        "{checked:#}"
    );
    let keys: Vec<&Value> = rows.iter().map(|r| &r["payeeKey"]).collect();
    assert_eq!(keys[0], "albert heijn");
    assert_eq!(keys[1], "zalando se");
    assert_eq!(keys[2], &Value::Null);

    let s = setup().await;
    let checked = check(&s.app, SHOPPING, json!([])).await;
    assert_eq!(row(&checked, 4)["categoryChoice"], "both");
    assert_eq!(row(&checked, 5)["categoryChoice"], Value::Null);
    assert_eq!(row(&checked, 5)["payeeKey"], Value::Null);
}

#[tokio::test]
async fn the_check_after_a_change() {
    let s = setup().await;
    let sport = s.app.category("expense", "Sport").await;
    let body = "2026-03-02,Joint EUR,-42.10,expense,To sort,DECATHLON,,,\n";
    let plain = check(&s.app, body, json!([])).await;
    let changes = json!([change(2, Some(("Sport", "expense")), &[])]);
    let changed = check(&s.app, body, changes.clone()).await;
    assert_ne!(changed["fingerprint"], plain["fingerprint"]);
    assert_eq!(
        check(&s.app, body, changes.clone()).await["fingerprint"],
        changed["fingerprint"]
    );
    let other = json!([change(2, Some(("Groceries", "expense")), &[])]);
    assert_ne!(
        check(&s.app, body, other).await["fingerprint"],
        changed["fingerprint"]
    );

    // The other person archives "Sport" meanwhile.
    s.app
        .ok(
            "PATCH",
            &format!("/categories/{sport}?version=1"),
            json!({ "archived": true }),
        )
        .await;
    let mut request = file(body, changes);
    request["fingerprint"] = changed["fingerprint"].clone();
    let reply = s.app.call("POST", "/imports", request).await;
    assert_eq!(reply.status, 409);
    assert_eq!(
        errors(row(&reply.body, 2)),
        ["Category: This category is archived."]
    );
    assert_eq!(s.app.balance(s.joint).await, "1000.00");
    s.app.check().await;
}

/// The made-up export of tests/fixtures, sorted on the Import page and saved as CSV, imports
/// the same transactions as the sorted statement.
#[tokio::test]
async fn the_saved_csv_of_a_sorted_statement() {
    let content = include_str!("../fixtures/abn-amro.sta");
    let (from_statement, from_csv) = (App::new().await, App::new().await);
    for app in [&from_statement, &from_csv] {
        account(app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
        account(app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    }
    let body =
        |changes: &Value| json!({ "fileName": "a.sta", "content": content, "changes": changes });
    let checked = from_statement
        .post("/imports/check", body(&json!([])))
        .await;
    let by_payee = [
        ("albert heijn", ("Groceries", "expense"), vec!["Holiday"]),
        ("acme b v", ("Salary", "income"), vec![]),
        ("polder energie b v", ("Energy", "expense"), vec![]),
    ];
    let mut changes = vec![];
    for row in checked["rows"].as_array().unwrap() {
        if let Some((_, category, tags)) =
            by_payee.iter().find(|(key, _, _)| row["payeeKey"] == *key)
        {
            changes.push(change(row["line"].as_u64().unwrap(), Some(*category), tags));
        }
    }
    assert_eq!(changes.len(), 4);
    // The other rows without history go to "Shops" and "Gifts".
    let rest = sorting(
        &from_statement
            .post("/imports/check", body(&json!(changes)))
            .await,
    );
    changes.extend(rest.as_array().unwrap().iter().cloned());
    let changes = json!(changes);

    let checked = from_statement.post("/imports/check", body(&changes)).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    let mut request = body(&changes);
    request["fingerprint"] = checked["fingerprint"].clone();
    from_statement.post("/imports", request).await;

    let csv = saved_csv(&checked);
    assert_eq!(csv.matches(",Groceries,").count(), 2);
    assert!(csv.contains(",income,Salary,ACME B.V.,"));
    let csv = json!({ "fileName": "a.csv", "content": csv });
    let checked = from_csv.post("/imports/check", csv.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    let mut request = csv;
    request["fingerprint"] = checked["fingerprint"].clone();
    from_csv.post("/imports", request).await;

    assert_eq!(ledger(&from_csv).await, ledger(&from_statement).await);
    let tags = from_csv.get("/tags").await;
    assert_eq!(tags[0]["name"], "Holiday");
    from_csv.check().await;
}

fn reason(line: u64, reason: &str) -> Value {
    json!({ "line": line, "reason": reason })
}

const BROKER: &str = "2026-03-01,Mortgage,40,interest,,Broker,,,\n\
                      2026-03-02,Mortgage,-2,costs,,Broker,,,\n\
                      2026-03-03,Joint EUR,-5,expense,Groceries,Shop,,,\n";

#[tokio::test]
async fn the_reason_of_a_value_change() {
    let s = setup().await;
    // Without reasons, the file checks as before.
    let checked = check(&s.app, BROKER, json!([])).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(row(&checked, 2)["categoryChoice"], "reason");
    // A dividend fits money in, not money out, and no other row.
    let fits = [2, 3, 4].map(|line| row(&checked, line)["dividendFits"].clone());
    assert_eq!(fits, [true, false, false]);
    assert_eq!(row(&checked, 2)["original"], Value::Null);

    let checked = check(&s.app, BROKER, json!([reason(2, "dividend")])).await;
    assert_eq!(sorted(row(&checked, 2)), ["dividend", "", ""]);
    assert_eq!(row(&checked, 2)["original"][3], "interest");
    // The same reason as in the file is no change.
    let checked = check(&s.app, BROKER, json!([reason(3, "costs")])).await;
    assert_eq!(row(&checked, 3)["original"], Value::Null);

    import(
        &s.app,
        BROKER,
        json!([reason(2, "dividend"), reason(3, "market")]),
    )
    .await;
    let mortgage = s.app.get("/accounts").await;
    let mortgage = mortgage
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Mortgage")
        .map(id)
        .unwrap();
    let list = s
        .app
        .get(&format!("/accounts/{mortgage}/value-updates"))
        .await;
    let reasons: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|u| &u["reason"])
        .collect();
    assert_eq!(reasons, ["market", "dividend"]);
    s.app.check().await;
}

#[tokio::test]
async fn reasons_that_do_not_fit() {
    let s = setup().await;
    for (changes, field) in [
        // A dividend on money out.
        (json!([reason(3, "dividend")]), "changes[0].reason"),
        (json!([reason(4, "interest")]), "changes[0].reason"),
        (json!([reason(2, "gift")]), "body"),
        (
            json!([{ "line": 2, "reason": "costs", "tags": ["Holiday"] }]),
            "changes[0].tags",
        ),
        (
            json!([{ "line": 2, "category": { "name": "Groceries", "type": "expense" } }]),
            "changes[0].category",
        ),
    ] {
        let found = s
            .app
            .call("POST", "/imports/check", file(BROKER, changes.clone()))
            .await;
        assert_eq!(found.status, 422, "{changes}");
        if field != "body" {
            assert_eq!(refused(&s.app, BROKER, changes).await, field);
        }
    }
}
