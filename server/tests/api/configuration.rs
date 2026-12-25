//! The configuration file: saving and loading categories, groups, accounts and keywords.

use serde_json::{Value, json};

use crate::budget::assign;
use crate::keywords::{account_named, category_named, give};
use crate::support::{App, id};

pub const HEADER: &str =
    "Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number,Repayments,Interest\n";

async fn load(app: &App, content: &str, apply: bool) -> Value {
    let body = json!({ "content": content, "apply": apply });
    app.post("/configuration/csv", body).await
}

pub async fn saved(app: &App) -> String {
    app.get("/configuration/csv").await["content"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The answer to a file without errors.
fn answer(created: [usize; 3], changed: usize, applied: bool) -> Value {
    let [groups, categories, accounts] = created;
    json!({
        "errors": [],
        "created": { "groups": groups, "categories": categories, "accounts": accounts },
        "changed": changed,
        "applied": applied,
    })
}

/// Everything that the file describes, as the pages list it: without ids and versions.
async fn everything(app: &App) -> Value {
    let groups = app.get("/category-groups").await;
    let name_of = |group: &Value| {
        let mut all = groups.as_array().unwrap().iter();
        all.find(|g| g["id"] == *group).map(|g| g["name"].clone())
    };
    let categories: Vec<Value> = app
        .get("/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|c| json!([c["type"], c["name"], name_of(&c["groupId"]), c["keywords"]]))
        .collect();
    let accounts: Vec<Value> = app
        .get("/accounts")
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            json!([
                a["type"],
                a["name"],
                a["currency"],
                a["openingBalance"],
                a["openingDate"],
                a["bankNumber"],
                a["keywords"],
                a["balance"],
                a["repayments"],
            ])
        })
        .collect();
    let names: Vec<&Value> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|g| &g["name"])
        .collect();
    json!({ "groups": names, "categories": categories, "accounts": accounts })
}

async fn group(app: &App, name: &str) -> i64 {
    id(&app.post("/category-groups", json!({ "name": name })).await)
}

/// Changes a category or an account at its current version.
async fn change(app: &App, list: &str, item: &Value, body: Value) -> Value {
    let path = format!("/{list}/{}?version={}", item["id"], item["version"]);
    app.ok("PATCH", &path, body).await
}

