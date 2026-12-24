//! The wealth on the dashboard with its reasons and accounts, the cash flow of a month, and that
//! value updates stay out of the cash flow.

use serde_json::{Value, json};

use crate::budget::view;
use crate::support::{App, id, simple};

async fn open(app: &App, name: &str, currency: &str, kind: &str, opening: &str, on: &str) -> i64 {
    let body = json!({
        "name": name, "currency": currency, "type": kind,
        "openingBalance": opening, "openingDate": on,
    });
    id(&app.post("/accounts", body).await)
}

/// A transfer with an amount and a date for each side.
async fn exchange(app: &App, from: (i64, &str, &str), to: (i64, &str, &str)) {
    let side = |(account, amount, date): (i64, &str, &str)| json!({ "accountId": account, "amount": amount, "date": date });
    app.post("/transfers", json!({ "from": side(from), "to": side(to) }))
        .await;
}

async fn transfer(app: &App, from: i64, to: i64, amount: &str, date: &str) {
    let body = json!({
        "from": { "accountId": from, "amount": amount, "date": date },
        "to": { "accountId": to, "amount": amount, "date": date },
    });
    app.post("/transfers", body).await;
}

/// Records a change of a tracking account with a reason.
async fn change(app: &App, account: i64, date: &str, amount: &str, reason: &str) {
    let body = json!({ "date": date, "change": amount, "reason": reason });
    app.post(&format!("/accounts/{account}/value-updates"), body)
        .await;
}

async fn board(app: &App, year: i32) -> Value {
    app.get(&format!("/dashboard?year={year}&month=2026-12"))
        .await
}

const COLUMNS: [&str; 8] = [
    "start", "moved", "interest", "dividend", "fees", "market", "opened", "end",
];

fn wealth<'a>(board: &'a Value, code: &str) -> &'a Value {
    let all = board["wealth"].as_array().unwrap();
    all.iter()
        .find(|w| w["currency"] == code)
        .expect("the currency has wealth")
}

/// A month from 1 to 12, or the year for 0.
fn period(of: &Value, month: usize) -> &Value {
    match month {
        0 => &of["total"],
        _ => &of["months"][month - 1],
    }
}

/// `account start moved interest dividend fees market opened end` of each account in use in a
/// month, or in the year for 0. The on-budget accounts together are `funds`.
fn rows(board: &Value, code: &str, month: usize) -> Vec<String> {
    let accounts = wealth(board, code)["accounts"].as_array().unwrap();
    accounts
        .iter()
        .filter(|a| period(a, month)["inUse"] == true)
        .map(|a| {
            let name = a["accountId"]
                .as_i64()
                .map_or("funds".to_owned(), |id| format!("a{id}"));
            let row = period(a, month);
            format!(
                "{name} {}",
                COLUMNS.map(|c| row[c].as_str().unwrap()).join(" ")
            )
        })
        .collect()
}

fn total(board: &Value, code: &str, month: usize) -> String {
    let row = period(wealth(board, code), month);
    COLUMNS.map(|c| row[c].as_str().unwrap()).join(" ")
}

const REASONS: [&str; 8] = [
    "incomeLessCosts",
    "gains",
    "debtInterest",
    "fees",
    "market",
    "exchanged",
    "opened",
    "onItsWay",
];

/// `start change end` and each reason with an amount.
fn why(board: &Value, code: &str, month: usize) -> String {
    let row = period(wealth(board, code), month);
    let get = |c: &str| row[c].as_str().unwrap().to_owned();
    let reasons = REASONS
        .map(|c| (c, get(c)))
        .into_iter()
        .filter(|(_, a)| a != "0.00");
    let reasons: String = reasons.map(|(c, a)| format!(" {c} {a}")).collect();
    format!("{} {} {}{reasons}", get("start"), get("change"), get("end"))
}

fn currencies(board: &Value) -> Vec<&str> {
    let all = board["wealth"].as_array().unwrap();
    all.iter()
        .map(|w| w["currency"].as_str().unwrap())
        .collect()
}

