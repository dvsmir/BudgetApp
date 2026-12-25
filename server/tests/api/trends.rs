//! The scenarios of the trends spec: wealth, growth, pay and totals over all years.

use serde_json::{Value, json};

use crate::pay::pay;
use crate::support::{App, id};

const REASONS: [&str; 7] = [
    "incomeLessCosts",
    "gains",
    "debtInterest",
    "fees",
    "market",
    "exchanged",
    "onItsWay",
];

async fn open(app: &App, name: &str, currency: &str, kind: &str, opening: &str, on: &str) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind,
        "openingBalance": opening, "openingDate": on,
    });
    id(&app.post("/accounts", body).await)
}

/// A transfer with an account, an amount and a date for each side.
async fn transfer(app: &App, from: (i64, &str, &str), to: (i64, &str, &str)) {
    let side = |(account, amount, date): (i64, &str, &str)| json!({ "accountId": account, "amount": amount, "date": date });
    app.post("/transfers", json!({ "from": side(from), "to": side(to) }))
        .await;
}

async fn change(app: &App, account: i64, date: &str, amount: &str, reason: &str) {
    let body = json!({ "date": date, "change": amount, "reason": reason });
    app.post(&format!("/accounts/{account}/value-updates"), body)
        .await;
}

async fn trends(app: &App) -> Value {
    app.get("/trends?month=2026-12").await
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("-")
}

fn of<'a>(list: &'a Value, code: &str) -> &'a Value {
    let mut all = list.as_array().unwrap().iter();
    all.find(|x| x["currency"] == code).unwrap()
}

/// `year start growth opened end` of each year.
fn growth(trends: &Value, code: &str) -> Vec<String> {
    let years = of(&trends["wealth"], code)["years"].as_array().unwrap();
    years
        .iter()
        .map(|y| {
            let columns = ["start", "growth", "opened", "end"].map(|c| text(&y[c]));
            format!("{} {}", y["year"], columns.join(" "))
        })
        .collect()
}

/// The reasons of a year that are not zero.
fn reasons(trends: &Value, code: &str, year: i32) -> Vec<String> {
    let years = of(&trends["wealth"], code)["years"].as_array().unwrap();
    let found = years.iter().find(|y| y["year"] == year).unwrap();
    let all = REASONS.iter().filter(|r| found[**r] != "0.00");
    all.map(|r| format!("{r} {}", text(&found[*r]))).collect()
}

/// `funds assets debts wealth` at the end of a month.
fn month(trends: &Value, code: &str, month: &str) -> String {
    let months = of(&trends["wealth"], code)["months"].as_array().unwrap();
    let found = months.iter().find(|m| m["month"] == month).unwrap();
    let columns = ["funds", "assets", "debts", "wealth"];
    columns.map(|c| text(&found[c])).join(" ")
}

/// `earned taxed other spent left saved`, with `-` for what is not set.
fn totals(trends: &Value, code: &str) -> String {
    let found = of(&trends["totals"], code);
    ["earned", "taxed", "otherDeducted", "spent", "left", "saved"]
        .map(|c| text(&found[c]))
        .join(" ")
}

/// `year gross tax pension net without arrived taxShare deductedShare` of each year.
fn pay_years(source: &Value) -> Vec<String> {
    let columns = [
        "gross",
        "tax",
        "pension",
        "net",
        "withoutDetails",
        "arrived",
        "taxShare",
        "deductedShare",
    ];
    let years = source["years"].as_array().unwrap();
    years
        .iter()
        .map(|y| format!("{} {}", y["year"], columns.map(|c| text(&y[c])).join(" ")))
        .collect()
}

/// A bank account since 2022 and the income category "Salary".
struct Household {
    app: App,
    bank: i64,
    salary: i64,
}

async fn household() -> Household {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "1000", "2022-01-01").await;
    let salary = app.category("income", "Salary").await;
    Household { app, bank, salary }
}

