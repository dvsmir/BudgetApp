//! Importing MT940 statements as ABN AMRO exports them. All statements here are made up.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::support::{App, id};

/// An amount as MT940 writes it: `-42.10` is `42,10` and `1000` is `1000,`.
pub fn comma(amount: &str) -> String {
    let amount = amount.trim_start_matches('-');
    if amount.contains('.') {
        amount.replace('.', ",")
    } else {
        format!("{amount},")
    }
}

/// The line of a balance, such as `C241202EUR120,00` for `("2024-12-02", "120.00")`.
pub fn balance(currency: &str, (date, amount): (&str, &str)) -> String {
    let mark = if amount.starts_with('-') { "D" } else { "C" };
    let date = date.replace('-', "");
    let amount = comma(amount);
    format!("{mark}{}{currency}{amount}", &date[2..])
}

/// An entry with its description, such as `("2024-12-03", "-42.10", card("SHOP", "CITY"))`.
pub fn entry(date: &str, amount: &str, description: &[String]) -> String {
    let mark = if amount.starts_with('-') { "D" } else { "C" };
    let date = date.replace('-', "");
    let amount = comma(amount);
    let mut text = format!(
        ":61:{}{}{mark}{amount}N658NONREF\r\n",
        &date[2..],
        &date[4..]
    );
    if !description.is_empty() {
        text.push_str(&format!(":86:{}\r\n", description.join("\r\n")));
    }
    text
}

pub fn card(shop: &str, place: &str) -> Vec<String> {
    vec![
        format!("BEA, BETAALPAS                   {shop},PAS123"),
        format!("NR:AB123456, 03.12.24/14:33      {place}"),
    ]
}

pub fn sepa(name: &str, iban: &str, note: &str) -> Vec<String> {
    vec![format!(
        "/TRTP/SEPA OVERBOEKING/IBAN/{iban}/BIC/ABNANL2A/NAME/{name}/REMI/{note}/EREF/NOTPROVIDED"
    )]
}

/// A statement of one account. Its closing balance is the opening one plus the entries.
pub fn statement(
    number: &str,
    currency: &str,
    opening: (&str, &str),
    entries: &[String],
) -> String {
    let cents = |amount: &str| (amount.parse::<f64>().unwrap() * 100.0).round() as i64;
    let sum: i64 = entries
        .iter()
        .map(|e| {
            let amount = &e[e.find(['C', 'D']).unwrap()..];
            let digits: String = amount[1..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == ',')
                .collect();
            let value = cents(&digits.replace(',', "."));
            if amount.starts_with('D') {
                -value
            } else {
                value
            }
        })
        .sum::<i64>()
        + cents(opening.1);
    let closing_date = entries
        .last()
        .map(|e| format!("20{}-{}-{}", &e[4..6], &e[6..8], &e[8..10]))
        .unwrap_or_else(|| opening.0.to_owned());
    let closing = format!(
        "{}{}.{:02}",
        if sum < 0 { "-" } else { "" },
        sum.abs() / 100,
        sum.abs() % 100
    );
    format!(
        "ABNANL2A\r\n940\r\nABNANL2A\r\n:20:ABN AMRO BANK NV\r\n:25:{number}\r\n:28:00000/1\r\n:60F:{}\r\n{}:62F:{}\r\n-\r\n",
        balance(currency, opening),
        entries.concat(),
        balance(currency, (&closing_date, &closing))
    )
}

pub const JOINT: &str = "NL91ABNA0417164300";
pub const SAVINGS: &str = "NL02ABNA0123456789";

pub async fn account(
    app: &App,
    name: &str,
    currency: &str,
    kind: &str,
    number: Option<&str>,
) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind, "openingBalance": "0",
        "openingDate": "2024-01-01", "bankNumber": number,
    });
    id(&app.post("/accounts", body).await)
}

async fn check_changed(app: &App, content: &str, include: &[u64], changes: &Value) -> Value {
    let file = json!({
        "fileName": "MT940241203.STA", "content": content, "include": include, "changes": changes,
    });
    app.post("/imports/check", file).await
}

async fn check_with(app: &App, content: &str, include: &[u64]) -> Value {
    check_changed(app, content, include, &json!([])).await
}

/// Changes that sort each row waiting for a category: money out into the expense category
/// "Shops", money in into the income category "Gifts".
pub fn sorting(checked: &Value) -> Value {
    let waiting = checked["rows"].as_array().unwrap().iter().filter(|r| {
        r["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["column"] == "Category" && e["message"] == "Choose a category.")
    });
    let changes: Vec<Value> = waiting
        .map(|r| {
            let category = if r["values"][2].as_str().unwrap().starts_with('-') {
                json!({ "name": "Shops", "type": "expense" })
            } else {
                json!({ "name": "Gifts", "type": "income" })
            };
            json!({ "line": r["line"], "category": category, "tags": [] })
        })
        .collect();
    json!(changes)
}

async fn check(app: &App, content: &str) -> Value {
    check_with(app, content, &[]).await
}

/// Checks and imports, after sorting the rows that wait for a category.
async fn import_with(app: &App, content: &str, include: &[u64]) -> Value {
    let changes = sorting(&check_with(app, content, include).await);
    let checked = check_changed(app, content, include, &changes).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    let body = json!({
        "fileName": "MT940241203.STA", "content": content, "include": include,
        "changes": changes, "fingerprint": checked["fingerprint"],
    });
    app.post("/imports", body).await
}

async fn import(app: &App, content: &str) -> Value {
    import_with(app, content, &[]).await
}

/// The values of the rows, joined by commas, in the order of the check.
pub fn rows(checked: &Value) -> Vec<String> {
    checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let values: Vec<&str> = r["values"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            values.join(",")
        })
        .collect()
}

fn errors(checked: &Value, at: usize) -> Vec<String> {
    checked["rows"][at]["errors"]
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

fn summary<'a>(checked: &'a Value, name: &str) -> &'a Value {
    checked["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no summary of {name}: {checked:#}"))
}

/// Adds a transaction with a payee and one line.
pub async fn past(
    app: &App,
    account: i64,
    date: &str,
    payee: &str,
    kind: &str,
    amount: &str,
    category: i64,
) {
    let sign = if kind == "expense" { "-" } else { "" };
    let body = json!({
        "accountId": account, "date": date, "amount": format!("{sign}{amount}"), "payee": payee,
        "lines": [{ "type": kind, "amount": amount, "categoryId": category }],
    });
    app.post("/transactions", body).await;
}