/// `kind account amount` of each move of a month, and the interest within its repayments.
fn moves(board: &Value, code: &str, month: usize) -> Vec<String> {
    let all = board["currencies"].as_array().unwrap();
    let found = all.iter().find(|c| c["currency"] == code).unwrap();
    let row = &found["months"][month - 1];
    let mut list: Vec<String> = row["moves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| format!("{} {} {}", m["kind"], m["accountId"], m["amount"]).replace('"', ""))
        .collect();
    if let Some(interest) = row["repaidInterest"].as_str() {
        list.push(format!(
            "interest {interest} off {}",
            row["repaidOff"].as_str().unwrap()
        ));
    }
    list
}

async fn percent(app: &App, account: i64, percent: &str) {
    let body = json!({
        "repayments": true, "interest": [{ "from": "2026-01-01", "percent": percent }],
    });
    app.ok("PATCH", &format!("/accounts/{account}?version=1"), body)
        .await;
}

#[tokio::test]
async fn savings_in_a_year() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "10000", "2025-01-01").await;
    let savings = open(&app, "Savings", "EUR", "tracking", "5000", "2025-01-01").await;
    transfer(&app, joint, savings, "1000", "2026-03-01").await;
    change(&app, savings, "2026-06-30", "-12", "costs").await;
    change(&app, savings, "2026-12-31", "148.20", "interest").await;

    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "EUR", 0),
        [
            "funds 10000.00 -1000.00 0.00 0.00 0.00 0.00 0.00 9000.00".to_owned(),
            format!("a{savings} 5000.00 1000.00 148.20 0.00 -12.00 0.00 0.00 6136.20"),
        ]
    );
    assert_eq!(
        total(&shown, "EUR", 0),
        "15000.00 0.00 148.20 0.00 -12.00 0.00 0.00 15136.20"
    );
    assert_eq!(
        why(&shown, "EUR", 0),
        "15000.00 136.20 15136.20 gains 148.20 fees -12.00"
    );
    // End is the balance shown under assets now, and the wealth now.
    assert_eq!(app.balance(savings).await, "6136.20");
    assert_eq!(shown["now"][0]["assets"], "6136.20");
    assert_eq!(shown["now"][0]["wealth"], "15136.20");
    // One month has its own amounts, and a quiet one keeps the balances.
    assert_eq!(
        rows(&shown, "EUR", 3)[1],
        format!("a{savings} 5000.00 1000.00 0.00 0.00 0.00 0.00 0.00 6000.00")
    );
    assert_eq!(why(&shown, "EUR", 3), "15000.00 0.00 15000.00");
    assert_eq!(why(&shown, "EUR", 7), "14988.00 0.00 14988.00");

    // Opening balances have a column of their own.
    let opened = board(&app, 2025).await;
    assert_eq!(
        rows(&opened, "EUR", 0)[1],
        format!("a{savings} 0.00 0.00 0.00 0.00 0.00 0.00 5000.00 5000.00")
    );
    assert_eq!(
        why(&opened, "EUR", 1),
        "0.00 15000.00 15000.00 opened 15000.00"
    );
    // The next year starts with the end of this one.
    assert!(why(&board(&app, 2027).await, "EUR", 0).starts_with("15136.20 0.00"));
    app.check().await;
}

#[tokio::test]
async fn why_a_month_changed_wealth() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "20000", "2025-01-01").await;
    let house = open(&app, "House", "EUR", "tracking", "200000", "2025-01-01").await;
    let mortgage = open(&app, "Mortgage", "EUR", "tracking", "-120000", "2025-01-01").await;
    let loan = open(&app, "Loan", "EUR", "tracking", "0", "2025-01-01").await;
    percent(&app, mortgage, "30").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    app.simple("income", joint, "2026-03-01", "3000", salary)
        .await;
    app.simple("expense", joint, "2026-03-02", "1950", food)
        .await;
    app.simple("refund", joint, "2026-03-03", "50", food).await;
    transfer(&app, joint, mortgage, "1000", "2026-03-04").await;
    change(&app, house, "2026-03-31", "200", "market").await;
    // A payment to a loan without interest changes nothing.
    transfer(&app, joint, loan, "500", "2026-03-05").await;

    let shown = board(&app, 2026).await;
    let march = "100000.00 1000.00 101000.00 \
                 incomeLessCosts 1100.00 debtInterest -300.00 market 200.00";
    assert_eq!(why(&shown, "EUR", 3), march);
    assert_eq!(why(&shown, "EUR", 0), march);
    assert_eq!(why(&shown, "EUR", 4), "101000.00 0.00 101000.00");

    // Interest above and below zero in one month.
    let savings = open(&app, "Savings", "EUR", "tracking", "0", "2025-01-01").await;
    change(&app, savings, "2026-04-30", "12.34", "interest").await;
    change(&app, savings, "2026-04-30", "7", "dividend").await;
    change(&app, mortgage, "2026-04-30", "-310.25", "interest").await;
    assert_eq!(
        why(&board(&app, 2026).await, "EUR", 4),
        "101000.00 -290.91 100709.09 gains 19.34 debtInterest -310.25"
    );
    app.check().await;
}