impl Household {
    async fn income(&self, date: &str, amount: &str) -> i64 {
        let added = self
            .app
            .simple("income", self.bank, date, amount, self.salary);
        id(&added.await)
    }

    /// Income with its payslip. The lines are such as `("Wage tax", "tax", "1400")`.
    async fn paid(&self, payer: &str, date: &str, net: &str, lines: &[(&str, &str, &str)]) {
        let transaction = self.income(date, net).await;
        let body = pay(payer, date, lines, &[transaction]);
        let saved = self.app.post("/pay-details", body).await;
        assert_eq!(saved["state"], "matching");
    }

    /// One payslip per month under the ruling, each with a gross pay of 8000.00.
    async fn ruling(&self, payer: &str, year: i32, months: &[u32], exempt: &str, taxes: &[&str]) {
        for (index, month) in months.iter().enumerate() {
            let tax = taxes[index.min(taxes.len() - 1)];
            let (whole, cents) = tax.split_once('.').unwrap();
            let tax_cents: i64 = format!("{whole}{cents}").parse().unwrap();
            let net = 800_000 - tax_cents;
            let net = format!("{}.{:02}", net / 100, net % 100);
            let less = format!("-{exempt}");
            let lines = [
                ("Salary", "pay", "8000"),
                ("Correction 30%", "pay", less.as_str()),
                ("Exempt all.", "pay", exempt),
                ("Wage tax", "tax", tax),
            ];
            let date = format!("{year}-{month:02}-25");
            self.paid(payer, &date, &net, &lines).await;
        }
    }
}

const YEAR: [u32; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

#[tokio::test]
async fn an_empty_household() {
    let app = App::new().await;
    let shown = trends(&app).await;
    assert_eq!(
        shown,
        json!({ "firstYear": 2026, "lastYear": 2026, "totals": [], "wealth": [], "pay": [],
            "income": [], "costs": [], "repayments": [] })
    );
    let wrong = app.refused("GET", "/trends?month=2026", Value::Null).await;
    assert_eq!(wrong.0, 422);
    let missing = app.call("GET", "/trends", Value::Null).await;
    assert!(missing.status.is_client_error());
}

#[tokio::test]
async fn years_without_entries_have_no_gap() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "1000", "2022-03-10").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", bank, "2024-05-01", "100", food).await;
    let shown = trends(&app).await;
    assert_eq!(
        (&shown["firstYear"], &shown["lastYear"]),
        (&json!(2022), &json!(2026))
    );
    assert_eq!(
        growth(&shown, "EUR"),
        [
            "2022 0.00 0.00 1000.00 1000.00",
            "2023 1000.00 0.00 0.00 1000.00",
            "2024 1000.00 -100.00 0.00 900.00",
            "2025 900.00 0.00 0.00 900.00",
            "2026 900.00 0.00 0.00 900.00",
        ]
    );
    // From the first entry to the current month.
    let months = of(&shown["wealth"], "EUR")["months"].as_array().unwrap();
    assert_eq!(months[0]["month"], "2022-03");
    assert_eq!(months.last().unwrap()["month"], "2026-12");
    assert_eq!(months.len(), 10 + 4 * 12);
}

#[tokio::test]
async fn entries_after_the_current_month() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "1000", "2026-01-01").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", bank, "2027-03-01", "100", food).await;
    let shown = app.get("/trends?month=2026-08").await;
    assert_eq!(shown["lastYear"], 2027);
    assert_eq!(growth(&shown, "EUR")[1], "2027 1000.00 -100.00 0.00 900.00");
    let months = of(&shown["wealth"], "EUR")["months"].as_array().unwrap();
    assert_eq!(months.last().unwrap()["month"], "2027-03");
}