#[tokio::test]
async fn files_are_read_by_their_content() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let abn = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[entry("2024-12-03", "-1.00", &card("SHOP", "CITY"))],
    );
    assert_eq!(check(&app, &abn).await["format"], "mt940");

    let swift = "{1:F01ABNANL2AXXXX0000000000}{2:O940}{4:\n:20:X\n:25:NL91ABNA0417164300EUR\n:60F:C241202EUR10,\n:61:241203D1,N426NONREF\n:86:SHOP  CITY\n:62F:C241203EUR9,\n-}\n";
    let checked = check(&app, swift).await;
    assert_eq!(checked["format"], "mt940");
    assert_eq!(errors(&checked, 0), ["Category: Choose a category."]);

    // CSV keeps its reader, also under the name of a statement.
    let document = std::fs::read_to_string("../docs/import.md").unwrap();
    let example = document
        .split("```csv\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    for csv in [
        example,
        "Date,Account,Amount,Type\n2024-12-03,Joint EUR,-1,expense\n",
    ] {
        assert_eq!(check(&app, csv).await["format"], "csv", "{csv}");
    }

    // The limits of a file.
    let many = format!(
        ":20:X\n:25:417164300\n:60F:C241202EUR0,\n{}:62F:C241203EUR0,\n",
        ":61:241203C1,N\n".repeat(50_001)
    );
    let large = format!(
        ":20:X\n:25:417164300\n:86:{}\n",
        "x".repeat(11 * 1024 * 1024)
    );
    for (content, message) in [(many, "at most 50000 rows"), (large, "at most 10 MB")] {
        let file = json!({ "fileName": "big.sta", "content": content });
        let reply = app.call("POST", "/imports/check", file).await;
        assert_eq!(reply.status, 422);
        assert_eq!(reply.body["field"], "content");
        assert!(
            reply.body["message"].as_str().unwrap().contains(message),
            "{}",
            reply.body
        );
    }
    app.check().await;
}

#[tokio::test]
async fn file_errors_name_their_line() {
    let app = App::new().await;
    let entries = [entry("2024-12-03", "-20.00", &[])];
    let missing = statement("417164300", "EUR", ("2024-12-02", "100.00"), &entries)
        .replace(":62F:C241203EUR80,00", ":62F:C241203EUR50,00");
    let no_number = statement("417164300", "EUR", ("2024-12-02", "100.00"), &entries)
        .replace(":25:417164300\r\n", "");
    for (content, message) in [
        (
            missing,
            "The statement that starts on line 4 does not add up",
        ),
        (
            no_number,
            "The statement that starts on line 4 has no account number",
        ),
    ] {
        let file = json!({ "fileName": "a.sta", "content": content });
        let reply = app.call("POST", "/imports/check", file).await;
        assert_eq!(reply.status, 422);
        assert!(
            reply.body["message"].as_str().unwrap().contains(message),
            "{}",
            reply.body
        );
    }
}

#[tokio::test]
async fn rows_of_a_statement() {
    let app = App::new().await;
    account(
        &app,
        "Joint EUR",
        "EUR",
        "onBudget",
        Some("NL91 ABNA 0417 1643 00"),
    )
    .await;
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "120.00"),
        &[
            entry(
                "2024-12-03",
                "-42.1",
                &card("ALBERT HEIJN 1234", "AMSTERDAM"),
            ),
            entry(
                "2024-12-03",
                "1000",
                &sepa("J DE VRIES", "NL44RABO0987654321", "Rent December"),
            ),
            entry("2024-12-03", "-1", &[]),
        ],
    );
    let checked = check(&app, &content).await;
    assert_eq!(
        rows(&checked),
        [
            "2024-12-03,Joint EUR,-42.10,expense,,ALBERT HEIJN 1234,AMSTERDAM,,",
            "2024-12-03,Joint EUR,1000.00,income,,J DE VRIES,Rent December,,",
            "2024-12-03,Joint EUR,-1.00,expense,,,,,",
        ]
    );
    // The line of each :61:, after the three header lines and four lines of the statement.
    let lines: Vec<&Value> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["line"])
        .collect();
    assert_eq!(lines, [8, 11, 13]);
    // Without history, each row waits for a category, and none is created.
    assert_eq!(checked["errors"], 3, "{checked:#}");
    for at in 0..3 {
        assert_eq!(errors(&checked, at), ["Category: Choose a category."]);
    }
    assert_eq!(checked["newCategories"], json!([]));
    app.check().await;
}

/// The changes that give one row a category and tags.
fn choose(line: &Value, category: Option<(&str, &str)>, tags: &[&str]) -> Value {
    let category = category.map(|(name, kind)| json!({ "name": name, "type": kind }));
    json!([{ "line": line, "category": category, "tags": tags }])
}

#[tokio::test]
async fn rows_to_sort() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let groceries = app.category("expense", "Groceries").await;
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[entry("2024-12-03", "-12.00", &card("NEW SHOP", "DELFT"))],
    );

    // A new shop waits for a category, and the file cannot be imported.
    let checked = check(&app, &content).await;
    assert_eq!(
        rows(&checked),
        ["2024-12-03,Joint EUR,-12.00,expense,,NEW SHOP,DELFT,,"]
    );
    assert_eq!(errors(&checked, 0), ["Category: Choose a category."]);
    assert_eq!(checked["newCategories"], json!([]));
    let body = json!({
        "fileName": "MT940241203.STA", "content": content, "fingerprint": checked["fingerprint"],
    });
    let (status, _, field) = app.refused("POST", "/imports", body).await;
    assert_eq!((status, field.as_str()), (422, "content"));

    // Tags alone do not sort it, and undoing a category brings the error back.
    let line = checked["rows"][0]["line"].clone();
    for changes in [choose(&line, None, &["Trip"]), json!([])] {
        let checked = check_changed(&app, &content, &[], &changes).await;
        assert_eq!(errors(&checked, 0), ["Category: Choose a category."]);
    }

    // Sorted on the page, it is imported in that category, and nothing else is created.
    let changes = choose(&line, Some(("Groceries", "expense")), &[]);
    let checked = check_changed(&app, &content, &[], &changes).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(checked["newCategories"], json!([]));
    let body = json!({
        "fileName": "MT940241203.STA", "content": content, "changes": changes,
        "fingerprint": checked["fingerprint"],
    });
    app.post("/imports", body).await;
    let saved = ledger(&app).await;
    let expense = saved.iter().find(|e| e["amount"] == "-12.00").unwrap();
    assert_eq!(expense["lines"][0]["categoryId"], groceries);
    let categories = app.get("/categories").await;
    assert_eq!(categories.as_array().unwrap().len(), 1, "{categories:#}");
    app.check().await;
}