#[tokio::test]
async fn calculated_and_recorded_interest() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "20000", "2025-01-01").await;
    let mortgage = open(&app, "Mortgage", "EUR", "tracking", "-120000", "2025-01-01").await;
    percent(&app, mortgage, "30").await;
    transfer(&app, joint, mortgage, "12000", "2026-06-01").await;
    change(&app, mortgage, "2026-12-31", "-50", "interest").await;
    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "EUR", 0)[1],
        format!("a{mortgage} -120000.00 12000.00 -3650.00 0.00 0.00 0.00 0.00 -111650.00")
    );
    assert_eq!(shown["now"][0]["debts"], "-111650.00");
}

#[tokio::test]
async fn exchanged_and_on_its_way() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "10000", "2025-01-01").await;
    let savings = open(&app, "Savings", "EUR", "tracking", "100", "2025-01-01").await;
    let rubles = open(&app, "Rubles", "RUB", "onBudget", "0", "2025-01-01").await;
    let brokerage = open(&app, "Brokerage USD", "USD", "tracking", "0", "2025-01-01").await;
    exchange(
        &app,
        (joint, "500", "2026-01-31"),
        (savings, "500", "2026-02-02"),
    )
    .await;
    let day = "2026-05-10";
    exchange(&app, (joint, "950", day), (rubles, "90000", day)).await;
    exchange(
        &app,
        (joint, "500", "2026-06-01"),
        (brokerage, "540", "2026-06-02"),
    )
    .await;

    let shown = board(&app, 2026).await;
    assert_eq!(
        why(&shown, "EUR", 1),
        "10100.00 -500.00 9600.00 onItsWay -500.00"
    );
    assert_eq!(
        why(&shown, "EUR", 2),
        "9600.00 500.00 10100.00 onItsWay 500.00"
    );
    assert_eq!(
        why(&shown, "EUR", 5),
        "10100.00 -950.00 9150.00 exchanged -950.00"
    );
    assert_eq!(
        why(&shown, "RUB", 5),
        "0.00 90000.00 90000.00 exchanged 90000.00"
    );
    assert_eq!(
        why(&shown, "EUR", 6),
        "9150.00 -500.00 8650.00 exchanged -500.00"
    );
    assert_eq!(why(&shown, "USD", 6), "0.00 540.00 540.00 exchanged 540.00");
    // Nothing is on its way in the whole year.
    assert_eq!(
        why(&shown, "EUR", 0),
        "10100.00 -1450.00 8650.00 exchanged -1450.00"
    );
    // Dollars are only in the wealth, not in the cash flow.
    assert_eq!(currencies(&shown), ["EUR", "USD", "RUB"]);
    let flow: Vec<&Value> = shown["currencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["currency"])
        .collect();
    assert_eq!(flow, ["EUR", "RUB"]);

    // In the cash flow, an investment in another currency is money to that account.
    assert_eq!(moves(&shown, "EUR", 1), [format!("to {savings} -500.00")]);
    assert_eq!(moves(&shown, "EUR", 2), Vec::<String>::new());
    assert_eq!(moves(&shown, "EUR", 5), ["exchanged null -950.00"]);
    assert_eq!(moves(&shown, "RUB", 5), ["exchanged null 90000.00"]);
    assert_eq!(moves(&shown, "EUR", 6), [format!("to {brokerage} -500.00")]);
}

