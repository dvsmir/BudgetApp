use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::support::{App, id, simple};

/// The budget of one currency as the API returns it.
pub async fn view(app: &App, month: &str, currency: &str) -> Value {
    let budget = app
        .get(&format!("/budget?month={month}&currentMonth=2026-12"))
        .await;
    let all = budget["currencies"].as_array().unwrap();
    let found = all.iter().find(|c| c["currency"] == currency);
    found.expect("the currency has a budget").clone()
}

/// `before assigned activity available` of a category.
async fn amounts(app: &App, month: &str, currency: &str, category: i64) -> String {
    let budget = view(app, month, currency).await;
    let all = budget["categories"].as_array().unwrap();
    match all.iter().find(|c| c["categoryId"] == category) {
        Some(found) => ["before", "assigned", "activity", "available"]
            .map(|name| found[name].as_str().unwrap())
            .join(" "),
        None => "0.00 0.00 0.00 0.00".into(),
    }
}

async fn ready(app: &App, currency: &str) -> String {
    let budget = view(app, "2026-12", currency).await;
    budget["readyToAssign"].as_str().unwrap().to_owned()
}

async fn start(app: &App, month: &str) {
    let body = json!({ "month": month, "expected": null });
    app.ok("PUT", "/budget/first-month", body).await;
}

fn assignment(category: i64, currency: &str, month: &str, amount: &str, expected: &str) -> Value {
    json!({
        "categoryId": category, "currency": currency, "month": month,
        "amount": amount, "expected": expected,
    })
}

/// Assigns money to a category that has none in that month.
pub async fn assign(app: &App, category: i64, currency: &str, month: &str, amount: &str) {
    let body = assignment(category, currency, month, amount, "0");
    app.ok("PUT", "/budget/assignments", body).await;
}

fn transfer(from: (i64, &str), to: (i64, &str), date: &str, category: Option<i64>) -> Value {
    json!({
        "from": { "accountId": from.0, "amount": from.1, "date": date },
        "to": { "accountId": to.0, "amount": to.1, "date": date },
        "categoryId": category,
    })
}

/// A household with a EUR account, whose budget starts in December 2026.
struct Household {
    app: App,
    bank: i64,
    food: i64,
    home: i64,
}

async fn household(opening: &str) -> Household {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", opening).await;
    let food = app.category("expense", "Groceries").await;
    let home = app.category("expense", "Household").await;
    start(&app, "2026-12").await;
    Household {
        app,
        bank,
        food,
        home,
    }
}

#[tokio::test]
async fn earlier_entries_count_only_in_the_balances() {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "1000").await;
    let food = app.category("expense", "Groceries").await;
    app.simple("expense", bank, "2026-11-30", "200", food).await;

    let none = app.get("/budget?month=2026-12&currentMonth=2026-12").await;
    assert_eq!(none, json!({ "firstMonth": null, "currencies": [] }));
    let early = assignment(food, "EUR", "2026-12", "1", "0");
    let refused = app.refused("PUT", "/budget/assignments", early).await;
    assert_eq!(refused, (422, "invalid".into(), "month".into()));

    start(&app, "2026-12").await;
    assert_eq!(
        amounts(&app, "2026-12", "EUR", food).await,
        "0.00 0.00 0.00 0.00"
    );
    assert_eq!(ready(&app, "EUR").await, "800.00");
    let before = app.get("/budget?month=2026-11&currentMonth=2026-12").await;
    assert_eq!(before, json!({ "firstMonth": "2026-12", "currencies": [] }));

    // Start earlier after all.
    let body = json!({ "month": "2026-11", "expected": "2026-12" });
    app.ok("PUT", "/budget/first-month", body).await;
    assert_eq!(
        amounts(&app, "2026-11", "EUR", food).await,
        "0.00 0.00 -200.00 -200.00"
    );
    assert_eq!(ready(&app, "EUR").await, "1000.00");
}