#[tokio::test]
async fn skipped_duplicates_need_no_category() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    // Entered by hand, or by an earlier version, in "To sort", which learning skips.
    let to_sort = app.category("expense", "To sort").await;
    for (shop, amount) in [("SHOP A", "1"), ("SHOP B", "2"), ("SHOP C", "3")] {
        past(&app, joint, "2024-12-03", shop, "expense", amount, to_sort).await;
    }
    let entries: Vec<String> = [
        ("SHOP A", "-1.00"),
        ("SHOP B", "-2.00"),
        ("SHOP C", "-3.00"),
    ]
    .iter()
    .map(|(shop, amount)| entry("2024-12-03", amount, &card(shop, "DELFT")))
    .collect();
    let content = statement("417164300", "EUR", ("2024-12-02", "100.00"), &entries);
    let checked = check(&app, &content).await;
    assert_eq!(checked["duplicates"], 3, "{checked:#}");
    assert_eq!(checked["errors"], 0, "{checked:#}");

    // Included, a row needs a category like any other.
    let line = checked["rows"][0]["line"].as_u64().unwrap();
    let checked = check_with(&app, &content, &[line]).await;
    assert_eq!(checked["errors"], 1, "{checked:#}");
    assert_eq!(errors(&checked, 0), ["Category: Choose a category."]);
    let changes = choose(&json!(line), Some(("To sort", "expense")), &[]);
    let checked = check_changed(&app, &content, &[line], &changes).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");

    // A CSV row keeps the rule of the file, also when it is skipped.
    let csv =
        "Date,Account,Amount,Type,Category,Payee\n2024-12-03,Joint EUR,-1.00,expense,,SHOP A\n";
    let checked = app
        .post(
            "/imports/check",
            json!({ "fileName": "a.csv", "content": csv }),
        )
        .await;
    assert_eq!(checked["rows"][0]["duplicate"], true, "{checked:#}");
    assert_eq!(errors(&checked, 0), ["Category: Enter a category."]);
}

#[tokio::test]
async fn the_account_of_a_statement() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let old = account(&app, "Old", "EUR", "onBudget", Some("123456789")).await;
    app.ok(
        "PATCH",
        &format!("/accounts/{old}?version=1"),
        json!({ "archived": true }),
    )
    .await;
    let one = [entry("2024-12-03", "-1.00", &card("SHOP", "CITY"))];

    // An IBAN with the currency after it, as some banks write it.
    let checked = check(
        &app,
        &statement(&format!("{JOINT}EUR"), "EUR", ("2024-12-02", "5"), &one),
    )
    .await;
    assert!(
        rows(&checked)[0].starts_with("2024-12-03,Joint EUR,"),
        "{checked:#}"
    );

    let checked = check(
        &app,
        &statement("417164300", "USD", ("2024-12-02", "5"), &one),
    )
    .await;
    assert_eq!(
        errors(&checked, 0),
        [
            "Account: The statement is in USD, but \"Joint EUR\" is in EUR.",
            "Category: Choose a category.",
        ]
    );

    // An archived account with the number is not missing.
    let checked = check(
        &app,
        &statement("123456789", "EUR", ("2024-12-02", "5"), &one),
    )
    .await;
    assert_eq!(
        errors(&checked, 0),
        [
            "Account: This account is archived.",
            "Category: Choose a category."
        ]
    );
    assert_eq!(checked["missingAccounts"], json!([]));

    // Three decimals are the CSV rule's error at Amount.
    let content =
        ":20:X\n:25:417164300\n:60F:C241202EUR10,\n:61:241203D1,234N426NONREF\n:62F:C241203EUR9,\n";
    let checked = check(&app, content).await;
    assert_eq!(
        errors(&checked, 0),
        [
            "Amount: An amount has at most two decimals.",
            "Category: Choose a category."
        ]
    );
}

#[tokio::test]
async fn statements_without_an_account() {
    let app = App::new().await;
    account(&app, "Cash", "EUR", "onBudget", None).await;
    let day = |date: &str, opening: &str| {
        statement(
            "417164300",
            "EUR",
            (date, opening),
            &[entry(&format!("2024-12-{}", &date[8..]), "-1.00", &[])],
        )
    };
    // The earlier statement is second in the file, and gives the opening balance.
    let content = day("2024-12-04", "119.00") + &day("2024-12-03", "120.00");
    let checked = check(&app, &content).await;
    assert_eq!(
        checked["missingAccounts"],
        json!([{
            "name": "417164300", "rows": 2, "firstDate": "2024-12-03", "number": "417164300",
            "currency": "EUR", "openingBalance": "120.00",
        }])
    );
    for at in 0..2 {
        assert_eq!(
            errors(&checked, at),
            [
                "Account: No account has the number 417164300.",
                "Category: Choose a category."
            ]
        );
    }

    // Created from the Import page, with the number.
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some("417164300")).await;
    let checked = check(&app, &content).await;
    // Only the rows to sort.
    assert_eq!(checked["errors"], 2, "{checked:#}");
    assert_eq!(checked["missingAccounts"], json!([]));
    assert_eq!(checked["rows"][0]["accountId"], joint);

    // Or given to an account that exists.
    app.ok(
        "PATCH",
        &format!("/accounts/{joint}?version=1"),
        json!({ "bankNumber": "" }),
    )
    .await;
    let cash = app
        .get("/accounts")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Cash")
        .unwrap()
        .clone();
    let path = format!("/accounts/{}?version={}", cash["id"], cash["version"]);
    app.ok("PATCH", &path, json!({ "bankNumber": "417164300" }))
        .await;
    let checked = check(&app, &content).await;
    assert_eq!(checked["errors"], 2, "{checked:#}");
    assert!(rows(&checked)[0].starts_with("2024-12-04,Cash,"));

    // A currency that the app does not have is not offered.
    let content = statement(
        "999",
        "GBP",
        ("2024-12-02", "5"),
        &[entry("2024-12-03", "-1.00", &[])],
    );
    let checked = check(&app, &content).await;
    assert_eq!(checked["missingAccounts"], json!([]));
    assert_eq!(
        errors(&checked, 0),
        [
            "Account: The statement is in GBP. Accounts are in EUR, USD or RUB.",
            "Account: No account has the number 999.",
            "Category: Choose a category.",
        ]
    );
    app.check().await;
}