#[tokio::test]
async fn accounts_and_currencies_that_are_listed() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "1000", "2025-01-01").await;
    let old = open(&app, "Old car", "EUR", "tracking", "3000", "2025-01-01").await;
    let empty = open(&app, "Closed", "EUR", "tracking", "0", "2025-01-01").await;
    let pension = open(&app, "Pension", "EUR", "tracking", "0", "2025-01-01").await;
    let brokerage = open(&app, "Brokerage", "USD", "tracking", "2000", "2026-03-01").await;
    open(&app, "Later", "RUB", "tracking", "500", "2027-02-01").await;
    for account in [old, empty] {
        let path = format!("/accounts/{account}?version=1");
        app.ok("PATCH", &path, json!({ "archived": true })).await;
    }
    transfer(&app, joint, pension, "500", "2026-05-01").await;
    // Money in and out again is an entry, although no amount remains.
    transfer(&app, joint, empty_again(&app).await, "5", "2026-07-01").await;

    let shown = board(&app, 2026).await;
    assert_eq!(currencies(&shown), ["EUR", "USD"]);
    // Sorted by name. The archived account with a balance is listed, the empty one is not.
    let names: Vec<String> = rows(&shown, "EUR", 0)
        .iter()
        .map(|r| r.split(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(names.len(), 4);
    assert_eq!(
        names[..3],
        ["funds".to_owned(), format!("a{old}"), format!("a{pension}")]
    );
    assert_eq!(rows(&shown, "EUR", 1).len(), 2);
    // Opened this year, and no on-budget account in this currency.
    assert_eq!(
        rows(&shown, "USD", 0),
        [format!(
            "a{brokerage} 0.00 0.00 0.00 0.00 0.00 0.00 2000.00 2000.00"
        )]
    );
    assert_eq!(wealth(&shown, "USD")["months"][1]["inUse"], false);
    assert_eq!(wealth(&shown, "USD")["months"][3]["inUse"], true);

    // Only the available money.
    let app = App::new().await;
    open(&app, "Joint EUR", "EUR", "onBudget", "1000", "2025-01-01").await;
    assert_eq!(rows(&board(&app, 2026).await, "EUR", 0).len(), 1);
}

/// An account that got 5.00 and lost it again in July 2026, before a transfer to it.
async fn empty_again(app: &App) -> i64 {
    let account = open(app, "Zero", "EUR", "tracking", "0", "2025-01-01").await;
    change(app, account, "2026-07-02", "-5", "market").await;
    account
}

#[tokio::test]
async fn value_stated_ahead() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "1000", "2025-12-01").await;
    let house = open(&app, "House", "EUR", "tracking", "200000", "2025-12-01").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", joint, "2026-01-05", "120", food)
        .await;
    let seen = async |year, month: &str| {
        app.get(&format!("/dashboard?year={year}&month={month}"))
            .await
    };
    let before = seen(2026, "2026-08").await;
    assert_eq!(wealth(&before, "EUR")["months"][8]["started"], false);

    // In October, seen in August: the months start, but the averages stay.
    let path = format!("/accounts/{house}/value-updates");
    app.post(&path, json!({ "date": "2026-10-01", "value": "201000" }))
        .await;
    let shown = seen(2026, "2026-08").await;
    assert_eq!(wealth(&shown, "EUR")["months"][9]["started"], true);
    assert_eq!(wealth(&shown, "EUR")["months"][10]["started"], false);
    assert_eq!(shown["currencies"][0]["months"][9]["started"], true);
    assert_eq!(
        shown["currencies"][0]["costs"],
        before["currencies"][0]["costs"]
    );
    assert_eq!(shown["currencies"][0]["costs"][0]["average"], "15.00");

    // In January, seen in December.
    app.post(&path, json!({ "date": "2027-01-31", "value": "205000" }))
        .await;
    let shown = seen(2026, "2026-12").await;
    assert_eq!(why(&shown, "EUR", 12), "201880.00 0.00 201880.00");
    assert_eq!(shown["lastYear"], 2027);
    let next = seen(2027, "2026-12").await;
    assert_eq!(
        why(&next, "EUR", 1),
        "201880.00 4000.00 205880.00 market 4000.00"
    );
}

#[tokio::test]
async fn wealth_now_whatever_year_is_viewed() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "12000", "2025-01-01").await;
    open(&app, "Mortgage", "EUR", "tracking", "-120000", "2025-01-01").await;
    let house = open(&app, "House", "EUR", "tracking", "215000", "2025-01-01").await;
    let now = async |year| {
        let shown = board(&app, year).await;
        let of = |c: &Value| {
            ["currency", "wealth", "monthChange", "yearChange"]
                .map(|p| c[p].as_str().unwrap())
                .join(" ")
        };
        shown["now"]
            .as_array()
            .unwrap()
            .iter()
            .map(of)
            .collect::<Vec<_>>()
    };
    assert_eq!(now(2026).await, ["EUR 107000.00 0.00 0.00"]);

    change(&app, house, "2026-06-30", "1000", "market").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", joint, "2026-12-03", "80", food).await;
    // Borrowed money makes nobody richer.
    let rubles = open(&app, "Rubles", "RUB", "onBudget", "500", "2025-01-01").await;
    let loan = open(&app, "Family loan", "RUB", "tracking", "0", "2025-01-01").await;
    transfer(&app, loan, rubles, "100000", "2026-12-04").await;
    let expected = ["EUR 107920.00 -80.00 920.00", "RUB 500.00 0.00 0.00"];
    assert_eq!(now(2026).await, expected);
    assert_eq!(now(2025).await, expected);
}