#[tokio::test]
async fn the_start_cannot_pass_assigned_money_or_a_newer_choice() {
    let h = household("1000").await;
    let change = |month: &str, expected: Value| json!({ "month": month, "expected": expected });
    let path = "/budget/first-month";
    for outdated in [json!(null), json!("2026-10")] {
        let refused = h
            .app
            .refused("PUT", path, change("2026-11", outdated))
            .await;
        assert_eq!(refused.1, "version_conflict");
    }

    assign(&h.app, h.food, "EUR", "2026-12", "10").await;
    let later = change("2027-01", json!("2026-12"));
    let refused = h.app.call("PUT", path, later.clone()).await;
    assert_eq!(refused.status, 422);
    let message = refused.body["message"].as_str().unwrap();
    assert!(
        message.contains("December 2026 has assignments"),
        "{message}"
    );

    // Without assigned money it can start later.
    let back = assignment(h.food, "EUR", "2026-12", "0", "10");
    h.app.ok("PUT", "/budget/assignments", back).await;
    h.app.ok("PUT", path, later).await;
    let budget = h
        .app
        .get("/budget?month=2027-01&currentMonth=2026-12")
        .await;
    assert_eq!(budget["firstMonth"], "2027-01");
}

#[tokio::test]
async fn assigning_takes_money_from_ready_to_assign() {
    let h = household("1000").await;
    assign(&h.app, h.food, "EUR", "2026-12", "400").await;
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.food).await,
        "0.00 400.00 0.00 400.00"
    );
    assert_eq!(ready(&h.app, "EUR").await, "600.00");

    let less = assignment(h.food, "EUR", "2026-12", "350", "400");
    h.app.ok("PUT", "/budget/assignments", less).await;
    assert_eq!(ready(&h.app, "EUR").await, "650.00");
    h.app.check().await;
}

#[tokio::test]
async fn one_category_holds_each_currency_separately() {
    let h = household("1000").await;
    h.app.account("Rubles", "RUB", "onBudget", "50000").await;
    assign(&h.app, h.home, "EUR", "2026-12", "300").await;
    assign(&h.app, h.home, "RUB", "2026-12", "20000").await;
    for (currency, expected, left) in [
        ("EUR", "0.00 300.00 0.00 300.00", "700.00"),
        ("RUB", "0.00 20000.00 0.00 20000.00", "30000.00"),
    ] {
        let shown = amounts(&h.app, "2026-12", currency, h.home).await;
        assert_eq!(shown, expected);
        assert_eq!(ready(&h.app, currency).await, left);
    }
    // There is no account in dollars, so there is no budget in dollars.
    let budget = h
        .app
        .get("/budget?month=2026-12&currentMonth=2026-12")
        .await;
    assert_eq!(budget["currencies"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn money_goes_only_to_active_expense_categories_and_budget_months() {
    let h = household("1000").await;
    let salary = h.app.category("income", "Salary").await;
    let old = h.app.category("expense", "Old").await;
    let path = format!("/categories/{old}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;

    for (category, month, amount, field) in [
        (salary, "2026-12", "1", "categoryId"),
        (old, "2026-12", "1", "categoryId"),
        (99, "2026-12", "1", "categoryId"),
        (h.food, "2026-11", "1", "month"),
        (h.food, "2026-13", "1", ""),
        (h.food, "2026-12", "1.234", ""),
    ] {
        let body = assignment(category, "EUR", month, amount, "0");
        let refused = h.app.refused("PUT", "/budget/assignments", body).await;
        assert_eq!(refused, (422, "invalid".into(), field.into()), "{month}");
        if category != h.food {
            let body = json!({ "month": month, "currentMonth": "2026-12", "currency": "EUR", "to": category, "amount": "1" });
            let refused = h.app.refused("POST", "/budget/moves", body).await;
            assert_eq!(refused.2, "to");
        }
    }
    assert_eq!(ready(&h.app, "EUR").await, "1000.00");
}

#[tokio::test]
async fn expenses_and_refunds_are_activity_and_money_carries_over() {
    let h = household("1000").await;
    assign(&h.app, h.home, "EUR", "2026-12", "200").await;
    let receipt = |household: &str, total: &str| {
        json!({
            "accountId": h.bank, "date": "2026-12-31", "amount": total,
            "lines": [
                { "type": "expense", "amount": "60", "categoryId": h.food },
                { "type": "expense", "amount": household, "categoryId": h.home },
            ],
        })
    };
    let saved = h
        .app
        .post("/transactions", receipt("27.40", "-87.40"))
        .await;
    h.app
        .simple("refund", h.bank, "2026-12-01", "15", h.home)
        .await;
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.home).await,
        "0.00 200.00 -12.40 187.60"
    );
    assert_eq!(ready(&h.app, "EUR").await, "800.00");

    assign(&h.app, h.home, "EUR", "2027-01", "100").await;
    assert_eq!(
        amounts(&h.app, "2027-01", "EUR", h.home).await,
        "187.60 100.00 0.00 287.60"
    );

    // A correction of an old entry reaches every later month.
    let path = format!("/transactions/{}?version=1", id(&saved));
    h.app.ok("PUT", &path, receipt("37.40", "-97.40")).await;
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.home).await,
        "0.00 200.00 -22.40 177.60"
    );
    assert_eq!(
        amounts(&h.app, "2027-06", "EUR", h.home).await,
        "277.60 0.00 0.00 277.60"
    );
    assert_eq!(ready(&h.app, "EUR").await, "700.00");
    h.app.check().await;
}

