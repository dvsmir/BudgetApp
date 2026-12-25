//! Planned income and savings in the budget. It is December 2026, unless a test says otherwise.

use serde_json::{Value, json};

use crate::budget::assign;
use crate::support::{App, id};

struct Household {
    app: App,
    bank: i64,
    savings: i64,
    salary: i64,
    food: i64,
}

/// A bank account with this much money, a savings account, and a budget from November 2026.
async fn household(opening: &str) -> Household {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", opening).await;
    let savings = app.account("Savings", "EUR", "tracking", "0").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Groceries").await;
    let start = json!({ "month": "2026-11", "expected": null });
    app.ok("PUT", "/budget/first-month", start).await;
    Household {
        app,
        bank,
        savings,
        salary,
        food,
    }
}

fn income(category: i64, month: &str, amount: &str, expected: &str) -> Value {
    json!({
        "categoryId": category, "currency": "EUR", "month": month,
        "amount": amount, "expected": expected,
    })
}

fn saving(account: i64, month: &str, amount: &str, expected: &str) -> Value {
    json!({
        "accountId": account, "currency": "EUR", "month": month,
        "amount": amount, "expected": expected,
    })
}

const INCOME: &str = "/budget/planned-income";
const SAVINGS: &str = "/budget/planned-savings";

impl Household {
    async fn plan_income(&self, month: &str, amount: &str) {
        let body = income(self.salary, month, amount, "0");
        self.app.ok("PUT", INCOME, body).await;
    }

    async fn plan_savings(&self, month: &str, amount: &str) {
        let body = saving(self.savings, month, amount, "0");
        self.app.ok("PUT", SAVINGS, body).await;
    }

    async fn earn(&self, date: &str, amount: &str) {
        self.app
            .simple("income", self.bank, date, amount, self.salary)
            .await;
    }

    async fn transfer(&self, from: i64, to: i64, date: &str, amount: &str, category: Option<i64>) {
        let side = |account| json!({ "accountId": account, "amount": amount, "date": date });
        let body = json!({ "from": side(from), "to": side(to), "categoryId": category });
        self.app.post("/transfers", body).await;
    }

    async fn save(&self, date: &str, amount: &str) {
        self.transfer(self.bank, self.savings, date, amount, None)
            .await;
    }

    async fn view(&self, month: &str, current: &str) -> Value {
        let path = format!("/budget?month={month}&currentMonth={current}");
        self.app.get(&path).await["currencies"][0].clone()
    }

    /// Ready to assign, what is left in the month, and what waits.
    async fn left_at(&self, month: &str, current: &str) -> String {
        let budget = self.view(month, current).await;
        ["readyToAssign", "leftToAssign", "waiting"]
            .map(|name| budget[name].as_str().unwrap().to_owned())
            .join(" ")
    }

    async fn left(&self, month: &str) -> String {
        self.left_at(month, "2026-12").await
    }

    /// Planned, actual and open, and the average, of the only row.
    async fn row(&self, kind: &str, month: &str, current: &str) -> String {
        let budget = self.view(month, current).await;
        let rows = budget[kind]["rows"].as_array().unwrap();
        assert!(rows.len() < 2, "{rows:?}");
        let Some(row) = rows.first() else {
            return "none".into();
        };
        for name in ["planned", "actual", "open"] {
            assert_eq!(row[name], budget[kind][name]);
        }
        ["planned", "actual", "open", "average"]
            .map(|name| row[name].as_str().unwrap_or("-").to_owned())
            .join(" ")
    }
}

#[tokio::test]
async fn a_plan_is_no_money() {
    let h = household("1000").await;
    h.earn("2026-11-05", "2000").await;
    let elsewhere = [
        "/dashboard?year=2026&month=2026-12",
        "/dashboard?year=2027&month=2026-12",
        "/trends?month=2026-12",
        "/transactions",
    ];
    let mut before = vec![];
    for path in elsewhere {
        before.push(h.app.get(path).await);
    }
    h.plan_income("2027-03", "3000").await;
    h.plan_savings("2027-03", "300").await;
    let march = h.view("2027-03", "2026-12").await;
    assert_eq!(march["income"]["planned"], "3000.00");
    assert_eq!(march["income"]["actual"], "0.00");
    assert_eq!(march["income"]["rows"][0]["id"], h.salary);
    assert_eq!(march["savings"]["rows"][0]["id"], h.savings);
    assert_eq!(march["savings"]["open"], "300.00");
    for (path, before) in elsewhere.into_iter().zip(before) {
        assert_eq!(h.app.get(path).await, before, "{path}");
    }
    assert_eq!(h.app.balance(h.savings).await, "0.00");
    h.app.check().await;
}