#[tokio::test]
async fn borrowed_money_in_the_cash_flow() {
    let app = App::new().await;
    let card = open(&app, "Card RUB", "RUB", "onBudget", "0", "2025-01-01").await;
    let loan = open(&app, "Family loan", "RUB", "tracking", "0", "2025-01-01").await;
    let deposit = open(&app, "Deposit", "RUB", "tracking", "1000", "2025-01-01").await;
    let rent = app.category("income", "Rent").await;
    let food = app.category("expense", "Food").await;
    app.simple("income", card, "2026-03-01", "18000", rent)
        .await;
    app.simple("expense", card, "2026-03-02", "6000", food)
        .await;
    transfer(&app, loan, card, "100000", "2026-03-03").await;
    transfer(&app, card, loan, "50000", "2026-04-03").await;
    // The last part: the loan is at zero at the end of the month.
    transfer(&app, card, loan, "50000", "2026-05-03").await;
    transfer(&app, card, deposit, "3000", "2026-05-04").await;
    transfer(&app, deposit, card, "1000", "2026-05-05").await;

    let shown = board(&app, 2026).await;
    assert_eq!(
        moves(&shown, "RUB", 3),
        [format!("borrowed {loan} 100000.00")]
    );
    let march = &shown["currencies"][0]["months"][2];
    assert_eq!(
        (&march["balance"], &march["change"]),
        (&json!("12000.00"), &json!("112000.00"))
    );
    assert_eq!(
        why(&shown, "RUB", 3),
        "1000.00 12000.00 13000.00 incomeLessCosts 12000.00"
    );
    assert_eq!(
        moves(&shown, "RUB", 4),
        [format!("paidBack {loan} -50000.00")]
    );
    assert_eq!(shown["currencies"][0]["months"][3]["balance"], "0.00");
    assert_eq!(
        moves(&shown, "RUB", 5),
        [
            format!("paidBack {loan} -50000.00"),
            format!("from {deposit} 1000.00"),
            format!("to {deposit} -3000.00"),
        ]
    );
}

#[tokio::test]
async fn borrowed_in_another_currency() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "100", "2025-01-01").await;
    let loan = open(&app, "Family loan", "RUB", "tracking", "0", "2025-01-01").await;
    let day = "2026-05-10";
    exchange(&app, (loan, "90000", day), (joint, "950", day)).await;
    let shown = board(&app, 2026).await;
    assert_eq!(moves(&shown, "EUR", 5), [format!("borrowed {loan} 950.00")]);
    assert_eq!(
        why(&shown, "EUR", 5),
        "100.00 950.00 1050.00 exchanged 950.00"
    );
    assert_eq!(
        why(&shown, "RUB", 5),
        "0.00 -90000.00 -90000.00 exchanged -90000.00"
    );
}