#[tokio::test]
async fn a_categorised_exchange_moves_money_between_currencies() {
    let h = household("5000").await;
    let rubles = h.app.account("Rubles", "RUB", "onBudget", "0").await;
    let savings = h.app.category("expense", "Savings").await;
    assign(&h.app, savings, "EUR", "2026-12", "1800").await;

    let exchange = transfer(
        (h.bank, "1000"),
        (rubles, "95000"),
        "2026-12-10",
        Some(savings),
    );
    h.app.post("/transfers", exchange).await;
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", savings).await,
        "0.00 1800.00 -1000.00 800.00"
    );
    assert_eq!(
        amounts(&h.app, "2026-12", "RUB", savings).await,
        "0.00 0.00 95000.00 95000.00"
    );
    assert_eq!(ready(&h.app, "EUR").await, "3200.00");
    assert_eq!(ready(&h.app, "RUB").await, "0.00");
    for (currency, moved) in [("EUR", "-1000.00"), ("RUB", "95000.00")] {
        let budget = view(&h.app, "2026-12", currency).await;
        assert_eq!(budget["categories"][0]["moved"], moved);
        assert_eq!(budget["categories"][0]["spending"], "0.00");
    }

    // Without a category, the money goes through Ready to Assign.
    let exchange = transfer((h.bank, "1000"), (rubles, "95000"), "2026-12-11", None);
    h.app.post("/transfers", exchange).await;
    assert_eq!(ready(&h.app, "EUR").await, "2200.00");
    assert_eq!(ready(&h.app, "RUB").await, "95000.00");
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", savings).await,
        "0.00 1800.00 -1000.00 800.00"
    );
}

#[tokio::test]
async fn paying_a_loan_uses_the_money_of_its_category() {
    let h = household("2000").await;
    let mortgage = h
        .app
        .account("Mortgage", "EUR", "tracking", "-120000")
        .await;
    assign(&h.app, h.home, "EUR", "2026-12", "700").await;
    let payment = transfer(
        (h.bank, "600"),
        (mortgage, "600"),
        "2026-12-05",
        Some(h.home),
    );
    h.app.post("/transfers", payment).await;
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.home).await,
        "0.00 700.00 -600.00 100.00"
    );
    assert_eq!(ready(&h.app, "EUR").await, "1300.00");
}