/// Names of the expense categories in the listed order.
async fn expenses(app: &App) -> Vec<String> {
    let all = app.get("/categories").await;
    let all = all.as_array().unwrap().iter();
    all.filter(|c| c["type"] == "expense")
        .map(|c| c["name"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn an_empty_app() {
    let app = App::new().await;
    // 16 expense categories in 4 groups, whose lines take turns, in an order that is not the
    // alphabetical one.
    let mut content = HEADER.to_owned();
    let groups = ["Living", "Food", "Travel", "Fun"];
    for n in 0..16 {
        let (name, group) = (format!("Category {}", 99 - n), groups[n % 4]);
        content.push_str(&format!("expense,{name},{group},SHOP {n}; STORE {n},,,,\n"));
    }
    content.push_str(
        "income,Salary,,ACME,,,,\nincome,Interest,,,,,,\nincome,Gifts,,,,,,\n\
         account,Joint EUR,,,EUR,120.00,2024-12-02,NL91 ABNA 0417 1643 00\n\
         tracking,Loan,,BANK,usd,-5000,2024-12-03,,Yes\n",
    );
    let checked = load(&app, &content, false).await;
    assert_eq!(checked, answer([4, 19, 2], 0, false));
    // Nothing changes until it is confirmed.
    assert_eq!(saved(&app).await, HEADER);
    assert_eq!(app.get("/category-groups").await, json!([]));

    assert_eq!(
        load(&app, &content, true).await,
        answer([4, 19, 2], 0, true)
    );
    let all = everything(&app).await;
    assert_eq!(all["groups"], json!(groups));
    let expected: Vec<String> = (0..4)
        .flat_map(|g| (0..4).map(move |n| format!("Category {}", 99 - g - 4 * n)))
        .collect();
    assert_eq!(expenses(&app).await, expected);
    let first = category_named(&app, "expense", "Category 99").await;
    assert_eq!(first["keywords"], json!(["SHOP 0", "STORE 0"]));
    assert_eq!(first["version"], 1);
    assert_eq!(
        all["accounts"],
        json!([
            [
                "onBudget",
                "Joint EUR",
                "EUR",
                "120.00",
                "2024-12-02",
                "NL91ABNA0417164300",
                [],
                "120.00",
                false
            ],
            [
                "tracking",
                "Loan",
                "USD",
                "-5000.00",
                "2024-12-03",
                null,
                ["BANK"],
                "-5000.00",
                true
            ],
        ])
    );
    assert_eq!(
        category_named(&app, "income", "Salary").await["keywords"],
        json!(["ACME"])
    );
    app.check().await;
}

#[tokio::test]
async fn a_file_with_errors_loads_nothing() {
    let app = App::new().await;
    app.account("Joint EUR", "EUR", "onBudget", "0").await;
    let before = everything(&app).await;
    let content = format!(
        "{HEADER}expense,Groceries,Food,JUMBO,,,,\n\
         account,Joint EUR,,ICS,,,,\n\
         account,Credit card,,,EUR,,2024-12-02,\n"
    );
    let loaded = load(&app, &content, true).await;
    assert_eq!(
        loaded,
        json!({
            "errors": [{
                "line": 4, "column": "Opening balance",
                "message": "A new account needs an opening balance.",
            }],
            "created": { "groups": 0, "categories": 0, "accounts": 0 },
            "changed": 0,
            "applied": false,
        })
    );
    // An error of the whole file has no column.
    let header = load(&app, "Type,Name,Nummer\n", true).await;
    assert_eq!(header["errors"][0]["column"], Value::Null);
    assert_eq!(header["applied"], false);
    assert_eq!(everything(&app).await, before);
    assert_eq!(account_named(&app, "Joint EUR").await["version"], 1);
}

#[tokio::test]
async fn new_ones_come_after_the_existing() {
    let app = App::new().await;
    let food = group(&app, "Food").await;
    group(&app, "Empty").await;
    for name in ["Snacks", "Bread"] {
        let body = json!({ "type": "expense", "name": name, "groupId": food });
        app.post("/categories", body).await;
    }
    app.category("expense", "Loose").await;
    let content = "Type,Group,Name\nexpense,Zoo,Tickets\nexpense,FOOD,Dinner\n\
                   expense,,Anything\nexpense,Art,Paint\nexpense,food,Loose\nexpense,Food,Apples\n";
    assert_eq!(load(&app, content, true).await, answer([2, 5, 0], 1, true));
    assert_eq!(
        everything(&app).await["groups"],
        json!(["Food", "Empty", "Zoo", "Art"])
    );
    // A category that moves takes its place in the order of the file too.
    assert_eq!(
        expenses(&app).await,
        [
            "Snacks", "Bread", "Dinner", "Loose", "Apples", "Tickets", "Paint", "Anything"
        ]
    );
}

#[tokio::test]
async fn a_category_moves_to_another_group() {
    let app = App::new().await;
    let home = group(&app, "Home").await;
    group(&app, "Food").await;
    let body = json!({ "type": "expense", "name": "Groceries", "groupId": home });
    let groceries = app.post("/categories", body).await;
    give(&app, "categories", &groceries, &["ALBERT HEIJN", "JUMBO"]).await;
    let bank = app.account("Bank", "EUR", "onBudget", "100.00").await;
    let category = id(&groceries);
    app.simple("expense", bank, "2026-01-05", "12.00", category)
        .await;
    let start = json!({ "month": "2026-01", "expected": null });
    app.ok("PUT", "/budget/first-month", start).await;
    assign(&app, category, "EUR", "2026-01", "50").await;
    let budget = app.get("/budget?month=2026-01&currentMonth=2026-12").await;
    let entries = app.get("/transactions").await;

    let content = format!("{HEADER}expense,Groceries,Food,JUMBO; LIDL,,,,\n");
    assert_eq!(
        load(&app, &content, false).await,
        answer([0, 0, 0], 1, false)
    );
    assert_eq!(load(&app, &content, true).await, answer([0, 0, 0], 1, true));
    let moved = category_named(&app, "expense", "Groceries").await;
    assert_eq!(moved["id"], groceries["id"]);
    assert_eq!(moved["keywords"], json!(["JUMBO", "LIDL"]));
    assert_eq!(moved["version"], 3);
    assert_eq!(
        everything(&app).await["categories"],
        json!([["expense", "Groceries", "Food", ["JUMBO", "LIDL"]]])
    );
    assert_eq!(app.get("/transactions").await, entries);
    assert_eq!(
        app.get("/budget?month=2026-01&currentMonth=2026-12").await["currencies"][0]["categories"],
        budget["currencies"][0]["categories"]
    );

    // An empty cell means none, and a file without the column leaves the group.
    load(&app, "Type,Name,Keywords\nexpense,Groceries,\n", true).await;
    assert_eq!(
        everything(&app).await["categories"],
        json!([["expense", "Groceries", "Food", []]])
    );
    load(&app, "Type,Name,Group\nexpense,Groceries,\n", true).await;
    assert_eq!(
        everything(&app).await["categories"],
        json!([["expense", "Groceries", null, []]])
    );
    app.check().await;
}

#[tokio::test]
async fn an_existing_account_gets_only_keywords_and_a_number() {
    let app = App::new().await;
    app.account("Joint EUR", "EUR", "onBudget", "120.00").await;
    let content =
        format!("{HEADER}tracking,joint eur,,ICS,USD,0.00,2020-01-01,NL91 ABNA 0417 1643 00\n");
    assert_eq!(load(&app, &content, true).await, answer([0, 0, 0], 1, true));
    assert_eq!(
        everything(&app).await["accounts"],
        json!([[
            "onBudget",
            "Joint EUR",
            "EUR",
            "120.00",
            "2026-01-01",
            "NL91ABNA0417164300",
            ["ICS"],
            "120.00",
            false
        ]])
    );
    assert_eq!(account_named(&app, "Joint EUR").await["version"], 2);
    // Without the column, the number stays, and with an empty cell it goes.
    load(&app, "Type,Name\naccount,Joint EUR\n", true).await;
    let account = account_named(&app, "Joint EUR").await;
    assert_eq!(account["bankNumber"], "NL91ABNA0417164300");
    assert_eq!(account["version"], 2);
    load(&app, "Type,Name,Number\naccount,Joint EUR,\n", true).await;
    let account = account_named(&app, "Joint EUR").await;
    assert_eq!(account["bankNumber"], Value::Null);
    assert_eq!(account["keywords"], json!(["ICS"]));
    app.check().await;
}

#[tokio::test]
async fn regular_repayments_of_an_existing_account() {
    let app = App::new().await;
    app.account("Mortgage", "EUR", "tracking", "-120000").await;
    app.account("Joint EUR", "EUR", "onBudget", "0").await;
    let repaid = async |expected: bool, version: i64| {
        let account = account_named(&app, "Mortgage").await;
        assert_eq!(account["repayments"], expected);
        assert_eq!(account["version"], version);
        assert_eq!(account["balance"], "-120000.00");
    };
    let on = "Type,Name,Repayments\ntracking,Mortgage,yes\naccount,Joint EUR,\n";
    assert_eq!(load(&app, on, false).await, answer([0, 0, 0], 1, false));
    repaid(false, 1).await;
    assert_eq!(load(&app, on, true).await, answer([0, 0, 0], 1, true));
    repaid(true, 2).await;
    assert_eq!(load(&app, on, true).await, answer([0, 0, 0], 0, true));

    // Without the column it stays, and with an empty cell it goes.
    let without = "Type,Name\ntracking,Mortgage\n";
    assert_eq!(load(&app, without, true).await, answer([0, 0, 0], 0, true));
    repaid(true, 2).await;
    let off = "Type,Name,Repayments\ntracking,Mortgage,\n";
    assert_eq!(load(&app, off, true).await, answer([0, 0, 0], 1, true));
    repaid(false, 3).await;

    // Other types cannot have it, and then nothing is loaded.
    for (row, message) in [
        (
            "account,Joint EUR,yes",
            "Only tracking accounts have repayments.",
        ),
        ("expense,Food,yes", "Only accounts have repayments."),
    ] {
        let content = format!("Type,Name,Repayments\ntracking,Mortgage,yes\n{row}\n");
        let answer = load(&app, &content, true).await;
        assert_eq!(answer["applied"], false);
        assert_eq!(
            answer["errors"],
            json!([{ "line": 3, "column": "Repayments", "message": message }])
        );
    }
    repaid(false, 3).await;
    app.check().await;
}

#[tokio::test]
async fn accounts_swap_their_numbers() {
    let app = App::new().await;
    for (name, number) in [("A", "111"), ("B", "222"), ("C", "333")] {
        app.account(name, "EUR", "onBudget", "0").await;
        let account = account_named(&app, name).await;
        change(&app, "accounts", &account, json!({ "bankNumber": number })).await;
    }
    // A new account takes the number that another one gives up.
    let content = "Type,Name,Number,Currency,Opening balance,Opening date\n\
                   account,D,333,EUR,0,2026-01-01\naccount,A,222\naccount,B,111\naccount,C\n";
    assert_eq!(load(&app, content, true).await, answer([0, 0, 1], 3, true));
    for (name, number, version) in [
        ("A", json!("222"), 3),
        ("B", json!("111"), 3),
        ("C", Value::Null, 3),
        ("D", json!("333"), 1),
    ] {
        let account = account_named(&app, name).await;
        assert_eq!(account["bankNumber"], number, "{name}");
        assert_eq!(account["version"], version, "{name}");
    }
}

#[tokio::test]
async fn what_the_file_does_not_name_stays() {
    let app = App::new().await;
    for name in ["Pets", "Groceries", "Sport"] {
        app.category("expense", name).await;
    }
    for (name, word) in [("Pets", "PETSHOP"), ("Groceries", "JUMBO")] {
        let category = category_named(&app, "expense", name).await;
        give(&app, "categories", &category, &[word]).await;
    }
    app.account("Card", "EUR", "onBudget", "0").await;
    let card = account_named(&app, "Card").await;
    change(
        &app,
        "accounts",
        &card,
        json!({ "bankNumber": "111", "keywords": ["ICS"] }),
    )
    .await;
    let pets = category_named(&app, "expense", "Pets").await;
    let card = account_named(&app, "Card").await;

    // Only "Sport" differs from the app, so only its version changes.
    let content = "Type,Name,Keywords\nexpense,Groceries,JUMBO\nexpense,Sport,GYM\n";
    assert_eq!(load(&app, content, true).await, answer([0, 0, 0], 1, true));
    assert_eq!(category_named(&app, "expense", "Pets").await, pets);
    assert_eq!(account_named(&app, "Card").await, card);
    for (name, version) in [("Groceries", 2), ("Sport", 2)] {
        let category = category_named(&app, "expense", name).await;
        assert_eq!(category["version"], version, "{name}");
    }
}

#[tokio::test]
async fn archived_ones_stay_archived() {
    let app = App::new().await;
    app.category("expense", "Sport").await;
    app.account("Old bank", "EUR", "onBudget", "0").await;
    let sport = category_named(&app, "expense", "Sport").await;
    change(&app, "categories", &sport, json!({ "archived": true })).await;
    let bank = account_named(&app, "Old bank").await;
    let body = json!({ "archived": true, "bankNumber": "111" });
    change(&app, "accounts", &bank, body).await;
    // They are not saved.
    assert_eq!(saved(&app).await, HEADER);

    let content = format!("{HEADER}expense,Sport,Fun,GYM,,,,\naccount,Old bank,,OLD,,,,111\n");
    assert_eq!(load(&app, &content, true).await, answer([1, 0, 0], 2, true));
    let sport = category_named(&app, "expense", "Sport").await;
    assert_eq!(sport["archived"], true);
    assert_eq!(sport["keywords"], json!(["GYM"]));
    let bank = account_named(&app, "Old bank").await;
    assert_eq!(bank["archived"], true);
    assert_eq!(bank["keywords"], json!(["OLD"]));
    // An archived account keeps its number to itself.
    let content = format!("{HEADER}account,New,,,EUR,0,2026-01-01,111\n");
    assert_eq!(
        load(&app, &content, true).await["errors"][0]["message"],
        "The account \u{201c}Old bank\u{201d} has this number."
    );
}

#[tokio::test]
async fn set_up_another_app() {
    let app = App::new().await;
    // Groups and categories in an order of their own, and names that need quotes.
    let [home, food] = [group(&app, "Home").await, group(&app, "Food, drinks").await];
    for (name, group) in [
        ("Repairs", Some(home)),
        ("Groceries", Some(food)),
        ("Loose \"ends\"", None),
        ("Bakery", Some(food)),
        ("Another", None),
    ] {
        let body = json!({ "type": "expense", "name": name, "groupId": group });
        app.post("/categories", body).await;
    }
    for name in ["Salary", "Bakery"] {
        app.category("income", name).await;
    }
    let bakery = category_named(&app, "expense", "Bakery").await;
    change(&app, "categories", &bakery, json!({ "position": 0 })).await;
    let groceries = category_named(&app, "expense", "Groceries").await;
    let words = ["ALBERT HEIJN", "\"QUOTED\", WITH COMMA", "продукты"];
    give(&app, "categories", &groceries, &words).await;
    let salary = category_named(&app, "income", "Salary").await;
    give(&app, "categories", &salary, &["ACME"]).await;
    for (name, currency, kind, opening) in [
        ("Карта", "RUB", "onBudget", "1000.50"),
        ("House", "EUR", "tracking", "300000"),
        ("Mortgage", "EUR", "tracking", "-120000"),
        ("Credit card", "USD", "onBudget", "-627.04"),
    ] {
        app.account(name, currency, kind, opening).await;
    }
    let card = account_named(&app, "Credit card").await;
    let body = json!({ "bankNumber": "nl91 abna 0417 1643 00", "keywords": ["ICS", "CARD"] });
    change(&app, "accounts", &card, body).await;

    let mortgage = account_named(&app, "Mortgage").await;
    change(&app, "accounts", &mortgage, json!({ "repayments": true })).await;

    let file = saved(&app).await;
    assert_eq!(
        file,
        format!(
            "{HEADER}\
             expense,Repairs,Home,,,,,,,\n\
             expense,Bakery,\"Food, drinks\",,,,,,,\n\
             expense,Groceries,\"Food, drinks\",\
             \"ALBERT HEIJN; \"\"QUOTED\"\", WITH COMMA; продукты\",,,,,,\n\
             expense,\"Loose \"\"ends\"\"\",,,,,,,,\n\
             expense,Another,,,,,,,,\n\
             income,Bakery,,,,,,,,\n\
             income,Salary,,ACME,,,,,,\n\
             account,Credit card,,ICS; CARD,USD,-627.04,2026-01-01,NL91ABNA0417164300,,\n\
             tracking,House,,,EUR,300000.00,2026-01-01,,,\n\
             tracking,Mortgage,,,EUR,-120000.00,2026-01-01,,yes,\n\
             account,Карта,,,RUB,1000.50,2026-01-01,,,\n"
        )
    );
    let other = App::new().await;
    assert_eq!(load(&other, &file, true).await, answer([2, 7, 4], 0, true));
    assert_eq!(everything(&other).await, everything(&app).await);
    assert_eq!(saved(&other).await, file);
    other.check().await;

    // The same file again changes nothing, in either app.
    for app in [&app, &other] {
        let before = (app.get("/categories").await, app.get("/accounts").await);
        assert_eq!(load(app, &file, false).await, answer([0, 0, 0], 0, false));
        assert_eq!(load(app, &file, true).await, answer([0, 0, 0], 0, true));
        let after = (app.get("/categories").await, app.get("/accounts").await);
        assert_eq!(after, before);
    }
}

/// The example of docs/configuration.md sets up an empty app.
#[tokio::test]
async fn the_example_of_the_docs_loads() {
    let document = std::fs::read_to_string("../docs/configuration.md")
        .unwrap()
        .replace("\r\n", "\n");
    let example = document
        .split("```csv configuration\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("an example file in docs/configuration.md");
    let app = App::new().await;
    // As many as the text above the example says.
    assert!(document.contains("3 groups, 7 categories and 4 accounts"));
    assert_eq!(load(&app, example, true).await, answer([3, 7, 4], 0, true));
    // Saved again, it is the same file.
    assert_eq!(saved(&app).await, example);
    app.check().await;
}