#[tokio::test]
async fn currencies_since_different_years() {
    let app = App::new().await;
    open(&app, "Bank", "EUR", "onBudget", "1000", "2022-01-01").await;
    open(&app, "Rubles", "RUB", "onBudget", "50000", "2024-06-01").await;
    let shown = trends(&app).await;
    let codes = |list: &Value| -> Vec<String> {
        let all = list.as_array().unwrap().iter();
        all.map(|x| text(&x["currency"]).to_owned()).collect()
    };
    assert_eq!(codes(&shown["wealth"]), ["EUR", "RUB"]);
    assert_eq!(codes(&shown["totals"]), ["EUR", "RUB"]);
    assert_eq!(growth(&shown, "EUR").len(), 5);
    assert_eq!(growth(&shown, "RUB")[0], "2024 0.00 0.00 50000.00 50000.00");
    assert_eq!(growth(&shown, "RUB").len(), 3);
}

#[tokio::test]
async fn a_house_with_a_mortgage() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "12000", "2024-03-01").await;
    open(&app, "House", "EUR", "tracking", "215000", "2024-03-01").await;
    open(&app, "Mortgage", "EUR", "tracking", "-120000", "2024-03-01").await;
    let shown = trends(&app).await;
    assert_eq!(
        month(&shown, "EUR", "2024-03"),
        "12000.00 215000.00 -120000.00 107000.00"
    );
    // On-budget accounts below zero are not a debt.
    let food = app.category("expense", "Food").await;
    app.simple("expense", bank, "2024-04-01", "12200", food)
        .await;
    let shown = trends(&app).await;
    assert_eq!(
        month(&shown, "EUR", "2024-04"),
        "-200.00 215000.00 -120000.00 94800.00"
    );
    // The last month is what the dashboard shows as now.
    let board = app.get("/dashboard?month=2026-12").await;
    let now = ["funds", "assets", "debts", "wealth"].map(|c| text(&board["now"][0][c]));
    assert_eq!(month(&shown, "EUR", "2026-12"), now.join(" "));
}

#[tokio::test]
async fn a_debt_becomes_an_asset() {
    let app = App::new().await;
    let friend = open(&app, "Friend", "EUR", "tracking", "-50", "2025-05-10").await;
    change(&app, friend, "2025-06-10", "150", "market").await;
    let shown = trends(&app).await;
    assert_eq!(month(&shown, "EUR", "2025-05"), "0.00 0.00 -50.00 -50.00");
    assert_eq!(month(&shown, "EUR", "2025-06"), "0.00 100.00 0.00 100.00");
}

#[tokio::test]
async fn growth_and_its_reasons() {
    let h = household().await;
    let app = &h.app;
    let house = open(app, "House", "EUR", "tracking", "209000", "2024-01-01").await;
    let mortgage = open(app, "Mortgage", "EUR", "tracking", "-120000", "2024-01-01").await;
    h.income("2025-03-01", "9500").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", h.bank, "2025-04-01", "500", food)
        .await;
    let savings = open(app, "Savings", "EUR", "tracking", "0", "2024-01-01").await;
    change(app, savings, "2025-12-31", "300", "interest").await;
    change(app, savings, "2025-12-31", "100", "dividend").await;
    change(app, mortgage, "2025-12-31", "-3600", "interest").await;
    change(app, house, "2025-12-31", "5200", "market").await;
    let shown = trends(app).await;
    assert_eq!(
        growth(&shown, "EUR")[2..4],
        [
            "2024 1000.00 0.00 89000.00 90000.00",
            "2025 90000.00 11000.00 0.00 101000.00",
        ]
    );
    assert_eq!(
        reasons(&shown, "EUR", 2025),
        [
            "incomeLessCosts 9000.00",
            "gains 400.00",
            "debtInterest -3600.00",
            "market 5200.00",
        ]
    );
    assert_eq!(reasons(&shown, "EUR", 2024), [""; 0]);
    // Value updates are neither earned nor spent.
    assert_eq!(totals(&shown, "EUR"), "9500.00 - - 500.00 9000.00 -");

    change(app, savings, "2026-01-31", "-20", "costs").await;
    let shown = trends(app).await;
    assert_eq!(reasons(&shown, "EUR", 2026), ["fees -20.00"]);
    app.check().await;
}