#[tokio::test]
async fn categories_from_history() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let groceries = app.category("expense", "Groceries").await;
    let clothes = app.category("expense", "Clothes").await;
    let household = app.category("expense", "Household").await;
    let salary = app.category("income", "Salary").await;
    let to_sort = app.category("expense", "To sort").await;
    let sport = app.category("expense", "Sport").await;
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
    past(
        &app,
        joint,
        "2024-11-02",
        "Albert Heijn 5678",
        "expense",
        "20",
        groceries,
    )
    .await;
    past(
        &app,
        joint,
        "2024-11-02",
        "Zalando",
        "expense",
        "50",
        clothes,
    )
    .await;
    past(
        &app,
        joint,
        "2024-11-25",
        "Acme B.V.",
        "income",
        "3000",
        salary,
    )
    .await;
    past(
        &app,
        joint,
        "2024-11-01",
        "Kruidvat",
        "expense",
        "5",
        household,
    )
    .await;
    past(
        &app,
        joint,
        "2024-11-03",
        "Kruidvat",
        "expense",
        "6",
        to_sort,
    )
    .await;
    past(&app, joint, "2024-11-03", "Gym", "expense", "30", sport).await;
    let version = app
        .get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == sport)
        .unwrap()["version"]
        .clone();
    app.ok(
        "PATCH",
        &format!("/categories/{sport}?version={version}"),
        json!({ "archived": true }),
    )
    .await;

    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "5000.00"),
        &[
            entry(
                "2024-12-03",
                "-12.00",
                &card("ALBERT HEIJN 1234", "AMSTERDAM"),
            ),
            entry(
                "2024-12-03",
                "25.00",
                &sepa("ZALANDO", "DE89370400440532013000", "Return"),
            ),
            entry(
                "2024-12-03",
                "3000.00",
                &sepa("Acme B.V.", "NL44RABO0987654321", "Salary"),
            ),
            entry("2024-12-03", "-4.00", &card("KRUIDVAT 7", "UTRECHT")),
            entry(
                "2024-12-03",
                "-30.00",
                &sepa("Gym", "NL44RABO0987654321", "December"),
            ),
            entry("2024-12-03", "-9.00", &card("NEW SHOP", "DELFT")),
            // Money in from a shop that was only ever money out, in the file before this row.
            entry("2024-12-03", "9.00", &card("NEW SHOP", "DELFT")),
        ],
    );
    let checked = check(&app, &content).await;
    let kind_and_category: Vec<String> = rows(&checked)
        .iter()
        .map(|r| r.split(',').skip(3).take(2).collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(
        kind_and_category,
        [
            "expense Groceries",
            "refund Clothes",
            "income Salary",
            "expense Household",
            "expense ",
            "expense ",
            "income ",
        ]
    );
    // An existing "To sort" is skipped too, and no category is created for the others.
    assert_eq!(checked["newCategories"], json!([]));
    assert_eq!(checked["errors"], 3, "{checked:#}");
    for at in 4..7 {
        assert_eq!(errors(&checked, at), ["Category: Choose a category."]);
    }
    app.check().await;
}

#[tokio::test]
async fn the_largest_line_of_a_split_and_an_archived_to_sort() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let food = app.category("expense", "Food").await;
    let drinks = app.category("expense", "Drinks").await;
    let body = json!({
        "accountId": joint, "date": "2024-11-01", "amount": "-30.00", "payee": "Market",
        "lines": [
            { "type": "expense", "amount": "10", "categoryId": drinks },
            { "type": "expense", "amount": "20", "categoryId": food },
        ],
    });
    app.post("/transactions", body).await;
    let to_sort = app.category("expense", "To sort").await;
    app.ok(
        "PATCH",
        &format!("/categories/{to_sort}?version=1"),
        json!({ "archived": true }),
    )
    .await;

    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[
            entry("2024-12-03", "-5.00", &card("MARKET", "DELFT")),
            entry("2024-12-03", "-5.00", &card("ELSEWHERE", "DELFT")),
        ],
    );
    let checked = check(&app, &content).await;
    assert!(rows(&checked)[0].contains(",expense,Food,"), "{checked:#}");
    assert!(rows(&checked)[1].contains(",expense,,"), "{checked:#}");
    assert_eq!(errors(&checked, 1), ["Category: Choose a category."]);
}

#[tokio::test]
async fn transfers_between_own_accounts() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let savings = account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    account(
        &app,
        "Dollars",
        "USD",
        "onBudget",
        Some("NL12ABNA0999999999"),
    )
    .await;
    let joint_file = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[
            entry(
                "2024-12-03",
                "-500.00",
                &sepa("J DE VRIES", SAVINGS, "Saving"),
            ),
            entry(
                "2024-12-03",
                "-20.00",
                &sepa("SOMEONE", "NL44RABO0987654321", "Gift"),
            ),
            entry(
                "2024-12-03",
                "-30.00",
                &sepa("ME", "NL12ABNA0999999999", "Dollars"),
            ),
        ],
    );

    // Only the statement of "Joint EUR": the other side is added.
    let checked = check(&app, &joint_file).await;
    assert_eq!(
        rows(&checked),
        [
            "2024-12-03,Joint EUR,-500.00,transfer,,,Saving,,T8",
            "2024-12-03,Savings,500.00,transfer,,,,,T8",
            "2024-12-03,Joint EUR,-20.00,expense,,SOMEONE,Gift,,",
            "2024-12-03,Joint EUR,-30.00,expense,,ME,Dollars,,",
        ]
    );
    let added: Vec<&Value> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["added"])
        .collect();
    assert_eq!(added, [false, true, false, false]);
    assert_eq!(checked["rows"][1]["line"], 8);
    assert_eq!(
        errors(&checked, 3),
        [
            "Account: This is a transfer with \"Dollars\", which is in USD. Add it by hand.",
            "Category: Choose a category.",
        ]
    );

    // Both statements in one file: the sides are paired, one day apart.
    let savings_file = statement(
        "123456789",
        "EUR",
        ("2024-12-02", "0.00"),
        &[entry(
            "2024-12-04",
            "500.00",
            &sepa("J DE VRIES", JOINT, "Saving"),
        )],
    );
    let both = joint_file
        .replace(
            &entry(
                "2024-12-03",
                "-30.00",
                &sepa("ME", "NL12ABNA0999999999", "Dollars"),
            ),
            "",
        )
        .replace(":62F:C241203EUR450,00", ":62F:C241203EUR480,00")
        + &savings_file;
    let checked = check(&app, &both).await;
    assert_eq!(
        rows(&checked),
        [
            "2024-12-03,Joint EUR,-500.00,transfer,,,Saving,,T8",
            "2024-12-03,Joint EUR,-20.00,expense,,SOMEONE,Gift,,",
            "2024-12-04,Savings,500.00,transfer,,,Saving,,T8",
        ]
    );
    // Only the gift waits for a category.
    assert_eq!(checked["errors"], 1, "{checked:#}");
    assert_eq!(errors(&checked, 1), ["Category: Choose a category."]);

    // Importing adds one transfer, which is not income or spending.
    import(&app, &both).await;
    assert_eq!(app.balance(joint).await, "-520.00");
    assert_eq!(app.balance(savings).await, "500.00");
    assert_eq!(
        app.totals("").await,
        ["EUR +0.00 -20.00", "USD +0.00 -0.00"]
    );
    app.check().await;
}