#[tokio::test]
async fn ready_to_assign_follows_on_budget_money_without_a_category() {
    let h = household("1000").await;
    let salary = h.app.category("income", "Salary").await;
    let car = h.app.account("Car", "EUR", "tracking", "10000").await;
    let second = h.app.account("Second", "EUR", "onBudget", "50").await;
    assert_eq!(ready(&h.app, "EUR").await, "1050.00");

    h.app
        .simple("income", h.bank, "2026-12-01", "3000", salary)
        .await;
    assert_eq!(ready(&h.app, "EUR").await, "4050.00");
    h.app
        .simple("expense", h.bank, "2026-12-02", "50", h.food)
        .await;
    assert_eq!(ready(&h.app, "EUR").await, "4050.00");
    let value = json!({ "date": "2026-12-03", "value": "10800" });
    h.app
        .post(&format!("/accounts/{car}/value-updates"), value)
        .await;
    assert_eq!(ready(&h.app, "EUR").await, "4050.00");
    let plain = transfer((h.bank, "500"), (second, "500"), "2026-12-04", None);
    h.app.post("/transfers", plain).await;
    assert_eq!(ready(&h.app, "EUR").await, "4050.00");

    // Archived accounts still hold money.
    let path = format!("/accounts/{second}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;
    assert_eq!(ready(&h.app, "EUR").await, "4050.00");
}

#[tokio::test]
async fn future_months_use_money_now() {
    let h = household("500").await;
    assign(&h.app, h.food, "EUR", "2026-12", "400").await;
    assign(&h.app, h.food, "EUR", "2027-01", "60").await;

    let december = view(&h.app, "2026-12", "EUR").await;
    assert_eq!(december["readyToAssign"], "40.00");
    assert_eq!(december["assignedLater"], "60.00");
    assert_eq!(december["categories"][0]["available"], "400.00");
    let january = view(&h.app, "2027-01", "EUR").await;
    assert_eq!(january["readyToAssign"], "40.00");
    assert_eq!(january["assignedLater"], "0.00");
    assert_eq!(january["categories"][0]["available"], "460.00");
}

#[tokio::test]
async fn corrected_income_can_leave_too_much_assigned() {
    let h = household("0").await;
    let salary = h.app.category("income", "Salary").await;
    let income = h
        .app
        .simple("income", h.bank, "2026-12-01", "3000", salary)
        .await;
    assign(&h.app, h.food, "EUR", "2026-12", "3000").await;
    assert_eq!(ready(&h.app, "EUR").await, "0.00");

    let path = format!("/transactions/{}?version=1", id(&income));
    let corrected = simple("income", h.bank, "2026-12-01", "2900", salary);
    h.app.ok("PUT", &path, corrected).await;
    assert_eq!(ready(&h.app, "EUR").await, "-100.00");
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.food).await,
        "0.00 3000.00 0.00 3000.00"
    );
}

#[tokio::test]
async fn overspending_stays_in_the_category_and_currency() {
    let h = household("1000").await;
    let rubles = h.app.account("Rubles", "RUB", "onBudget", "9000").await;
    assign(&h.app, h.food, "EUR", "2026-12", "100").await;
    assign(&h.app, h.home, "EUR", "2026-12", "30").await;
    h.app
        .simple("expense", h.bank, "2026-12-20", "50", h.home)
        .await;
    h.app
        .simple("expense", rubles, "2026-12-20", "2000", h.food)
        .await;

    let before = ready(&h.app, "EUR").await;
    for month in ["2026-12", "2027-01"] {
        let euros = view(&h.app, month, "EUR").await;
        assert_eq!(euros["overspent"], "20.00");
        assert_eq!(euros["readyToAssign"], before);
        assert_eq!(view(&h.app, month, "RUB").await["overspent"], "2000.00");
    }
    assert_eq!(
        amounts(&h.app, "2027-01", "EUR", h.home).await,
        "-20.00 0.00 0.00 -20.00"
    );
}

#[tokio::test]
async fn moving_money_covers_an_overspent_category() {
    let h = household("1000").await;
    let fun = h.app.category("expense", "Going out").await;
    assign(&h.app, h.home, "EUR", "2026-12", "187.60").await;
    h.app
        .simple("expense", h.bank, "2026-12-20", "20", fun)
        .await;
    let before = ready(&h.app, "EUR").await;
    let mut body = json!({
        "month": "2027-01", "currentMonth": "2026-12", "currency": "EUR", "from": h.home, "to": fun, "amount": "20",
    });
    // In January, from money that was assigned in December.
    h.app.post("/budget/moves", body.clone()).await;
    assert_eq!(
        amounts(&h.app, "2027-01", "EUR", fun).await,
        "-20.00 20.00 0.00 0.00"
    );
    assert_eq!(
        amounts(&h.app, "2027-01", "EUR", h.home).await,
        "187.60 -20.00 0.00 167.60"
    );
    assert_eq!(ready(&h.app, "EUR").await, before);

    // Back to Ready to Assign, and out of it again.
    body["to"] = Value::Null;
    body["amount"] = json!("50");
    h.app.post("/budget/moves", body.clone()).await;
    assert_eq!(
        amounts(&h.app, "2027-01", "EUR", h.home).await,
        "187.60 -70.00 0.00 117.60"
    );
    assert_eq!(ready(&h.app, "EUR").await, "862.40");
    let out = json!({ "month": "2027-01", "currentMonth": "2026-12", "currency": "EUR", "to": h.home, "amount": "862.40" });
    h.app.post("/budget/moves", out).await;
    assert_eq!(ready(&h.app, "EUR").await, "0.00");
    h.app.check().await;
}