#[tokio::test]
async fn moved_and_exchanged_money() {
    let app = App::new().await;
    let bank = open(&app, "Bank", "EUR", "onBudget", "5000", "2024-01-01").await;
    let savings = open(&app, "Savings", "EUR", "onBudget", "0", "2024-01-01").await;
    let loan = open(&app, "Loan", "EUR", "tracking", "-1000", "2024-01-01").await;
    let rubles = open(&app, "Rubles", "RUB", "onBudget", "0", "2025-01-01").await;
    transfer(
        &app,
        (bank, "500", "2024-12-31"),
        (savings, "500", "2025-01-02"),
    )
    .await;
    transfer(
        &app,
        (bank, "950", "2025-05-05"),
        (rubles, "90000", "2025-05-05"),
    )
    .await;
    transfer(
        &app,
        (bank, "100", "2025-06-05"),
        (loan, "100", "2025-06-05"),
    )
    .await;
    transfer(
        &app,
        (loan, "300", "2025-07-05"),
        (bank, "300", "2025-07-05"),
    )
    .await;
    let shown = trends(&app).await;
    assert_eq!(reasons(&shown, "EUR", 2024), ["onItsWay -500.00"]);
    assert_eq!(
        reasons(&shown, "EUR", 2025),
        ["exchanged -950.00", "onItsWay 500.00"]
    );
    assert_eq!(reasons(&shown, "RUB", 2025), ["exchanged 90000.00"]);
    assert_eq!(growth(&shown, "RUB")[0], "2025 0.00 90000.00 0.00 90000.00");
    assert_eq!(totals(&shown, "EUR"), "0.00 - - 0.00 0.00 -");
    assert_eq!(totals(&shown, "RUB"), "0.00 - - 0.00 0.00 -");
}

#[tokio::test]
async fn an_old_entry_changes_every_later_month() {
    let h = household().await;
    let food = h.app.category("expense", "Food").await;
    let added = h
        .app
        .simple("expense", h.bank, "2023-03-10", "20", food)
        .await;
    let before = trends(&h.app).await;
    let path = format!("/transactions/{}?version=1", id(&added));
    let body = crate::support::simple("expense", h.bank, "2023-03-10", "30", food);
    h.app.ok("PUT", &path, body).await;
    let after = trends(&h.app).await;
    assert_eq!(growth(&before, "EUR")[1], "2023 1000.00 -20.00 0.00 980.00");
    assert_eq!(growth(&after, "EUR")[1], "2023 1000.00 -30.00 0.00 970.00");
    assert_eq!(month(&after, "EUR", "2023-02"), "1000.00 0.00 0.00 1000.00");
    for at in ["2023-03", "2024-01", "2026-12"] {
        assert_eq!(month(&before, "EUR", at), "980.00 0.00 0.00 980.00");
        assert_eq!(month(&after, "EUR", at), "970.00 0.00 0.00 970.00");
    }
}