#[tokio::test]
async fn wrong_plans_are_refused() {
    let h = household("1000").await;
    let mortgage = h.app.account("Mortgage", "EUR", "tracking", "-9").await;
    let path = format!("/accounts/{mortgage}?version=1");
    let body = json!({ "repayments": true });
    h.app.ok("PATCH", &path, body).await;
    let closed = h.app.account("Closed", "EUR", "tracking", "0").await;
    let path = format!("/accounts/{closed}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;
    let old = h.app.category("income", "Old").await;
    let path = format!("/categories/{old}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;

    for (path, body, field) in [
        (INCOME, income(h.food, "2026-12", "1", "0"), "categoryId"),
        (INCOME, income(old, "2026-12", "1", "0"), "categoryId"),
        (INCOME, income(99, "2026-12", "1", "0"), "categoryId"),
        (INCOME, income(h.salary, "2026-12", "-1", "0"), "amount"),
        (INCOME, income(h.salary, "2026-10", "1", "0"), "month"),
        (SAVINGS, saving(h.bank, "2026-12", "1", "0"), "accountId"),
        (SAVINGS, saving(mortgage, "2026-12", "1", "0"), "accountId"),
        (SAVINGS, saving(closed, "2026-12", "1", "0"), "accountId"),
        (SAVINGS, saving(99, "2026-12", "1", "0"), "accountId"),
        (SAVINGS, saving(h.savings, "2026-12", "-1", "0"), "amount"),
        (SAVINGS, saving(h.savings, "2026-10", "1", "0"), "month"),
    ] {
        let refused = h.app.refused("PUT", path, body.clone()).await;
        assert_eq!(refused, (422, "invalid".into(), field.into()), "{body}");
    }
    assert_eq!(h.row("income", "2026-12", "2026-12").await, "none");
    assert_eq!(h.row("savings", "2026-12", "2026-12").await, "none");
}

#[tokio::test]
async fn a_newer_plan_is_not_overwritten() {
    let h = household("1000").await;
    h.plan_income("2026-12", "3000").await;
    h.plan_savings("2026-12", "300").await;
    let body = income(h.salary, "2026-12", "3100", "3000");
    h.app.ok("PUT", INCOME, body).await;
    let body = saving(h.savings, "2026-12", "310", "300");
    h.app.ok("PUT", SAVINGS, body).await;
    for (path, body) in [
        (INCOME, income(h.salary, "2026-12", "3200", "3000")),
        (SAVINGS, saving(h.savings, "2026-12", "320", "300")),
    ] {
        let refused = h.app.refused("PUT", path, body).await;
        assert_eq!((refused.0, refused.1.as_str()), (409, "version_conflict"));
    }
    let december = h.view("2026-12", "2026-12").await;
    assert_eq!(december["income"]["planned"], "3100.00");
    assert_eq!(december["savings"]["planned"], "310.00");
    // Zero removes the plan.
    let body = income(h.salary, "2026-12", "0", "3100");
    h.app.ok("PUT", INCOME, body).await;
    assert_eq!(h.row("income", "2026-12", "2026-12").await, "none");
}

#[tokio::test]
async fn income_replaces_its_plan() {
    let h = household("0").await;
    h.plan_income("2026-12", "3000").await;
    h.earn("2026-12-20", "2900").await;
    assert_eq!(
        h.row("income", "2026-12", "2026-12").await,
        "3000.00 2900.00 100.00 -"
    );
    assert_eq!(h.left("2026-12").await, "2900.00 3000.00 0.00");
    h.earn("2026-12-21", "300").await;
    assert_eq!(
        h.row("income", "2026-12", "2026-12").await,
        "3000.00 3200.00 0.00 -"
    );
    assert_eq!(h.left("2026-12").await, "3200.00 3200.00 0.00");
}

#[tokio::test]
async fn planned_income_that_never_came_stops_counting() {
    let h = household("0").await;
    h.plan_income("2027-03", "500").await;
    assign(&h.app, h.food, "EUR", "2027-03", "500").await;
    assert_eq!(h.left_at("2027-03", "2027-03").await, "0.00 0.00 500.00");
    // April begins.
    for viewed in ["2027-03", "2027-04"] {
        let left = h.left_at(viewed, "2027-04").await;
        assert_eq!(left, "-500.00 -500.00 0.00");
    }
    assert_eq!(
        h.row("income", "2027-03", "2027-04").await,
        "500.00 0.00 0.00 -"
    );
    let march = h.view("2027-03", "2027-04").await;
    assert_eq!(march["categories"][0]["assigned"], "500.00");
}

#[tokio::test]
async fn planned_income_can_be_assigned_before_it_arrives() {
    let h = household("1000").await;
    h.plan_income("2026-12", "3000").await;
    assert_eq!(h.left("2026-12").await, "1000.00 4000.00 0.00");
    assign(&h.app, h.food, "EUR", "2026-12", "2500").await;
    assert_eq!(h.left("2026-12").await, "0.00 1500.00 1500.00");
    h.earn("2026-12-23", "3000").await;
    assert_eq!(h.left("2026-12").await, "1500.00 1500.00 0.00");
}

#[tokio::test]
async fn a_later_month_uses_its_own_income_first() {
    let h = household("1000").await;
    h.plan_income("2027-03", "3000").await;
    assign(&h.app, h.food, "EUR", "2027-03", "2800").await;
    for month in ["2026-11", "2026-12", "2027-01", "2027-02"] {
        assert_eq!(h.left(month).await, "1000.00 1000.00 0.00", "{month}");
    }
    assert_eq!(h.left("2027-03").await, "1000.00 1200.00 0.00");
    let december = h.view("2026-12", "2026-12").await;
    assert_eq!(december["assignedLater"], "2800.00");

    // 500.00 more than March gets has to be there before.
    let body = json!({
        "categoryId": h.food, "currency": "EUR", "month": "2027-03",
        "amount": "3500", "expected": "2800",
    });
    h.app.ok("PUT", "/budget/assignments", body).await;
    for month in ["2026-12", "2027-01", "2027-02", "2027-03"] {
        assert_eq!(h.left(month).await, "500.00 500.00 0.00", "{month}");
    }
}

#[tokio::test]
async fn moving_can_use_planned_income_of_the_month() {
    let h = household("0").await;
    h.plan_income("2027-01", "1500").await;
    let body = |month: &str, amount: &str| {
        json!({
            "month": month, "currentMonth": "2026-12", "currency": "EUR",
            "to": h.food, "amount": amount,
        })
    };
    let too_early = body("2026-12", "200");
    let refused = h.app.refused("POST", "/budget/moves", too_early).await;
    assert_eq!(refused.2, "amount");
    let too_much = body("2027-01", "1500.01");
    let reply = h.app.call("POST", "/budget/moves", too_much).await;
    let message = "Ready to Assign has 1500.00 EUR available.";
    assert_eq!(reply.body["message"], message);
    h.app.post("/budget/moves", body("2027-01", "200")).await;
    assert_eq!(h.left("2027-01").await, "0.00 1300.00 0.00");
}

#[tokio::test]
async fn savings_are_set_apart_until_they_are_moved() {
    let h = household("1000").await;
    h.plan_savings("2026-12", "300").await;
    assert_eq!(h.left("2026-12").await, "700.00 700.00 0.00");
    assert_eq!(h.app.balance(h.bank).await, "1000.00");
    h.save("2026-12-10", "200").await;
    assert_eq!(
        h.row("savings", "2026-12", "2026-12").await,
        "300.00 200.00 100.00 -"
    );
    assert_eq!(h.left("2026-12").await, "700.00 700.00 0.00");
    // What was not moved can be assigned again in January.
    assert_eq!(h.left_at("2027-01", "2027-01").await, "800.00 800.00 0.00");
    h.save("2026-12-11", "100").await;
    assert_eq!(h.left("2026-12").await, "700.00 700.00 0.00");

    // Money that comes back can be assigned, and does not ask for the transfer again.
    h.transfer(h.savings, h.bank, "2026-12-12", "50", None)
        .await;
    assert_eq!(
        h.row("savings", "2026-12", "2026-12").await,
        "300.00 300.00 0.00 -"
    );
    assert_eq!(h.left("2026-12").await, "750.00 750.00 0.00");
}

#[tokio::test]
async fn a_transfer_with_a_category_is_no_planned_saving() {
    let h = household("1000").await;
    assign(&h.app, h.food, "EUR", "2026-12", "300").await;
    h.plan_savings("2026-12", "300").await;
    assert_eq!(h.left("2026-12").await, "400.00 400.00 0.00");
    h.transfer(h.bank, h.savings, "2026-12-10", "300", Some(h.food))
        .await;
    assert_eq!(
        h.row("savings", "2026-12", "2026-12").await,
        "300.00 0.00 300.00 -"
    );
    assert_eq!(h.left("2026-12").await, "400.00 400.00 0.00");
}

#[tokio::test]
async fn savings_in_another_currency_count_where_the_money_left() {
    let h = household("1000").await;
    let broker = h.app.account("Broker", "USD", "tracking", "0").await;
    h.app
        .ok("PUT", SAVINGS, saving(broker, "2026-12", "100", "0"))
        .await;
    // It leaves in December and arrives in January.
    let body = json!({
        "from": { "accountId": h.bank, "amount": "60", "date": "2026-12-31" },
        "to": { "accountId": broker, "amount": "66", "date": "2027-01-02" },
    });
    h.app.post("/transfers", body).await;
    assert_eq!(
        h.row("savings", "2026-12", "2026-12").await,
        "100.00 60.00 40.00 -"
    );
    assert_eq!(h.row("savings", "2027-01", "2026-12").await, "none");
}

#[tokio::test]
async fn plans_of_archived_things_do_not_count() {
    let h = household("1000").await;
    h.plan_savings("2027-01", "300").await;
    h.plan_income("2026-12", "50").await;
    assert_eq!(h.left("2027-01").await, "700.00 750.00 0.00");
    let account = h.app.find_account(h.savings).await;
    let path = format!("/accounts/{}?version={}", h.savings, account["version"]);
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;
    let path = format!("/categories/{}?version=1", h.salary);
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;
    assert_eq!(h.left("2027-01").await, "1000.00 1000.00 0.00");
    // It is listed where it has an amount.
    let january = h.row("savings", "2027-01", "2026-12").await;
    assert_eq!(january, "300.00 0.00 0.00 -");

    // The same for an account that gets regular repayments.
    let path = format!(
        "/accounts/{}?version={}",
        h.savings,
        h.app.find_account(h.savings).await["version"]
    );
    let body = json!({ "archived": false, "repayments": true });
    h.app.ok("PATCH", &path, body).await;
    assert_eq!(h.left("2027-01").await, "1000.00 1000.00 0.00");
    h.app.check().await;
}

#[tokio::test]
async fn copying_a_month_copies_its_plans() {
    let h = household("5000").await;
    let bonus = h.app.category("income", "Bonus").await;
    h.plan_income("2026-12", "3000").await;
    h.app
        .ok("PUT", INCOME, income(bonus, "2026-12", "400", "0"))
        .await;
    h.app
        .ok("PUT", INCOME, income(bonus, "2027-01", "10", "0"))
        .await;
    h.plan_savings("2026-12", "300").await;
    let copyable = h.view("2027-01", "2026-12").await["copyable"].clone();
    let expected = json!({ "assigned": "0.00", "income": "3000.00", "savings": "300.00" });
    assert_eq!(copyable, expected);
    let copy =
        |expected: Value| json!({ "month": "2027-01", "currency": "EUR", "expected": expected });
    let old = json!({ "assigned": "0.00", "income": "3000.00", "savings": "0.00" });
    let refused = h.app.refused("POST", "/budget/copies", copy(old)).await;
    assert_eq!(refused.1, "version_conflict");
    h.app.post("/budget/copies", copy(expected)).await;
    let january = h.view("2027-01", "2026-12").await;
    assert_eq!(january["income"]["planned"], "3010.00");
    assert_eq!(january["savings"]["planned"], "300.00");
    let nothing = json!({ "assigned": "0.00", "income": "0.00", "savings": "0.00" });
    assert_eq!(january["copyable"], nothing);

    // Neither an archived account nor one with regular repayments is copied.
    let account = h.app.find_account(h.savings).await;
    let path = format!("/accounts/{}?version={}", h.savings, account["version"]);
    let body = json!({ "repayments": true });
    h.app.ok("PATCH", &path, body).await;
    let february = h.view("2027-02", "2026-12").await;
    assert_eq!(february["copyable"]["income"], "3010.00");
    assert_eq!(february["copyable"]["savings"], "0.00");
}

#[tokio::test]
async fn what_is_planned_cannot_disappear() {
    let h = household("0").await;
    h.plan_income("2026-12", "500").await;
    h.plan_savings("2026-12", "300").await;

    let later = json!({ "month": "2027-01", "expected": "2026-11" });
    let reply = h.app.call("PUT", "/budget/first-month", later).await;
    let message = "December 2026 has plans, so budgeting cannot start later.";
    assert_eq!(reply.body["message"], message);

    let path = format!("/categories/{}?version=1", h.salary);
    let refused = h.app.refused("DELETE", &path, Value::Null).await;
    assert_eq!((refused.0, refused.1.as_str()), (409, "in_use"));

    let version = h.app.find_account(h.savings).await["version"].clone();
    let path = format!("/accounts/{}?version={version}", h.savings);
    let reply = h.app.call("DELETE", &path, Value::Null).await;
    assert_eq!(reply.status, 409);
    let message = reply.body["message"].as_str().unwrap();
    assert!(message.contains("planned savings"), "{message}");
    for (body, field) in [
        (json!({ "type": "onBudget" }), "type"),
        (json!({ "currency": "USD" }), "currency"),
    ] {
        let refused = h.app.refused("PATCH", &path, body).await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    assert_eq!(h.left("2026-12").await, "0.00 200.00 300.00");
    h.app.check().await;
}

#[tokio::test]
async fn averages_of_twelve_complete_months() {
    let h = household("0").await;
    let home = h.app.category("expense", "Housing").await;
    let loan = h.app.account("Loan", "EUR", "tracking", "-9000").await;
    // Older than twelve months, and of the current month, so neither counts.
    for date in ["2025-11-30", "2026-12-01"] {
        h.earn(date, "9999").await;
        h.save(date, "9999").await;
        h.app.simple("expense", h.bank, date, "9999", h.food).await;
    }
    h.earn("2025-12-01", "1200").await;
    h.earn("2026-11-30", "1200").await;
    h.save("2026-05-05", "600").await;
    // Money that comes back does not lower the average.
    h.transfer(h.savings, h.bank, "2026-05-06", "600", None)
        .await;
    h.app
        .simple("expense", h.bank, "2026-01-01", "4900", h.food)
        .await;
    h.app
        .simple("refund", h.bank, "2026-02-01", "100", h.food)
        .await;
    for month in 1..=11 {
        let date = format!("2026-{month:02}-05");
        h.transfer(h.bank, loan, &date, "980", Some(home)).await;
    }
    h.transfer(h.bank, loan, "2025-12-05", "980", Some(home))
        .await;
    // Every viewed month has the same averages.
    for month in ["2026-11", "2026-12", "2027-06"] {
        let budget = h.view(month, "2026-12").await;
        assert_eq!(budget["income"]["rows"][0]["average"], "200.00");
        assert_eq!(budget["savings"]["rows"][0]["average"], "50.00");
        let averages = budget["averages"].as_array().unwrap();
        let of = |category: i64| {
            let found = averages.iter().find(|a| a["categoryId"] == category);
            found.unwrap()["average"].clone()
        };
        assert_eq!((of(h.food), of(home)), (json!("400.00"), json!("980.00")));
    }
}

#[tokio::test]
async fn averages_of_a_short_history() {
    let h = household("0").await;
    let gift = h.app.category("expense", "Gifts").await;
    let body = h
        .app
        .simple("expense", h.bank, "2026-10-20", "300", h.food)
        .await;
    assert!(id(&body) > 0);
    h.app
        .simple("expense", h.bank, "2026-11-02", "400", h.food)
        .await;
    // More refunds than expenses.
    h.app
        .simple("refund", h.bank, "2026-11-03", "10", gift)
        .await;
    let averages = h.view("2026-12", "2026-12").await["averages"].clone();
    let expected = json!([{ "categoryId": h.food, "average": "350.00" }]);
    assert_eq!(averages, expected);
    // In the first month, nothing is complete.
    let averages = h.view("2026-11", "2026-10").await["averages"].clone();
    assert_eq!(averages, json!([]));
}

#[tokio::test]
async fn undoing_an_import_keeps_a_category_with_planned_income() {
    let h = household("0").await;
    let content = "Date,Account,Amount,Type,Category\n\
                   2026-12-01,Bank,40,income,Rent\n\
                   2026-12-01,Bank,50,income,Gifts\n";
    let mut file = json!({ "fileName": "test.csv", "content": content, "include": [] });
    let checked = h.app.post("/imports/check", file.clone()).await;
    file["fingerprint"] = checked["fingerprint"].clone();
    let imported = h.app.post("/imports", file).await;
    let named = |all: Value, name: &str| {
        let all = all.as_array().unwrap().clone();
        all.iter().find(|c| c["name"] == name).map(id)
    };
    let rent = named(h.app.get("/categories").await, "Rent").unwrap();
    h.app
        .ok("PUT", INCOME, income(rent, "2027-01", "40", "0"))
        .await;
    let path = format!("/imports/{}", imported["id"]);
    h.app.ok("DELETE", &path, Value::Null).await;
    let left = h.app.get("/categories").await;
    assert_eq!(named(left.clone(), "Rent"), Some(rent));
    assert_eq!(named(left, "Gifts"), None);
    assert_eq!(h.left("2027-01").await, "0.00 40.00 0.00");
    h.app.check().await;
}
