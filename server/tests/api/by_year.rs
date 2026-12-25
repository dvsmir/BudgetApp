//! The scenarios of the trends spec about income, costs and repayments by year.

use serde_json::{Value, json};

use crate::support::{App, id};

/// The answer of Trends, of which these tests read the costs.
async fn costs(app: &App, month: &str) -> Value {
    app.get(&format!("/trends?month={month}")).await
}

fn of<'a>(trends: &'a Value, code: &str) -> &'a Value {
    kind(trends, "costs", code)
}

fn kind<'a>(trends: &'a Value, which: &str, code: &str) -> &'a Value {
    let mut all = trends[which].as_array().unwrap().iter();
    all.find(|c| c["currency"] == code).unwrap()
}

/// The amounts of a row, such as `10.00 -`, with a dash for what is not set.
fn amounts(row: &Value, which: &str) -> String {
    let all = row["amounts"].as_array().unwrap().iter();
    all.map(|y| y[which].as_str().unwrap_or("-"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn category(currency: &Value, wanted: i64) -> &Value {
    let mut all = { currency["groups"].as_array().unwrap().iter() }
        .flat_map(|g| g["rows"].as_array().unwrap());
    all.find(|c| c["id"] == wanted).unwrap()
}

/// An account with an opening date long before all entries.
async fn bank(app: &App, name: &str, currency: &str, kind: &str) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind,
        "openingBalance": "50000.00", "openingDate": "2022-01-01",
    });
    id(&app.post("/accounts", body).await)
}

async fn spend(app: &App, account: i64, date: &str, amount: &str, category: i64) {
    app.simple("expense", account, date, amount, category).await;
}

#[tokio::test]
async fn costs_are_expenses_minus_refunds() {
    let app = App::new().await;
    let main = bank(&app, "Main", "EUR", "onBudget").await;
    let mortgage = bank(&app, "Mortgage", "EUR", "tracking").await;
    let food = app.category("expense", "Groceries").await;
    let gifts = app.category("expense", "Gifts").await;
    let housing = app.category("expense", "Housing").await;
    let salary = app.category("income", "Salary").await;
    assert_eq!(costs(&app, "2026-12").await["costs"], json!([]));

    spend(&app, main, "2025-03-01", "6000", food).await;
    app.simple("refund", main, "2025-04-01", "100", food).await;
    spend(&app, main, "2025-05-01", "20", gifts).await;
    app.simple("refund", main, "2025-06-01", "50", gifts).await;
    app.simple("income", main, "2025-06-01", "9999", salary)
        .await;
    let side = |account, date| json!({ "accountId": account, "amount": "9360", "date": date });
    let paid = json!({
        "from": side(main, "2025-07-01"), "to": side(mortgage, "2025-07-01"), "categoryId": housing,
    });
    app.post("/transfers", paid).await;
    let change = json!({ "date": "2025-08-01", "change": "-70", "reason": "costs" });
    app.post(&format!("/accounts/{mortgage}/value-updates"), change)
        .await;

    let shown = costs(&app, "2025-12").await;
    let eur = of(&shown, "EUR");
    assert_eq!(amounts(category(eur, food), "total"), "5900.00");
    assert_eq!(amounts(category(eur, gifts), "total"), "-30.00");
    assert_eq!(amounts(&eur["sum"], "total"), "5870.00");
    let listed = eur["groups"][0]["rows"].as_array().unwrap();
    assert_eq!(listed.len(), 2, "the transfer is nowhere");
    assert_eq!(shown["costs"].as_array().unwrap().len(), 1);
    app.check().await;
}