#[tokio::test]
async fn pay_of_each_year() {
    let h = household().await;
    // Nothing is known about 2023 but the amount. Half of 2025 has payslips.
    h.income("2023-06-25", "38000").await;
    let whole = [
        ("Salary", "pay", "60000"),
        ("Wage tax", "tax", "18000"),
        ("Fund", "pension", "3000"),
    ];
    h.paid("Example Works", "2024-06-25", "39000", &whole).await;
    let half = [
        ("Salary", "pay", "30000"),
        ("Wage tax", "tax", "9000"),
        ("Fund", "pension", "1500"),
    ];
    h.paid("Example Works", "2025-06-25", "19500", &half).await;
    h.income("2025-07-25", "19500").await;
    let shown = trends(&h.app).await;
    let sources = shown["pay"].as_array().unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0]["categoryId"], h.salary);
    assert_eq!(
        pay_years(&sources[0]),
        [
            "2023 0.00 0.00 0.00 0.00 38000.00 38000.00 - -",
            "2024 60000.00 18000.00 3000.00 39000.00 0.00 39000.00 30.0 35.0",
            "2025 30000.00 9000.00 1500.00 19500.00 19500.00 39000.00 30.0 35.0",
            "2026 0.00 0.00 0.00 0.00 0.00 0.00 - -",
        ]
    );
    let details: Vec<_> = { sources[0]["years"].as_array().unwrap().iter() }
        .map(|y| y["hasDetails"].as_bool().unwrap())
        .collect();
    assert_eq!(details, [false, true, true, false]);
    // The same as on the page of each year.
    for year in sources[0]["years"].as_array().unwrap() {
        let path = format!("/deductions?year={}&month=2026-12", year["year"]);
        let page = h.app.get(&path).await;
        let Some(same) = page["sources"].get(0) else {
            assert_eq!(year["arrived"], "0.00");
            continue;
        };
        for (column, amount) in same["total"].as_object().unwrap() {
            assert_eq!(year[column], *amount);
        }
    }
    assert_eq!(of(&shown["totals"], "EUR")["incomplete"], true);
    // No tax-free part, so nothing is said about the ruling.
    assert_eq!(of(&shown["totals"], "EUR")["saved"], Value::Null);
}

#[tokio::test]
async fn largest_source_first() {
    let h = household().await;
    let side = h.app.category("income", "Side project").await;
    for (category, net) in [(side, "900"), (h.salary, "3000")] {
        let added = h
            .app
            .simple("income", h.bank, "2025-06-25", net, category)
            .await;
        let gross = format!("{}", net.parse::<i64>().unwrap() + 100);
        let lines = [("Pay", "pay", gross.as_str()), ("Tax", "tax", "100")];
        let body = pay("Works", "2025-06-25", &lines, &[id(&added)]);
        h.app.post("/pay-details", body).await;
    }
    let shown = trends(&h.app).await;
    let order: Vec<_> = { shown["pay"].as_array().unwrap().iter() }
        .map(|s| s["categoryId"].as_i64().unwrap())
        .collect();
    assert_eq!(order, [h.salary, side]);
}

#[tokio::test]
async fn a_gross_pay_of_zero_has_no_share() {
    let h = household().await;
    let back = [
        ("Correction of pay", "pay", "0.01"),
        ("Less pay", "pay", "-0.01"),
        ("Tax back", "tax", "-300"),
    ];
    h.paid("Example Works", "2025-06-25", "300", &back).await;
    let shown = trends(&h.app).await;
    assert_eq!(
        pay_years(&shown["pay"][0])[0],
        "2025 0.00 -300.00 0.00 300.00 0.00 300.00 - -"
    );
    assert_eq!(totals(&shown, "EUR"), "0.00 -300.00 0.00 0.00 300.00 -");
}