#[tokio::test]
async fn the_category_of_a_transfer_is_learned() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let mortgage = account(&app, "Mortgage", "EUR", "tracking", Some(SAVINGS)).await;
    let housing = app.category("expense", "Housing").await;
    let body = json!({
        "from": { "accountId": joint, "amount": "100", "date": "2024-11-01" },
        "to": { "accountId": mortgage, "amount": "100", "date": "2024-11-01" },
        "categoryId": housing,
    });
    app.post("/transfers", body).await;
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[entry(
            "2024-12-03",
            "-100.00",
            &sepa("BANK", SAVINGS, "Mortgage"),
        )],
    );
    let checked = check(&app, &content).await;
    assert_eq!(
        rows(&checked),
        [
            "2024-12-03,Joint EUR,-100.00,transfer,Housing,,Mortgage,,T8",
            "2024-12-03,Mortgage,100.00,transfer,,,,,T8",
        ]
    );
    assert_eq!(checked["errors"], 0, "{checked:#}");
}

#[tokio::test]
async fn duplicates_of_a_transfer_with_one_side() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let savings = account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    let joint_file = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[entry(
            "2024-12-03",
            "-500.00",
            &sepa("ME", SAVINGS, "Saving"),
        )],
    );
    import(&app, &joint_file).await;
    assert_eq!(app.balance(savings).await, "500.00");

    // A month later, the statement of "Savings" has the other side, a day later, twice.
    let savings_file = statement(
        "123456789",
        "EUR",
        ("2024-12-02", "0.00"),
        &[
            entry("2024-12-04", "500.00", &sepa("ME", JOINT, "Saving")),
            entry("2024-12-04", "500.00", &sepa("ME", JOINT, "Saving")),
        ],
    );
    let checked = check(&app, &savings_file).await;
    let duplicate: Vec<&Value> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["duplicate"])
        .collect();
    // Each existing transfer matches one in the file.
    assert_eq!(duplicate, [true, true, false, false]);
    assert_eq!(checked["duplicates"], 1);
    assert_eq!(checked["transactions"], 1);
    import(&app, &savings_file).await;
    assert_eq!(app.balance(savings).await, "1000.00");

    // Overlapping exports: the entries already imported are possible duplicates.
    let joint_again = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[
            entry("2024-12-03", "-500.00", &sepa("ME", SAVINGS, "Saving")),
            entry("2024-12-03", "-5.00", &card("SHOP", "CITY")),
        ],
    );
    let checked = check(&app, &joint_again).await;
    let duplicate: Vec<&Value> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["duplicate"])
        .collect();
    assert_eq!(duplicate, [true, true, false]);
    import(&app, &joint_again).await;
    let checked = check(&app, &joint_again).await;
    let duplicate: Vec<&Value> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["duplicate"])
        .collect();
    assert_eq!(duplicate, [true, true, true]);
    assert_eq!(checked["transactions"], 0);
    app.check().await;
}

#[tokio::test]
async fn the_closing_balance_of_the_bank() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    // The account opened with 0 on 2024-01-01. The statements start from 100.00.
    let first = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[entry("2024-12-03", "-10.00", &card("SHOP", "CITY"))],
    );
    let second = statement(
        "417164300",
        "EUR",
        ("2024-12-03", "90.00"),
        &[entry("2024-12-04", "-5.00", &card("SHOP", "CITY"))],
    );
    let checked = check(&app, &(second.clone() + &first)).await;
    // The latest statement counts, also when it comes first.
    assert_eq!(
        summary(&checked, "Joint EUR")["bank"],
        json!({ "date": "2024-12-04", "balance": "85.00", "appBalance": "-15.00", "difference": "100.00" })
    );

    // With the history, the balances agree.
    let opening = json!({ "openingBalance": "100.00" });
    let accounts = app.get("/accounts").await;
    let joint = &accounts[0];
    app.ok(
        "PATCH",
        &format!("/accounts/{}?version={}", joint["id"], joint["version"]),
        opening,
    )
    .await;
    import(&app, &first).await;
    let checked = check(&app, &(first.clone() + &second)).await;
    // The duplicate of the first statement is skipped and is not counted twice.
    assert_eq!(
        summary(&checked, "Joint EUR")["bank"],
        json!({ "date": "2024-12-04", "balance": "85.00", "appBalance": "85.00", "difference": "0.00" })
    );
    // Included, it counts, and a difference does not block the import.
    let checked = check_with(&app, &(first.clone() + &second), &[8]).await;
    assert_eq!(
        summary(&checked, "Joint EUR")["bank"]["difference"],
        "10.00"
    );
    import_with(&app, &(first.clone() + &second), &[8]).await;
    assert_eq!(app.get("/imports").await.as_array().unwrap().len(), 2);
    // A CSV file has no bank balance.
    let csv = "Date,Account,Amount,Type,Category\n2024-12-05,Joint EUR,-1,expense,To sort\n";
    let file = json!({ "fileName": "a.csv", "content": csv });
    let checked = app.post("/imports/check", file).await;
    assert_eq!(summary(&checked, "Joint EUR")["bank"], Value::Null);
    app.check().await;
}