#[tokio::test]
async fn years_have_no_gaps_and_archived_categories_stay() {
    let app = App::new().await;
    let main = bank(&app, "Main", "EUR", "onBudget").await;
    let rubles = bank(&app, "Rubles", "RUB", "onBudget").await;
    bank(&app, "Dollars", "USD", "onBudget").await;
    let care = app.category("expense", "Childcare").await;
    let food = app.category("expense", "Groceries").await;
    app.category("expense", "Never").await;
    spend(&app, main, "2022-05-01", "300", care).await;
    spend(&app, main, "2024-05-01", "200", food).await;
    spend(&app, rubles, "2025-05-01", "120000", food).await;
    app.ok(
        "PATCH",
        &format!("/categories/{care}?version=1"),
        json!({ "archived": true }),
    )
    .await;

    let shown = costs(&app, "2026-12").await;
    let codes: Vec<&Value> = { shown["costs"].as_array().unwrap().iter() }
        .map(|c| &c["currency"])
        .collect();
    assert_eq!(codes, ["EUR", "RUB"]);
    let (eur, rub) = (of(&shown, "EUR"), of(&shown, "RUB"));
    assert_eq!(eur["years"], json!([2022, 2023, 2024, 2025, 2026]));
    assert_eq!(rub["years"], json!([2025, 2026]));
    assert_eq!(
        amounts(category(eur, care), "total"),
        "300.00 0.00 0.00 0.00 0.00"
    );
    assert_eq!(
        amounts(&eur["sum"], "total"),
        "300.00 0.00 200.00 0.00 0.00"
    );
    assert_eq!(eur["sum"]["total"], "500.00");
    assert_eq!(amounts(category(rub, food), "total"), "120000.00 0.00");
    assert_eq!(eur["groups"][0]["rows"].as_array().unwrap().len(), 2);

    // An entry of a later year adds that year.
    spend(&app, main, "2027-01-05", "10", food).await;
    let shown = costs(&app, "2026-12").await;
    assert_eq!(of(&shown, "EUR")["years"][5], 2027);
}

#[tokio::test]
async fn categories_count_in_the_group_they_have_now() {
    let app = App::new().await;
    let main = bank(&app, "Main", "EUR", "onBudget").await;
    let going = app.category("expense", "Going out").await;
    let food = app.category("expense", "Groceries").await;
    let other = app.category("expense", "Other").await;
    let group = async |name| id(&app.post("/category-groups", json!({ "name": name })).await);
    let (meals, fun) = (group("Food").await, group("Fun").await);
    let put = async |category: i64, version: i64, group: i64| {
        let path = format!("/categories/{category}?version={version}");
        app.ok("PATCH", &path, json!({ "groupId": group })).await;
    };
    put(food, 1, meals).await;
    put(going, 1, meals).await;
    for (category, amount) in [(food, "5900"), (going, "1300"), (other, "40")] {
        spend(&app, main, "2025-05-01", amount, category).await;
    }
    let groups = |shown: &Value| -> Vec<(Value, String, usize)> {
        { of(shown, "EUR")["groups"].as_array().unwrap().iter() }
            .map(|g| {
                let count = g["rows"].as_array().unwrap().len();
                (g["groupId"].clone(), amounts(&g["sum"], "total"), count)
            })
            .collect()
    };
    let shown = costs(&app, "2025-12").await;
    let expected = [
        (json!(meals), "7200.00".to_owned(), 2),
        (Value::Null, "40.00".to_owned(), 1),
    ];
    assert_eq!(groups(&shown), expected);
    // In the order of the user, not by name.
    let first = &of(&shown, "EUR")["groups"][0]["rows"][0];
    assert_eq!(first["id"], food);

    put(going, 2, fun).await;
    let moved = costs(&app, "2025-12").await;
    let expected = [
        (json!(meals), "5900.00".to_owned(), 1),
        (json!(fun), "1300.00".to_owned(), 1),
        (Value::Null, "40.00".to_owned(), 1),
    ];
    assert_eq!(groups(&moved), expected);
    assert_eq!(of(&moved, "EUR")["sum"], of(&shown, "EUR")["sum"]);
}

#[tokio::test]
async fn averages_and_their_changes() {
    let app = App::new().await;
    let main = bank(&app, "Main", "EUR", "onBudget").await;
    let house = bank(&app, "House", "EUR", "tracking").await;
    let food = app.category("expense", "Groceries").await;
    let pets = app.category("expense", "Pets").await;
    // The ledger has costs since November 2024, so that year has two months.
    spend(&app, main, "2024-11-10", "1200", food).await;
    spend(&app, main, "2025-02-10", "6000", food).await;
    spend(&app, main, "2026-02-10", "4800", food).await;
    spend(&app, main, "2026-03-10", "640", pets).await;

    let shown = costs(&app, "2026-08").await;
    let eur = of(&shown, "EUR");
    let groceries = category(eur, food);
    assert_eq!(amounts(groceries, "average"), "600.00 500.00 600.00");
    assert_eq!(amounts(groceries, "change"), "- -100.00 100.00");
    let row = category(eur, pets);
    assert_eq!(amounts(row, "average"), "0.00 0.00 80.00");
    assert_eq!(amounts(row, "change"), "- 0.00 80.00");
    assert_eq!(amounts(&eur["sum"], "average"), "600.00 500.00 680.00");

    // A value that is stated ahead adds a year in which no month counts.
    let value = json!({ "date": "2027-02-01", "value": "60000" });
    app.post(&format!("/accounts/{house}/value-updates"), value)
        .await;
    let ahead = costs(&app, "2026-08").await;
    let groceries = category(of(&ahead, "EUR"), food);
    assert_eq!(amounts(groceries, "average"), "600.00 500.00 600.00 -");
    assert_eq!(amounts(groceries, "change"), "- -100.00 100.00 -");
}