#[tokio::test]
async fn totals_of_the_whole_period() {
    let h = household().await;
    let (app, food) = (&h.app, h.app.category("expense", "Food").await);
    // 411000.00 arrived in all years, with 68000.00 of taxes and 16000.00 of other deductions.
    let old = [
        ("Salary", "pay", "250000"),
        ("Wage tax", "tax", "34000"),
        ("Fund", "pension", "8000"),
    ];
    h.paid("Example Works", "2023-06-25", "208000", &old).await;
    let new = [
        ("Salary", "pay", "242000"),
        ("Wage tax", "tax", "34000"),
        ("Lunch", "other", "8000"),
    ];
    h.paid("Example Works", "2025-06-25", "200000", &new).await;
    let gifts = app.category("income", "Gifts").await;
    app.simple("income", h.bank, "2024-01-10", "3000", gifts)
        .await;
    app.simple("expense", h.bank, "2022-05-01", "331000", food)
        .await;
    app.simple("refund", h.bank, "2024-05-01", "1000", food)
        .await;

    let rubles = open(app, "Rubles", "RUB", "onBudget", "90000", "2023-01-01").await;
    app.simple("income", rubles, "2024-02-01", "420000", gifts)
        .await;
    app.simple("expense", rubles, "2025-02-01", "466000", food)
        .await;

    let shown = trends(app).await;
    assert_eq!(
        totals(&shown, "EUR"),
        "495000.00 68000.00 16000.00 330000.00 81000.00 -"
    );
    assert_eq!(totals(&shown, "RUB"), "420000.00 - - 466000.00 -46000.00 -");
    assert_eq!(of(&shown["totals"], "EUR")["incomplete"], false);
    let years = of(&shown["wealth"], "EUR")["years"].as_array().unwrap();
    let left: f64 = years
        .iter()
        .map(|y| text(&y["incomeLessCosts"]).parse::<f64>().unwrap())
        .sum();
    assert_eq!(left, 81000.0);

    // A payslip that is added later changes only what was earned and deducted.
    let late = h.income("2026-06-25", "3900").await;
    let before = trends(app).await;
    assert_eq!(
        totals(&before, "EUR"),
        "498900.00 68000.00 16000.00 330000.00 84900.00 -"
    );
    assert_eq!(of(&before["totals"], "EUR")["incomplete"], true);
    let lines = [
        ("Salary", "pay", "5500"),
        ("Wage tax", "tax", "1400"),
        ("Fund", "pension", "200"),
    ];
    let body = pay("Example Works", "2026-06-25", &lines, &[late]);
    app.post("/pay-details", body).await;
    let after = trends(app).await;
    assert_eq!(
        totals(&after, "EUR"),
        "500500.00 69400.00 16200.00 330000.00 84900.00 -"
    );
    assert_eq!(of(&after["totals"], "EUR")["incomplete"], false);
    assert_eq!(after["wealth"], before["wealth"]);
}

#[tokio::test]
async fn the_ruling_of_one_year() {
    let h = household().await;
    // 28800.00 tax-free and 18609.46 of taxes.
    let mut taxes = ["1550.75"; 12];
    taxes[10] = "1550.96";
    taxes[11] = "1551.00";
    h.ruling("Example Works", 2024, &YEAR, "2400", &taxes).await;
    let shown = trends(&h.app).await;
    assert_eq!(
        totals(&shown, "EUR"),
        "96000.00 18609.46 0.00 0.00 77390.54 15400.00"
    );
    let found = of(&shown["totals"], "EUR");
    assert_eq!(found["incomplete"], false);
    assert_eq!(found["withoutRates"], json!([]));
}

#[tokio::test]
async fn the_ruling_with_half_of_the_payslips() {
    let h = household().await;
    // 13650.00 tax-free and 8896.95 of taxes in six months. The other six have no payslip.
    let taxes = [
        "1482.80", "1482.80", "1482.80", "1482.80", "1482.80", "1482.95",
    ];
    h.ruling("Example Works", 2023, &YEAR[..6], "2275", &taxes)
        .await;
    h.income("2023-07-25", "6500").await;
    let shown = trends(&h.app).await;
    let found = of(&shown["totals"], "EUR");
    assert_eq!(found["taxed"], "8896.95");
    assert_eq!(found["saved"], "7200.00");
    assert_eq!(found["incomplete"], true);
}

#[tokio::test]
async fn the_ruling_ends() {
    let h = household().await;
    h.ruling("Example Works", 2026, &YEAR[..5], "2400", &["1550.00"])
        .await;
    let before = trends(&h.app).await;
    let lines = [("Salary", "pay", "8000"), ("Wage tax", "tax", "2900")];
    h.paid("Example Works", "2026-06-25", "5100", &lines).await;
    let after = trends(&h.app).await;
    let saved = |shown: &Value| text(&of(&shown["totals"], "EUR")["saved"]).to_owned();
    assert_ne!(saved(&before), "-");
    assert_eq!(saved(&before), saved(&after));
}