#[tokio::test]
async fn a_refused_move_changes_nothing() {
    let h = household("300").await;
    assign(&h.app, h.home, "EUR", "2026-12", "167.60").await;
    let before = h
        .app
        .get("/budget?month=2026-12&currentMonth=2026-12")
        .await;

    let body = |from: Value, to: Value, amount: &str| {
        json!({
            "month": "2026-12", "currentMonth": "2026-12", "currency": "EUR", "from": from, "to": to, "amount": amount,
        })
    };
    let too_much = body(json!(h.home), json!(h.food), "200");
    let reply = h.app.call("POST", "/budget/moves", too_much).await;
    assert_eq!(reply.status, 422);
    assert_eq!(reply.body["message"], "Household has 167.60 EUR available.");
    for (from, to, amount, field) in [
        (json!(h.home), json!(h.home), "1", "to"),
        (json!(null), json!(null), "1", "to"),
        (json!(h.home), json!(h.food), "0", "amount"),
        (json!(h.home), json!(h.food), "-5", "amount"),
        (json!(null), json!(h.food), "132.41", "amount"),
        (json!(h.food), json!(null), "0.01", "amount"),
        (json!(h.home), json!(99), "1", "to"),
        (json!(99), json!(h.home), "1", "from"),
    ] {
        let refused = h
            .app
            .refused("POST", "/budget/moves", body(from, to, amount))
            .await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    assert_eq!(
        h.app
            .get("/budget?month=2026-12&currentMonth=2026-12")
            .await,
        before
    );
}

/// What copying would add when nothing is planned.
fn copyable(assigned: &str) -> Value {
    json!({ "assigned": assigned, "income": "0.00", "savings": "0.00" })
}

#[tokio::test]
async fn copying_keeps_what_is_there() {
    let h = household("5000").await;
    let old = h.app.category("expense", "Old").await;
    let taken = h.app.category("expense", "Taken back").await;
    assign(&h.app, h.food, "EUR", "2026-12", "400").await;
    assign(&h.app, h.home, "EUR", "2026-12", "200").await;
    assign(&h.app, taken, "EUR", "2026-12", "-30").await;
    assign(&h.app, old, "EUR", "2026-12", "70").await;
    assign(&h.app, old, "EUR", "2027-01", "-70").await;
    assign(&h.app, h.food, "EUR", "2027-01", "450").await;
    let path = format!("/categories/{old}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;

    assert_eq!(
        view(&h.app, "2026-12", "EUR").await["copyable"],
        copyable("0.00")
    );
    assert_eq!(
        view(&h.app, "2027-01", "EUR").await["copyable"],
        copyable("200.00")
    );
    let before = ready(&h.app, "EUR").await;
    let copy = |expected: &str| json!({ "month": "2027-01", "currency": "EUR", "expected": copyable(expected) });
    let refused = h.app.refused("POST", "/budget/copies", copy("600")).await;
    assert_eq!(refused.1, "version_conflict");
    h.app.post("/budget/copies", copy("200")).await;

    for (category, expected) in [
        (h.food, "400.00 450.00 0.00 850.00"),
        (h.home, "200.00 200.00 0.00 400.00"),
        (taken, "-30.00 0.00 0.00 -30.00"),
    ] {
        assert_eq!(amounts(&h.app, "2027-01", "EUR", category).await, expected);
    }
    let (before, after): (f64, f64) = (
        before.parse().unwrap(),
        ready(&h.app, "EUR").await.parse().unwrap(),
    );
    assert_eq!(before - after, 200.0);
    assert_eq!(
        view(&h.app, "2027-01", "EUR").await["copyable"],
        copyable("0.00")
    );
    h.app.check().await;
}

#[tokio::test]
async fn a_newer_assignment_is_not_overwritten() {
    let h = household("1000").await;
    assign(&h.app, h.food, "EUR", "2026-12", "400").await;
    let first = assignment(h.food, "EUR", "2026-12", "450", "400");
    let second = assignment(h.food, "EUR", "2026-12", "380", "400");
    h.app.ok("PUT", "/budget/assignments", first).await;
    let refused = h.app.refused("PUT", "/budget/assignments", second).await;
    assert_eq!(refused.0, 409);
    assert_eq!(refused.1, "version_conflict");
    assert_eq!(
        amounts(&h.app, "2026-12", "EUR", h.food).await,
        "0.00 450.00 0.00 450.00"
    );
}

#[tokio::test]
async fn archived_categories_are_listed_only_where_they_have_amounts() {
    let h = household("1000").await;
    let works = h.app.category("expense", "Renovation").await;
    assign(&h.app, works, "EUR", "2027-01", "80").await;
    h.app
        .simple("expense", h.bank, "2027-01-15", "80", works)
        .await;
    let path = format!("/categories/{works}?version=1");
    h.app.ok("PATCH", &path, json!({ "archived": true })).await;

    let listed = |budget: Value| budget["categories"].as_array().unwrap().len();
    assert_eq!(listed(view(&h.app, "2027-01", "EUR").await), 1);
    assert_eq!(listed(view(&h.app, "2027-04", "EUR").await), 0);
    assert_eq!(listed(view(&h.app, "2026-12", "EUR").await), 0);
}

#[tokio::test]
async fn a_category_with_money_cannot_be_archived() {
    let h = household("1000").await;
    let rubles = h.app.account("Rubles", "RUB", "onBudget", "9000").await;
    // Assigned in a later month than now, which counts too.
    assign(&h.app, h.home, "EUR", "2027-03", "120").await;
    let path = format!("/categories/{}?version=1", h.home);
    let archive = json!({ "archived": true });
    let reply = h.app.call("PATCH", &path, archive.clone()).await;
    assert_eq!(reply.status, 409);
    assert_eq!(reply.body["code"], "has_money");
    let message = reply.body["message"].as_str().unwrap().to_owned();
    assert!(
        message.contains("move the remaining 120.00 EUR"),
        "{message}"
    );

    h.app
        .simple("expense", rubles, "2026-12-01", "2000", h.home)
        .await;
    let reply = h.app.call("PATCH", &path, archive.clone()).await;
    let message = reply.body["message"].as_str().unwrap().to_owned();
    assert!(
        message.contains("move the remaining 120.00 EUR and cover the missing 2000.00 RUB"),
        "{message}"
    );
    // The name can still be changed, and nothing else was.
    let renamed = h.app.ok("PATCH", &path, json!({ "name": "Home" })).await;
    assert_eq!(renamed["archived"], false);

    let back = assignment(h.home, "EUR", "2027-03", "0", "120");
    h.app.ok("PUT", "/budget/assignments", back).await;
    assign(&h.app, h.home, "RUB", "2026-12", "2000").await;
    let path = format!("/categories/{}?version=2", h.home);
    h.app.ok("PATCH", &path, archive).await;
}

#[tokio::test]
async fn a_category_with_assigned_money_cannot_be_deleted() {
    let h = household("1000").await;
    assign(&h.app, h.food, "EUR", "2026-12", "100").await;
    let path = format!("/categories/{}?version=1", h.food);
    let refused = h.app.refused("DELETE", &path, Value::Null).await;
    assert_eq!(refused.1, "in_use");
    assert_eq!(ready(&h.app, "EUR").await, "900.00");

    let back = assignment(h.food, "EUR", "2026-12", "0", "100");
    h.app.ok("PUT", "/budget/assignments", back).await;
    h.app.ok("DELETE", &path, Value::Null).await;
}

#[tokio::test]
async fn groups_have_totals() {
    let h = household("1000").await;
    let group = id(&h
        .app
        .post("/category-groups", json!({ "name": "Daily" }))
        .await);
    for category in [h.food, h.home] {
        let path = format!("/categories/{category}?version=1");
        h.app.ok("PATCH", &path, json!({ "groupId": group })).await;
    }
    let other = h.app.category("expense", "Other").await;
    assign(&h.app, h.food, "EUR", "2026-12", "100").await;
    assign(&h.app, h.home, "EUR", "2026-12", "50").await;
    assign(&h.app, other, "EUR", "2026-12", "7").await;
    h.app
        .simple("expense", h.bank, "2026-12-02", "70", h.home)
        .await;

    let budget = view(&h.app, "2026-12", "EUR").await;
    let groups = budget["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    let total = |id: Value| groups.iter().find(|g| g["groupId"] == id).unwrap();
    assert_eq!(total(json!(group))["assigned"], "150.00");
    assert_eq!(total(json!(group))["activity"], "-70.00");
    assert_eq!(total(json!(group))["available"], "80.00");
    assert_eq!(total(Value::Null)["available"], "7.00");
    // Money in one category does not hide that another is overspent.
    assert_eq!(budget["overspent"], "20.00");
}

#[tokio::test]
async fn entries_behind_an_activity_add_up_to_it() {
    let h = household("5000").await;
    let rubles = h.app.account("Rubles", "RUB", "onBudget", "0").await;
    let loan = h.app.account("Loan", "EUR", "tracking", "-900").await;
    let expense = h
        .app
        .simple("expense", h.bank, "2026-12-31", "50", h.home)
        .await;
    h.app
        .simple("expense", h.bank, "2027-01-01", "9", h.home)
        .await;
    h.app
        .simple("expense", h.bank, "2026-12-15", "8", h.food)
        .await;
    h.app
        .simple("refund", h.bank, "2026-12-01", "5", h.home)
        .await;
    let sides = [(h.bank, "1000"), (rubles, "95000")];
    let exchange = transfer(sides[0], sides[1], "2026-12-10", Some(h.home));
    h.app.post("/transfers", exchange).await;
    let payment = transfer((h.bank, "100"), (loan, "100"), "2026-12-11", Some(h.home));
    h.app.post("/transfers", payment).await;

    let budget = view(&h.app, "2026-12", "EUR").await;
    let all = budget["categories"].as_array().unwrap();
    let home = all.iter().find(|c| c["categoryId"] == h.home).unwrap();
    assert_eq!(home["activity"], "-1145.00");

    let query = format!(
        "?currency=EUR&category={}&from=2026-12-01&to=2026-12-31",
        h.home
    );
    let page = h.app.get(&format!("/transactions{query}")).await;
    let entries = page["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(id(&entries[0]), id(&expense));
    let sum: f64 = entries
        .iter()
        .map(|e| e["amount"].as_str().unwrap().parse::<f64>().unwrap())
        .sum();
    assert_eq!(sum, -1145.0);
    assert_eq!(h.app.totals(&query).await, ["EUR +0.00 -45.00"]);
}

#[tokio::test]
async fn many_years_of_entries_are_fast() {
    let h = household("1000").await;
    let salary = h.app.category("income", "Salary").await;
    let savings = h.app.account("Savings", "EUR", "tracking", "0").await;
    let sql = format!(
        "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 50000)
         INSERT INTO transactions (id, account_id, date, amount, created_by)
         SELECT 1000 + i, {bank}, date('2027-01-01', (i % 3650) || ' days'), -100, 1 FROM n;
         INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id)
         SELECT id, 0, 'expense', -100, iif(id % 2, {food}, {home}) FROM transactions
         WHERE id > 1000;
         WITH RECURSIVE m (i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM m WHERE i < 119)
         INSERT INTO budget_assignments SELECT {food}, 'EUR',
             strftime('%Y-%m', '2027-01-01', i || ' months'), 20000 FROM m;
         WITH RECURSIVE m (i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM m WHERE i < 119)
         INSERT INTO planned_income SELECT {salary}, 'EUR',
             strftime('%Y-%m', '2027-01-01', i || ' months'), 25000 FROM m;
         WITH RECURSIVE m (i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM m WHERE i < 119)
         INSERT INTO planned_savings SELECT {savings}, 'EUR',
             strftime('%Y-%m', '2027-01-01', i || ' months'), 5000 FROM m;",
        salary = salary,
        savings = savings,
        bank = h.bank,
        food = h.food,
        home = h.home,
    );
    let mut tx = h.app.db.write().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // The best of a few runs, because other tests run at the same time.
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let begin = Instant::now();
        let budget = view(&h.app, "2036-12", "EUR").await;
        best = best.min(begin.elapsed());
        // Planned income of 250.00 pays for 200.00 assigned and 50.00 saved in each month.
        // Expenses do not matter.
        assert_eq!(budget["readyToAssign"], "1000.00");
    }
    println!("budget with 50,000 entries: {best:?}");
    assert!(best < Duration::from_millis(200), "{best:?}");
    h.app.check().await;
}