#[tokio::test]
async fn income_and_repayments_have_the_years_of_the_costs() {
    let app = App::new().await;
    let main = bank(&app, "Main", "EUR", "onBudget").await;
    let rubles = bank(&app, "Rubles", "RUB", "onBudget").await;
    let savings = bank(&app, "Savings", "EUR", "tracking").await;
    let repaid = async |name: &str| {
        let body = json!({
            "name": name, "currency": "EUR", "type": "tracking", "repayments": true,
            "openingBalance": "-90000.00", "openingDate": "2022-01-01",
        });
        id(&app.post("/accounts", body).await)
    };
    let (mortgage, car) = (repaid("Mortgage").await, repaid("Car credit").await);
    let food = app.category("expense", "Groceries").await;
    let salary = app.category("income", "Salary").await;
    let bonus = app.category("income", "Bonus").await;
    let transfer = async |from: i64, to: i64, date: &str, amount: &str| {
        let side = |account| json!({ "accountId": account, "amount": amount, "date": date });
        let body = json!({ "from": side(from), "to": side(to) });
        app.post("/transfers", body).await;
    };
    let earn = async |account, date, amount, category| {
        app.simple("income", account, date, amount, category).await;
    };
    // Income since 2023, costs since 2024 and repayments since 2025.
    earn(main, "2023-01-25", "24000", salary).await;
    earn(main, "2025-01-25", "36000", salary).await;
    earn(main, "2025-03-25", "1200", bonus).await;
    earn(rubles, "2025-03-25", "5000", bonus).await;
    spend(&app, main, "2024-05-01", "600", food).await;
    transfer(main, mortgage, "2025-02-01", "9360").await;
    transfer(main, car, "2025-02-01", "2400").await;
    transfer(main, mortgage, "2026-02-01", "10080").await;
    // Neither savings nor a larger loan are repayments.
    transfer(main, savings, "2025-02-01", "500").await;
    transfer(mortgage, main, "2025-02-01", "10000").await;

    let shown = costs(&app, "2026-12").await;
    for which in ["income", "costs", "repayments"] {
        let years = &kind(&shown, which, "EUR")["years"];
        assert_eq!(*years, json!([2023, 2024, 2025, 2026]), "{which}");
    }
    let income = kind(&shown, "income", "EUR");
    let row = category(income, salary);
    assert_eq!(amounts(row, "total"), "24000.00 0.00 36000.00 0.00");
    assert_eq!(amounts(row, "average"), "2000.00 0.00 3000.00 0.00");
    assert_eq!(
        amounts(&income["sum"], "total"),
        "24000.00 0.00 37200.00 0.00"
    );
    let first = &income["groups"][0]["rows"][0];
    assert_eq!(first["id"], bonus, "by name");
    let repayments = kind(&shown, "repayments", "EUR");
    assert_eq!(
        amounts(category(repayments, mortgage), "total"),
        "0.00 0.00 9360.00 10080.00"
    );
    assert_eq!(
        amounts(category(repayments, car), "change"),
        "- 0.00 200.00 -200.00"
    );
    assert_eq!(repayments["sum"]["total"], "21840.00");
    assert_eq!(repayments["groups"][0]["rows"].as_array().unwrap().len(), 2);
    // Rubles only have income.
    assert_eq!(kind(&shown, "income", "RUB")["years"], json!([2025, 2026]));
    assert_eq!(shown["costs"].as_array().unwrap().len(), 1);
    assert_eq!(shown["repayments"].as_array().unwrap().len(), 1);
    app.check().await;
}