#[tokio::test]
async fn the_ruling_of_two_employers_and_years() {
    let one = household().await;
    one.ruling("Example Works", 2024, &YEAR, "2400", &["1550.75"])
        .await;
    let two = household().await;
    two.ruling("Example Works", 2024, &YEAR, "2400", &["1550.75"])
        .await;
    two.ruling("Example Studio", 2024, &YEAR, "2400", &["1550.75"])
        .await;
    two.ruling("Example Works", 2023, &YEAR[..6], "2275", &["1482.80"])
        .await;
    let saved = async |h: &Household| {
        let shown = trends(&h.app).await;
        text(&of(&shown["totals"], "EUR")["saved"]).to_owned()
    };
    assert_eq!(saved(&one).await, "15400.00");
    // 15413.70 twice and 7225.35. Only their sum is rounded, otherwise it would be 38000.00.
    assert_eq!(saved(&two).await, "38100.00");
}

#[tokio::test]
async fn a_year_without_rates() {
    let h = household().await;
    h.ruling("Example Works", 2024, &YEAR, "2400", &["1550.75"])
        .await;
    h.ruling("Example Works", 2028, &[1], "2400", &["1550.75"])
        .await;
    let shown = h.app.get("/trends?month=2028-02").await;
    let found = of(&shown["totals"], "EUR");
    assert_eq!(found["saved"], "15400.00");
    assert_eq!(found["withoutRates"], json!([2028]));
}

#[tokio::test]
async fn retroactive_amounts_of_the_ruling() {
    let with = household().await;
    // The payslip of December corrects November: 400.00 more was tax-free, and 200.00 less tax was due.
    with.ruling("Example Works", 2024, &YEAR[..11], "2400", &["1550.75"])
        .await;
    let lines = [
        ("Salary", "pay", "8000"),
        ("Correct. 30% spec.", "pay", "-2400"),
        ("Exempt all.", "pay", "2400"),
        ("Correction 30% (retroactive)", "pay", "-400"),
        ("Exempt all. (retroactive)", "pay", "400"),
        ("Wage tax", "tax", "1550.75"),
        ("Wage tax (retroactive)", "tax", "-200"),
    ];
    with.paid("Example Works", "2024-12-25", "6649.25", &lines)
        .await;
    let same = household().await;
    same.ruling("Example Works", 2024, &YEAR[..10], "2400", &["1550.75"])
        .await;
    same.ruling("Example Works", 2024, &[11, 12], "2600", &["1450.75"])
        .await;
    let saved = async |h: &Household| {
        let shown = trends(&h.app).await;
        let found = of(&shown["totals"], "EUR").clone();
        (found["saved"].clone(), found["taxed"].clone())
    };
    assert_eq!(saved(&with).await, saved(&same).await);
    assert_ne!(saved(&with).await.0, Value::Null);
}

#[tokio::test]
async fn what_the_ruling_does_not_count() {
    let h = household().await;
    // Tax-free pay without the ruling, a payslip that does not match, and no withheld tax.
    let only_exempt = [
        ("Salary", "pay", "3000"),
        ("Exempt all.", "pay", "500"),
        ("Wage tax", "tax", "500"),
    ];
    h.paid("Example Works", "2024-01-25", "3000", &only_exempt)
        .await;
    let no_tax = [
        ("Salary", "pay", "3000"),
        ("Correction 30%", "pay", "-900"),
        ("Exempt all.", "pay", "900"),
    ];
    h.paid("Example Studio", "2024-02-25", "3000", &no_tax)
        .await;
    let mut waiting = pay("Example Works", "2024-03-25", &no_tax, &[]);
    waiting["lines"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "description": "Wage tax", "group": "tax", "amount": "700" }));
    h.app.post("/pay-details", waiting).await;
    let shown = trends(&h.app).await;
    assert_eq!(of(&shown["totals"], "EUR")["saved"], Value::Null);
    assert_eq!(of(&shown["totals"], "EUR")["withoutRates"], json!([]));
    assert_eq!(of(&shown["totals"], "EUR")["taxed"], "500.00");
}