#[tokio::test]
async fn interest_within_repayments() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "20000", "2025-01-01").await;
    let rubles = open(&app, "Rubles", "RUB", "onBudget", "90000", "2025-01-01").await;
    let mortgage = open(&app, "Mortgage", "EUR", "tracking", "-120000", "2025-01-01").await;
    let car = open(&app, "Car credit", "EUR", "tracking", "-5000", "2025-01-01").await;
    percent(&app, mortgage, "30").await;
    app.ok(
        "PATCH",
        &format!("/accounts/{car}?version=1"),
        json!({ "repayments": true }),
    )
    .await;
    transfer(&app, joint, mortgage, "1000", "2026-01-05").await;
    // The interest belongs to the month in which the money leaves, and lowers wealth when it
    // arrives.
    exchange(
        &app,
        (joint, "1000", "2026-03-31"),
        (mortgage, "1000", "2026-04-01"),
    )
    .await;
    transfer(&app, joint, mortgage, "1000", "2026-05-05").await;
    transfer(&app, joint, car, "200", "2026-05-05").await;
    transfer(&app, joint, car, "200", "2026-06-05").await;
    // A payment in rubles cannot be split without converting.
    exchange(
        &app,
        (rubles, "9000", "2026-07-01"),
        (mortgage, "100", "2026-07-01"),
    )
    .await;
    // A larger loan.
    transfer(&app, mortgage, joint, "10000", "2026-08-01").await;

    let shown = board(&app, 2026).await;
    let none = Vec::<String>::new();
    assert_eq!(moves(&shown, "EUR", 1), ["interest 300.00 off 700.00"]);
    assert_eq!(moves(&shown, "EUR", 3), ["interest 300.00 off 700.00"]);
    assert_eq!(moves(&shown, "EUR", 4), none);
    assert!(why(&shown, "EUR", 3).ends_with("onItsWay -1000.00"));
    assert!(why(&shown, "EUR", 4).ends_with("debtInterest -300.00 onItsWay 1000.00"));
    assert_eq!(moves(&shown, "EUR", 5), ["interest 300.00 off 900.00"]);
    assert_eq!(moves(&shown, "EUR", 6), none);
    assert_eq!(shown["currencies"][1]["months"][6]["repayments"], "9000.00");
    assert_eq!(moves(&shown, "RUB", 7), none);
    assert_eq!(
        moves(&shown, "EUR", 8),
        [format!("borrowed {mortgage} 10000.00")]
    );
}

/// Everything of the dashboard but the wealth and the balances of tracking accounts,
/// and the budget of every currency.
async fn cash_flow(app: &App) -> Value {
    let mut shown = board(app, 2026).await;
    let shown = shown.as_object_mut().unwrap();
    shown.remove("wealth");
    let funds: Vec<Value> = shown["now"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| json!([n["currency"], n["funds"]]))
        .collect();
    shown.insert("now".to_owned(), json!(funds));
    let mut budgets = vec![];
    for month in ["2026-01", "2026-06", "2026-12"] {
        for code in ["EUR", "USD"] {
            budgets.push(view(app, month, code).await);
        }
    }
    json!({ "board": shown, "budgets": budgets, "summary": app.get("/summary").await })
}

#[tokio::test]
async fn value_updates_stay_outside_the_cash_flow() {
    let app = App::new().await;
    let joint = open(&app, "Joint EUR", "EUR", "onBudget", "3000", "2025-12-01").await;
    let dollars = open(&app, "Joint USD", "USD", "onBudget", "1000", "2025-12-01").await;
    let savings = open(&app, "Savings", "EUR", "tracking", "5000", "2025-12-01").await;
    let brokerage = open(
        &app,
        "Brokerage USD",
        "USD",
        "tracking",
        "2000",
        "2025-12-01",
    )
    .await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    let start = json!({ "month": "2026-01", "expected": null });
    app.ok("PUT", "/budget/first-month", start).await;
    app.post(
        "/transactions",
        simple("income", joint, "2026-01-25", "2500", salary),
    )
    .await;
    app.post(
        "/transactions",
        simple("expense", joint, "2026-02-03", "80", food),
    )
    .await;
    app.post(
        "/transactions",
        simple("expense", dollars, "2026-02-04", "15", food),
    )
    .await;
    let assign = json!({
        "categoryId": food, "currency": "EUR", "month": "2026-02", "amount": "300", "expected": "0",
    });
    app.ok("PUT", "/budget/assignments", assign).await;
    transfer(&app, joint, savings, "500", "2026-03-01").await;
    transfer(&app, brokerage, dollars, "100", "2026-04-01").await;

    let before = cash_flow(&app).await;
    change(&app, savings, "2026-02-28", "12.34", "interest").await;
    change(&app, savings, "2026-02-28", "-1.50", "costs").await;
    change(&app, brokerage, "2026-02-15", "40", "dividend").await;
    change(&app, brokerage, "2026-02-28", "-250", "market").await;
    let path = format!("/accounts/{brokerage}/value-updates");
    app.post(&path, json!({ "date": "2026-12-31", "value": "3000" }))
        .await;
    assert_eq!(cash_flow(&app).await, before);

    let shown = board(&app, 2026).await;
    assert_eq!(
        rows(&shown, "USD", 0)[1],
        format!("a{brokerage} 2000.00 -100.00 0.00 40.00 0.00 1060.00 0.00 3000.00")
    );
    assert_eq!(
        rows(&shown, "EUR", 0)[1],
        format!("a{savings} 5000.00 500.00 12.34 0.00 -1.50 0.00 0.00 5510.84")
    );
    app.check().await;
}