#[tokio::test]
async fn import_and_undo_a_statement() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let savings = account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "0.00"),
        &[
            entry("2024-12-03", "-500.00", &sepa("ME", SAVINGS, "Saving")),
            entry("2024-12-03", "-5.00", &card("SHOP", "CITY")),
            entry("2024-12-03", "7.00", &card("SHOP", "CITY")),
        ],
    );
    let first = check(&app, &content).await;
    let second = check(&app, &content).await;
    assert_eq!(first["fingerprint"], second["fingerprint"]);
    assert_eq!(first["newCategories"], json!([]));

    let imported = import(&app, &content).await;
    assert_eq!(imported["transactions"], 3);
    assert_eq!(app.balance(joint).await, "-498.00");
    assert_eq!(app.balance(savings).await, "500.00");
    // "Shops" and "Gifts", chosen on the page.
    assert_eq!(app.get("/categories").await.as_array().unwrap().len(), 2);

    let reply = app
        .call(
            "DELETE",
            &format!("/imports/{}", imported["id"]),
            Value::Null,
        )
        .await;
    assert_eq!(reply.status, 204);
    assert_eq!(app.balance(joint).await, "0.00");
    assert_eq!(app.balance(savings).await, "0.00");
    assert_eq!(app.get("/categories").await, json!([]));
    app.check().await;
}

/// The bank's own entries, such as interest and costs: the payee, then the note after wide spaces.
fn bank(note: &str) -> Vec<String> {
    vec![format!("ABN AMRO BANK N.V.               {note}")]
}

const BROKER: &str = "NL55INGB0000000001";

/// Type, payee and amount of each row.
fn kinds(checked: &Value) -> Vec<String> {
    checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let v = |at: usize| r["values"][at].as_str().unwrap().to_owned();
            format!("{} {} {} {}", v(1), v(3), v(2), v(5))
                .trim_end()
                .to_owned()
        })
        .collect()
}

#[tokio::test]
async fn entries_of_a_tracking_account() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let savings = account(&app, "Savings", "EUR", "tracking", Some(SAVINGS)).await;
    let content = statement(
        SAVINGS,
        "EUR",
        ("2024-12-01", "0.00"),
        &[
            entry("2024-12-02", "500.00", &sepa("J DE VRIES", JOINT, "Saving")),
            entry("2024-12-03", "-5.00", &card("SHOP", "CITY")),
            entry("2024-12-31", "-1.50", &bank("KOSTEN")),
            entry("2024-12-31", "12.34", &bank("RENTE")),
        ],
    );
    let checked = check(&app, &content).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(
        kinds(&checked),
        [
            "Savings transfer 500.00",
            "Joint EUR transfer -500.00",
            "Savings costs -5.00 SHOP",
            "Savings costs -1.50 ABN AMRO BANK N.V.",
            "Savings interest 12.34 ABN AMRO BANK N.V.",
        ]
    );
    // No category, and the reason can be changed on the Import page.
    assert_eq!(checked["rows"][4]["values"][4], "");
    assert_eq!(checked["rows"][4]["categoryChoice"], "reason");
    assert_eq!(summary(&checked, "Savings")["values"], "5.84");

    import(&app, &content).await;
    assert_eq!(app.balance(savings).await, "505.84");
    assert_eq!(app.balance(joint).await, "-500.00");
    assert_eq!(app.totals("").await, ["EUR +0.00 -0.00"]);
    let list = app.get(&format!("/accounts/{savings}/value-updates")).await;
    assert_eq!(list[0]["reason"], "interest");
    assert_eq!(list[0]["payee"], "ABN AMRO BANK N.V.");
    assert_eq!(list[0]["note"], "RENTE");
    app.check().await;
}

/// A description in ABN AMRO's older SEPA layout, in cells of 33 characters.
fn older_sepa(name: &str, iban: &str, note: Option<&str>) -> Vec<String> {
    let mut lines = vec![
        format!("{:<33}IBAN: {iban}", "SEPA OVERBOEKING"),
        format!("{:<33}NAAM: {name}", "BIC: ABNANL2A"),
    ];
    lines.push(match note {
        Some(note) => format!(
            "{:<33}KENMERK: NOTPROVIDED",
            format!("OMSCHRIJVING: {note}")
        ),
        None => "KENMERK: NOTPROVIDED".to_owned(),
    });
    lines
}

#[tokio::test]
async fn transfers_in_the_older_layout() {
    let app = App::new().await;
    // Accounts with money in them, the savings as the statement opens.
    let opened = |name: &str, kind: &str, balance: &str, number: &str| {
        json!({
            "name": name, "currency": "EUR", "type": kind, "openingBalance": balance,
            "openingDate": "2026-01-01", "bankNumber": number,
        })
    };
    let joint = id(&app
        .post(
            "/accounts",
            opened("Joint EUR", "onBudget", "2500.00", JOINT),
        )
        .await);
    let savings = id(&app
        .post(
            "/accounts",
            opened("Savings", "tracking", "1000.00", SAVINGS),
        )
        .await);
    let content = statement(
        SAVINGS,
        "EUR",
        ("2026-11-01", "1000.00"),
        &[
            entry(
                "2026-11-06",
                "-200.00",
                &older_sepa("J DE VRIES", JOINT, None),
            ),
            entry(
                "2026-11-08",
                "50.00",
                &older_sepa("J DE VRIES", JOINT, Some("Back")),
            ),
            entry(
                "2026-11-09",
                "-25.00",
                &older_sepa("SHOP B.V.", BROKER, Some("Order 12")),
            ),
        ],
    );
    let checked = check(&app, &content).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(
        kinds(&checked),
        [
            "Savings transfer -200.00",
            "Joint EUR transfer 200.00",
            "Savings transfer 50.00",
            "Joint EUR transfer -50.00",
            "Savings costs -25.00 SHOP B.V.",
        ]
    );
    assert_eq!(checked["rows"][4]["values"][6], "Order 12");

    // The balances after the import are those of the statement.
    assert_eq!(summary(&checked, "Savings")["balanceAfter"], "825.00");
    import(&app, &content).await;
    assert_eq!(app.balance(savings).await, "825.00");
    assert_eq!(app.balance(joint).await, "2650.00");
    app.check().await;
}

#[tokio::test]
async fn reasons_from_the_history_of_the_same_account() {
    let app = App::new().await;
    let brokerage = account(&app, "Brokerage", "EUR", "tracking", Some(SAVINGS)).await;
    let other = account(&app, "Other savings", "EUR", "tracking", None).await;
    let record = |account: i64, date: &str, change: &str, reason: &str, payee: &str| {
        let body = json!({
            "date": date, "change": change, "reason": reason, "payee": payee,
        });
        let path = format!("/accounts/{account}/value-updates");
        let app = &app;
        async move { app.post(&path, body).await }
    };
    record(brokerage, "2024-09-30", "38", "dividend", "Broker N.V.").await;
    // A market change is not learned, and neither is another account.
    record(brokerage, "2024-10-31", "-120", "market", "Broker N.V.").await;
    record(other, "2024-11-30", "7", "costs", "Broker N.V.").await;
    let content = statement(
        SAVINGS,
        "EUR",
        ("2024-12-01", "0.00"),
        &[
            entry(
                "2024-12-02",
                "40.00",
                &sepa("BROKER N.V.", BROKER, "Dividend"),
            ),
            entry("2024-12-03", "-2.00", &sepa("BROKER N.V.", BROKER, "Fee")),
        ],
    );
    let checked = check(&app, &content).await;
    assert_eq!(
        kinds(&checked),
        [
            "Brokerage dividend 40.00 BROKER N.V.",
            // A dividend does not fit money out.
            "Brokerage costs -2.00 BROKER N.V.",
        ]
    );
}

#[tokio::test]
async fn overlapping_statements_of_a_tracking_account() {
    let app = App::new().await;
    account(&app, "Savings", "EUR", "tracking", Some(SAVINGS)).await;
    let november = statement(
        SAVINGS,
        "EUR",
        ("2024-11-01", "0.00"),
        &[
            entry("2024-11-15", "-1.50", &bank("KOSTEN")),
            entry("2024-11-30", "12.34", &bank("RENTE")),
        ],
    );
    import(&app, &november).await;
    let overlap = statement(
        SAVINGS,
        "EUR",
        ("2024-11-15", "0.00"),
        &[
            entry("2024-11-15", "-1.50", &bank("KOSTEN")),
            entry("2024-11-30", "12.34", &bank("RENTE")),
            entry("2024-12-15", "-1.50", &bank("KOSTEN")),
        ],
    );
    let checked = check(&app, &overlap).await;
    let duplicates: Vec<bool> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["duplicate"] == true)
        .collect();
    assert_eq!(duplicates, [true, true, false]);
    assert_eq!(import(&app, &overlap).await["transactions"], 1);
    app.check().await;
}

#[tokio::test]
async fn money_out_does_not_learn_from_a_refund() {
    let app = App::new().await;
    let joint = account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let clothes = app.category("expense", "Clothes").await;
    past(&app, joint, "2024-11-01", "Outlet", "refund", "15", clothes).await;
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[
            entry("2024-12-03", "-5.00", &card("OUTLET", "CITY")),
            entry("2024-12-03", "5.00", &card("OUTLET", "CITY")),
        ],
    );
    let checked = check(&app, &content).await;
    assert!(rows(&checked)[0].contains(",expense,,"), "{checked:#}");
    assert!(
        rows(&checked)[1].contains(",refund,Clothes,"),
        "{checked:#}"
    );
}

#[tokio::test]
async fn two_equal_transfers_on_one_day() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    let savings = account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    let out = entry("2024-12-03", "-50.00", &sepa("ME", SAVINGS, "Saving"));
    let back = entry("2024-12-03", "50.00", &sepa("ME", JOINT, "Saving"));
    let content = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "100.00"),
        &[out.clone(), out],
    ) + &statement(
        "123456789",
        "EUR",
        ("2024-12-02", "0.00"),
        &[back.clone(), back],
    );
    let checked = check(&app, &content).await;
    let groups: Vec<String> = rows(&checked)
        .iter()
        .map(|r| r.rsplit(',').next().unwrap().to_owned())
        .collect();
    // Each side has one partner, and nothing is added.
    assert_eq!(groups, ["T8", "T10", "T8", "T10"]);
    assert_eq!(checked["transactions"], 2);
    import(&app, &content).await;
    assert_eq!(app.balance(savings).await, "100.00");
    app.check().await;
}

#[tokio::test]
async fn a_pair_keeps_the_rule_of_csv() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    let joint = statement(
        "417164300",
        "EUR",
        ("2024-12-02", "1000.00"),
        &[entry(
            "2024-12-03",
            "-500.00",
            &sepa("ME", SAVINGS, "Saving"),
        )],
    );
    let savings = statement(
        "123456789",
        "EUR",
        ("2024-12-02", "0.00"),
        &[entry("2024-12-04", "500.00", &sepa("ME", JOINT, "Saving"))],
    );
    // Imported with both sides, the same file finds the transfer again.
    import(&app, &(joint.clone() + &savings)).await;
    let checked = check(&app, &(joint.clone() + &savings)).await;
    assert_eq!(checked["duplicates"], 1);
    assert_eq!(checked["transactions"], 0);

    // A pair is compared by both dates: the transfer of 3 and 4 December is not one of
    // 3 and 6 December.
    let later = savings
        .replace(":61:2412041204C", ":61:2412061206C")
        .replace("C241204EUR", "C241206EUR");
    let checked = check(&app, &(joint + &later)).await;
    assert_eq!(rows(&checked).len(), 2);
    assert_eq!(checked["duplicates"], 0);
}

/// A year of a busy account, with ten years of history in the app.
#[tokio::test]
async fn a_statement_of_a_year_is_fast() {
    let app = App::new().await;
    account(&app, "Joint EUR", "EUR", "onBudget", Some(JOINT)).await;
    app.category("expense", "Groceries").await;
    let mut history = String::from("Date,Account,Amount,Type,Category,Payee\n");
    for i in 0..20_000 {
        let date = format!("{}-{:02}-{:02}", 2014 + i % 10, 1 + i % 12, 1 + i % 28);
        history.push_str(&format!(
            "{date},Joint EUR,-1.00,expense,Groceries,Shop {}\n",
            i % 300
        ));
    }
    let file = json!({ "fileName": "history.csv", "content": history });
    let checked = app.post("/imports/check", file.clone()).await;
    let mut body = file;
    body["fingerprint"] = checked["fingerprint"].clone();
    app.post("/imports", body).await;

    let mut entries = Vec::new();
    for i in 0..3000 {
        let date = format!("2024-{:02}-{:02}", 1 + i % 12, 1 + i % 28);
        let shop = format!("SHOP {}", i % 400);
        entries.push(entry(&date, "-2.00", &card(&shop, "CITY")));
    }
    let content = statement("417164300", "EUR", ("2023-12-31", "10000.00"), &entries);
    let begin = Instant::now();
    let checked = check(&app, &content).await;
    let checking = begin.elapsed();
    eprintln!("check {checking:?}");
    assert_eq!(checked["transactions"], 3000);
    assert_eq!(checked["errors"], 0);
    assert!(checking < Duration::from_secs(2), "check took {checking:?}");
}

/// The example of docs/import.md.
fn example() -> (String, String) {
    let document = std::fs::read_to_string("../docs/import.md").unwrap();
    let block = |kind: &str| {
        let start = format!("```{kind}\n");
        let blocks: Vec<&str> = document.split(start.as_str()).skip(1).collect();
        blocks
            .last()
            .unwrap()
            .split("```")
            .next()
            .unwrap()
            .to_owned()
    };
    (block("mt940"), block("csv"))
}

async fn example_app() -> App {
    let app = App::new().await;
    let body = json!({
        "name": "Joint EUR", "currency": "EUR", "type": "onBudget", "openingBalance": "120.00",
        "openingDate": "2024-12-02", "bankNumber": "NL91 ABNA 0417 1643 00",
    });
    app.post("/accounts", body).await;
    account(
        &app,
        "Savings",
        "EUR",
        "onBudget",
        Some("NL02 ABNA 0123 4567 89"),
    )
    .await;
    app
}

/// What the browser saves with "Save as CSV".
pub fn saved_csv(checked: &Value) -> String {
    let quoted = |value: &str| {
        if value.contains([',', '"', '\r', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_owned()
        }
    };
    let mut text = String::from("Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n");
    for row in checked["rows"].as_array().unwrap() {
        if row["duplicate"] == true && row["included"] != true {
            continue;
        }
        let values: Vec<String> = row["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| quoted(v.as_str().unwrap()))
            .collect();
        text.push_str(&values.join(","));
        text.push('\n');
    }
    text
}

/// The transactions of the app, without what differs between two databases.
pub async fn ledger(app: &App) -> Vec<Value> {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                for name in ["id", "version", "createdBy"] {
                    fields.remove(name);
                }
                fields.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut page = app.get("/transactions?limit=500").await;
    strip(&mut page["entries"]);
    page["entries"].as_array().unwrap().clone()
}

#[tokio::test]
async fn the_example_of_the_documentation() {
    let (statement, rows_of_it) = example();
    let app = example_app().await;
    let checked = check(&app, &statement).await;
    // The three rows that are not the transfer wait for a category.
    assert_eq!(checked["errors"], 3, "{checked:#}");
    assert_eq!(checked["transactions"], 4);
    assert_eq!(saved_csv(&checked), rows_of_it);
    assert_eq!(summary(&checked, "Joint EUR")["bank"]["difference"], "0.00");
    import(&app, &statement).await;
    app.check().await;
}

#[tokio::test]
async fn the_saved_csv_imports_the_same_transactions() {
    let (statement, _) = example();
    let (from_statement, from_csv) = (example_app().await, example_app().await);
    // With a possible duplicate that is skipped, and one that is included.
    for app in [&from_statement, &from_csv] {
        let groceries = app.category("expense", "Groceries").await;
        past(
            app,
            1,
            "2024-12-03",
            "ALBERT HEIJN 1234",
            "expense",
            "42.10",
            groceries,
        )
        .await;
        past(
            app,
            1,
            "2024-12-04",
            "ABN AMRO BANK N.V.",
            "expense",
            "3.95",
            groceries,
        )
        .await;
    }
    let include = [17];
    let changes = sorting(&check_with(&from_csv, &statement, &include).await);
    let checked = check_changed(&from_csv, &statement, &include, &changes).await;
    assert_eq!(checked["duplicates"], 2, "{checked:#}");
    let csv = saved_csv(&checked);
    assert_eq!(csv.lines().count(), 1 + 4);

    import_with(&from_statement, &statement, &include).await;
    let file = json!({ "fileName": "MT940241203.csv", "content": csv });
    let checked = from_csv.post("/imports/check", file.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    // In the CSV file, the included row is a possible duplicate again, and is included again.
    let lines: Vec<u64> = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["duplicate"] == true)
        .map(|r| r["line"].as_u64().unwrap())
        .collect();
    let mut body =
        json!({ "fileName": "MT940241203.csv", "content": file["content"], "include": lines });
    let checked = from_csv.post("/imports/check", body.clone()).await;
    body["fingerprint"] = checked["fingerprint"].clone();
    from_csv.post("/imports", body).await;

    assert_eq!(ledger(&from_statement).await, ledger(&from_csv).await);
    // Two openings, two earlier expenses, two sides of the transfer, the income and the costs.
    assert_eq!(ledger(&from_csv).await.len(), 8);
    from_statement.check().await;
    from_csv.check().await;
}

/// The made-up export of tests/fixtures: every entry gets a payee, no card number or
/// reference of the bank is kept, the bank's balance matches, and the transfers from the
/// savings account are found once it has its number.
#[tokio::test]
async fn the_fixture_of_an_abn_amro_export() {
    let content = include_str!("../fixtures/abn-amro.sta");
    let app = App::new().await;
    let checked = check(&app, content).await;
    let missing = &checked["missingAccounts"][0];
    assert_eq!(missing["rows"], 19);
    assert_eq!(missing["openingBalance"], "1250.00");
    let body = json!({
        "name": "Joint EUR", "currency": "EUR", "type": "onBudget",
        "openingBalance": missing["openingBalance"], "openingDate": missing["firstDate"],
        "bankNumber": missing["number"],
    });
    app.post("/accounts", body).await;

    let leaked =
        regex::Regex::new(r"PAS\d|NR:|/TRTP|/IBAN|/BIC|/REMI|/EREF|\d\d\.\d\d\.\d\d/").unwrap();
    let look = |checked: &Value| {
        // Rows without history wait for a category, and nothing else is wrong.
        for row in checked["rows"].as_array().unwrap() {
            for error in row["errors"].as_array().unwrap() {
                assert_eq!(error["message"], "Choose a category.", "{row:#}");
            }
        }
        for row in rows(checked) {
            let values: Vec<&str> = row.split(',').collect();
            if values[3] != "transfer" {
                assert!(!values[5].is_empty(), "no payee: {row}");
            }
            assert!(!leaked.is_match(&row), "{row}");
        }
        assert_eq!(summary(checked, "Joint EUR")["bank"]["difference"], "0.00");
    };
    let checked = check(&app, content).await;
    look(&checked);
    assert_eq!(checked["transactions"], 19);

    account(&app, "Savings", "EUR", "onBudget", Some(SAVINGS)).await;
    let checked = check(&app, content).await;
    look(&checked);
    let added = checked["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["added"] == true)
        .count();
    assert_eq!(added, 3);
    let transfers = rows(&checked)
        .iter()
        .filter(|r| r.contains(",transfer,"))
        .count();
    assert_eq!(transfers, 6);
    import(&app, content).await;
    assert_eq!(
        summary(&check(&app, content).await, "Joint EUR")["bank"]["difference"],
        "0.00"
    );
    app.check().await;
}
