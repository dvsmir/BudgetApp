//! Interest percentages of regular repayments, and the interest that is calculated from them.

use budget::date::Day;
use budget::interest::{InterestFrom, Percentages};
use budget::money::Amount;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};

use crate::configuration::saved;
use crate::keywords::account_named;
use crate::mt940::{entry, sepa, statement};
use crate::support::{App, id};

struct Setup {
    app: App,
    bank: i64,
    mortgage: i64,
}

/// A bank account with 20000.00 EUR, and a mortgage of 120000.00 EUR with regular repayments.
async fn setup() -> Setup {
    let app = App::new().await;
    let bank = app.account("Joint EUR", "EUR", "onBudget", "20000").await;
    let mortgage = app.account("Mortgage", "EUR", "tracking", "-120000").await;
    let s = Setup {
        app,
        bank,
        mortgage,
    };
    s.change(json!({ "repayments": true })).await;
    s
}

impl Setup {
    async fn path(&self, account: i64) -> String {
        let version = &self.app.find_account(account).await["version"];
        format!("/accounts/{account}?version={version}")
    }

    async fn change(&self, body: Value) -> Value {
        let path = self.path(self.mortgage).await;
        self.app.ok("PATCH", &path, body).await
    }

    async fn percent(&self, list: &[(&str, &str)]) -> Value {
        self.change(json!({ "interest": percentages(list) })).await
    }

    async fn pay(&self, amount: &str, date: &str) -> Value {
        let body = moved((self.bank, self.mortgage), amount, date);
        self.app.post("/transfers", body).await
    }

    async fn debt(&self) -> String {
        self.app.balance(self.mortgage).await
    }

    async fn repayments(&self) -> Value {
        let path = format!("/accounts/{}/repayments", self.mortgage);
        self.app.get(&path).await
    }

    async fn check_csv(&self, rows: &str, include: &[u64]) -> Value {
        let file = csv(rows, include);
        self.app.post("/imports/check", file).await
    }

    async fn import_csv(&self, rows: &str, include: &[u64]) -> Value {
        let mut file = csv(rows, include);
        let checked = self.app.post("/imports/check", file.clone()).await;
        assert_eq!(checked["errors"], 0, "{checked:#}");
        file["fingerprint"] = checked["fingerprint"].clone();
        self.app.post("/imports", file).await;
        checked
    }
}

fn percentages(list: &[(&str, &str)]) -> Value {
    list.iter()
        .map(|(percent, from)| json!({ "from": from, "percent": percent }))
        .collect()
}

fn moved((from, to): (i64, i64), amount: &str, date: &str) -> Value {
    json!({
        "from": { "accountId": from, "amount": amount, "date": date },
        "to": { "accountId": to, "amount": amount, "date": date },
    })
}

fn csv(rows: &str, include: &[u64]) -> Value {
    let content = format!("Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n{rows}");
    json!({ "fileName": "test.csv", "content": content, "include": include })
}

fn summary<'a>(checked: &'a Value, name: &str) -> &'a Value {
    let mut accounts = checked["accounts"].as_array().unwrap().iter();
    accounts.find(|a| a["name"] == name).unwrap()
}

#[tokio::test]
async fn the_percentages_of_an_account() {
    let s = setup().await;
    s.pay("1000", "2026-01-02").await;
    s.pay("1000", "2026-02-02").await;
    assert_eq!(s.debt().await, "-118000.00");

    let entries = s.app.get("/transactions").await;
    let changed = s
        .percent(&[("29.50", "2027-01-01"), ("30", "2026-01-01")])
        .await;
    assert_eq!(changed["balance"], "-118600.00");
    // By date, and without zeros that do not count.
    let list = percentages(&[("30", "2026-01-01"), ("29.5", "2027-01-01")]);
    assert_eq!(changed["interest"], list);
    assert_eq!(s.app.get("/transactions").await, entries);
    assert_eq!(s.app.balance(s.bank).await, "18000.00");
    // Another change leaves them.
    assert_eq!(
        s.change(json!({ "name": "Home loan" })).await["interest"],
        list
    );

    let expected = (422, "invalid".to_owned(), "interest".to_owned());
    let twice = percentages(&[("30", "2026-01-01"), ("31", "2026-01-01")]);
    let path = s.path(s.mortgage).await;
    let refused = s.app.refused("PATCH", &path, json!({ "interest": twice }));
    assert_eq!(refused.await, expected);
    for wrong in ["100.01", "-1", "33.333", ""] {
        let body = json!({ "interest": percentages(&[(wrong, "2026-01-01")]) });
        s.app.refused("PATCH", &path, body).await;
    }

    // Only with regular repayments, which have to be on after the change.
    let one = percentages(&[("30", "2026-01-01")]);
    let body = json!({ "repayments": false, "interest": one });
    assert_eq!(s.app.refused("PATCH", &path, body).await, expected);
    let bank = s.path(s.bank).await;
    let refused = s.app.refused("PATCH", &bank, json!({ "interest": one }));
    assert_eq!(refused.await, expected);
    for (kind, repayments) in [("tracking", false), ("onBudget", false)] {
        let body = json!({
            "name": "New", "currency": "EUR", "type": kind, "openingBalance": "0",
            "openingDate": "2026-01-01", "repayments": repayments, "interest": one,
        });
        assert_eq!(s.app.refused("POST", "/accounts", body).await, expected);
    }
    assert_eq!(s.app.find_account(s.mortgage).await["interest"], list);
    assert_eq!(s.debt().await, "-118600.00");

    // A new account can have them at once.
    let body = json!({
        "name": "Car", "currency": "EUR", "type": "tracking", "openingBalance": "0",
        "openingDate": "2026-01-01", "repayments": true, "interest": one,
    });
    let car = s.app.post("/accounts", body).await;
    assert_eq!(car["interest"], one);
    // They go with the type, and with the account.
    let path = s.path(id(&car)).await;
    let changed = s
        .app
        .ok("PATCH", &path, json!({ "type": "onBudget" }))
        .await;
    assert_eq!(changed["interest"], json!([]));
    s.app
        .ok("DELETE", &s.path(id(&car)).await, Value::Null)
        .await;
    s.app.check().await;
}

#[tokio::test]
async fn regular_repayments_off_and_on() {
    let s = setup().await;
    s.percent(&[("30", "2026-01-01")]).await;
    s.pay("1000", "2026-01-02").await;
    assert_eq!(s.debt().await, "-119300.00");
    s.change(json!({ "repayments": false })).await;
    assert_eq!(s.debt().await, "-119000.00");
    assert_eq!(s.repayments().await, json!([]));
    s.change(json!({ "repayments": true })).await;
    assert_eq!(s.debt().await, "-119300.00");
    // Removing them all is a change too.
    s.percent(&[]).await;
    assert_eq!(s.debt().await, "-119000.00");
    s.app.check().await;
}

#[tokio::test]
async fn the_interest_of_each_payment() {
    let s = setup().await;
    s.percent(&[("30", "2026-01-01"), ("29.5", "2027-01-01")])
        .await;
    // The day before the first percentage, its first day, and in two years.
    s.pay("1000", "2025-12-31").await;
    s.pay("1000", "2026-01-01").await;
    s.pay("1000", "2026-12-31").await;
    let last = s.pay("1000", "2027-01-01").await;
    assert_eq!(
        s.repayments().await,
        json!([
            {
                "year": 2027, "paid": "1000.00", "interest": "295.00", "repaid": "705.00",
                "repayments": [payment(&s, "2027-01-01", "1000.00 295.00 705.00").await],
            },
            {
                "year": 2026, "paid": "2000.00", "interest": "600.00", "repaid": "1400.00",
                "repayments": [
                    payment(&s, "2026-12-31", "1000.00 300.00 700.00").await,
                    payment(&s, "2026-01-01", "1000.00 300.00 700.00").await,
                ],
            },
            {
                "year": 2025, "paid": "1000.00", "interest": "0.00", "repaid": "1000.00",
                "repayments": [payment(&s, "2025-12-31", "1000.00 0.00 1000.00").await],
            },
        ])
    );
    assert_eq!(s.debt().await, "-116895.00");
    assert_eq!(s.app.balance(s.bank).await, "16000.00");

    // The interest follows a payment that is corrected or deleted.
    let path = |version: i64| format!("/transfers/{}?version={version}", id(&last));
    let body = moved((s.bank, s.mortgage), "900", "2026-06-01");
    s.app.ok("PUT", &path(1), body).await;
    assert_eq!(s.debt().await, "-116970.00");
    s.app.ok("DELETE", &path(2), Value::Null).await;
    assert_eq!(s.debt().await, "-117600.00");

    // A larger loan, and money from another tracking account, have no interest.
    let house = s.app.account("House", "EUR", "tracking", "0").await;
    let larger = moved((s.mortgage, s.bank), "10000", "2026-07-01");
    s.app.post("/transfers", larger).await;
    let inside = moved((house, s.mortgage), "1000", "2026-07-02");
    s.app.post("/transfers", inside).await;
    assert_eq!(s.debt().await, "-126600.00");

    let missing = s.app.refused("GET", "/accounts/99/repayments", Value::Null);
    assert_eq!(missing.await.0, 404);
    s.app.check().await;
}

/// A repayment as listed, with the id of its entry.
async fn payment(s: &Setup, date: &str, amounts: &str) -> Value {
    let query = format!("?account={}&from={date}&to={date}", s.mortgage);
    // The opening balance can be on the same date, and is older.
    let entry = s.app.listed(&query).await.into_iter().max().unwrap();
    let amounts: Vec<&str> = amounts.split(' ').collect();
    json!({
        "id": entry, "date": date,
        "paid": amounts[0], "interest": amounts[1], "repaid": amounts[2],
    })
}

#[tokio::test]
async fn the_date_and_currency_of_the_money_that_arrives() {
    let s = setup().await;
    let rubles = s.app.account("Rubles", "RUB", "onBudget", "90000").await;
    s.percent(&[("50", "2026-06-01")]).await;
    let body = json!({
        "from": { "accountId": rubles, "amount": "9000", "date": "2026-05-31" },
        "to": { "accountId": s.mortgage, "amount": "100", "date": "2026-06-01" },
    });
    s.app.post("/transfers", body).await;
    assert_eq!(s.debt().await, "-119950.00");
}

#[tokio::test]
async fn a_yearly_correction() {
    let s = setup().await;
    s.percent(&[("30", "2026-01-01")]).await;
    s.pay("12000", "2026-06-01").await;
    // Interest after the date of the stated value does not count for it.
    s.pay("1000", "2027-01-02").await;
    let path = format!("/accounts/{}/value-updates", s.mortgage);
    let body = json!({ "date": "2026-12-31", "value": "-111650", "reason": "interest" });
    s.app.post(&path, body).await;
    let updates = s.app.get(&path).await;
    assert_eq!(updates.as_array().unwrap().len(), 1);
    assert_eq!(updates[0]["amount"], "-50.00");
    assert_eq!(s.debt().await, "-110950.00");

    // The dashboard has both in Interest, and ends with the balance of the account.
    let board = s.app.get("/dashboard?year=2026&month=2027-01").await;
    let row = &board["wealth"][0]["accounts"][1]["total"];
    let columns = ["opened", "moved", "interest", "end"];
    assert_eq!(
        columns.map(|c| row[c].as_str().unwrap()),
        ["-120000.00", "12000.00", "-3650.00", "-111650.00"]
    );
    s.app.check().await;
}

#[tokio::test]
async fn interest_stays_outside_the_cash_flow_and_the_budget() {
    let s = setup().await;
    s.pay("1000", "2026-03-10").await;
    let start = json!({ "month": "2026-01", "expected": null });
    s.app.ok("PUT", "/budget/first-month", start).await;
    let budget = "/budget?month=2026-03&currentMonth=2026-12&currency=EUR";
    let board = "/dashboard?year=2026&month=2026-12";
    let before = (s.app.get(budget).await, s.app.get(board).await);
    s.percent(&[("30", "2026-01-01")]).await;
    let after = (s.app.get(budget).await, s.app.get(board).await);
    assert_eq!(before.0, after.0);
    // Only the split of the repayments is new.
    let mut flow = after.1["currencies"].clone();
    for part in ["repaidInterest", "repaidOff"] {
        flow[0]["months"][2][part] = Value::Null;
    }
    assert_eq!(before.1["currencies"], flow);
    let march = &after.1["currencies"][0]["months"][2];
    assert_eq!(
        (&march["repayments"], &march["costs"]),
        (&json!("1000.00"), &json!("0.00"))
    );
    assert_eq!(after.1["now"][0]["debts"], "-119300.00");
}

#[tokio::test]
async fn a_payment_in_a_statement() {
    let s = setup().await;
    s.change(
        json!({ "keywords": ["HYPOTHEEK"], "interest": percentages(&[("30", "2026-01-01")]) }),
    )
    .await;
    let path = s.path(s.bank).await;
    let number = json!({ "bankNumber": "NL91ABNA0417164300" });
    s.app.ok("PATCH", &path, number).await;
    let paid = sepa("BANK", "NL02ABNA0123456789", "Hypotheek maart");
    let content = statement(
        "417164300",
        "EUR",
        ("2026-03-01", "20000.00"),
        &[entry("2026-03-02", "-1000.00", &paid)],
    );
    let mut file = json!({ "fileName": "a.sta", "content": content, "include": [] });
    let checked = s.app.post("/imports/check", file.clone()).await;
    assert_eq!(checked["errors"], 0, "{checked:#}");
    assert_eq!(checked["transactions"], 1);
    let mortgage = summary(&checked, "Mortgage");
    assert_eq!(mortgage["transactions"], 1);
    assert_eq!(mortgage["balanceNow"], "-120000.00");
    // What changes the balance is all in the summary.
    assert_eq!(mortgage["transfers"], "1000.00");
    assert_eq!(mortgage["values"], "-300.00");
    assert_eq!(mortgage["balanceAfter"], "-119300.00");
    assert_eq!(summary(&checked, "Joint EUR")["bank"]["difference"], "0.00");
    file["fingerprint"] = checked["fingerprint"].clone();
    s.app.post("/imports", file).await;
    assert_eq!(s.debt().await, "-119300.00");
    assert_eq!(s.app.balance(s.bank).await, "19000.00");
    s.app.check().await;
}

const PAID: &str = "2026-03-02,Joint EUR,-1000.00,transfer,,,,,T1\n\
                    2026-03-02,Mortgage,1000.00,transfer,,,,,T1\n";

#[tokio::test]
async fn a_value_row_and_a_skipped_duplicate() {
    let s = setup().await;
    s.percent(&[("30", "2026-01-01")]).await;
    let rows = format!("{PAID}2026-03-31,Mortgage,-119310.00,value,,,,,\n");
    let checked = s.import_csv(&rows, &[]).await;
    assert_eq!(checked["rows"][2]["recorded"], "-10.00");
    assert_eq!(summary(&checked, "Mortgage")["balanceAfter"], "-119310.00");
    assert_eq!(s.debt().await, "-119310.00");

    // The payment that the app has is skipped, and its interest with it.
    let checked = s.check_csv(PAID, &[]).await;
    assert_eq!(checked["duplicates"], 1);
    assert_eq!(summary(&checked, "Mortgage")["balanceAfter"], "-119310.00");
    let included = s.import_csv(PAID, &[2]).await;
    assert_eq!(summary(&included, "Mortgage")["balanceAfter"], "-118610.00");
    assert_eq!(s.debt().await, "-118610.00");
    s.app.check().await;
}

#[tokio::test]
async fn the_bank_balance_of_the_loan_itself() {
    let s = setup().await;
    s.change(json!({
        "bankNumber": "123456789", "interest": percentages(&[("30", "2026-01-01")]),
    }))
    .await;
    let path = s.path(s.bank).await;
    let number = json!({ "bankNumber": "NL91ABNA0417164300" });
    s.app.ok("PATCH", &path, number).await;
    let content = statement(
        "123456789",
        "EUR",
        ("2026-03-01", "-120000.00"),
        &[entry(
            "2026-03-02",
            "1000.00",
            &sepa("ME", "NL91ABNA0417164300", "Payment"),
        )],
    );
    let file = json!({ "fileName": "a.sta", "content": content, "include": [] });
    let checked = s.app.post("/imports/check", file).await;
    let bank = &summary(&checked, "Mortgage")["bank"];
    assert_eq!(bank["appBalance"], "-119300.00");
    assert_eq!(bank["difference"], "300.00");
}

#[tokio::test]
async fn the_configuration_file_has_the_percentages() {
    let s = setup().await;
    s.percent(&[("30", "2026-01-01"), ("29.5", "2027-01-01")])
        .await;
    let content = saved(&s.app).await;
    assert!(
        content.contains(",yes,30% 2026-01-01; 29.5% 2027-01-01\n"),
        "{content}"
    );
    let load = async |app: &App, content: &str| {
        let body = json!({ "content": content, "apply": true });
        app.post("/configuration/csv", body).await
    };
    let interest = async |app: &App| account_named(app, "Mortgage").await["interest"].clone();
    let list = percentages(&[("30", "2026-01-01"), ("29.5", "2027-01-01")]);

    let other = App::new().await;
    assert_eq!(load(&other, &content).await["created"]["accounts"], 2);
    assert_eq!(interest(&other).await, list);
    assert_eq!(saved(&other).await, content);
    assert_eq!(load(&other, &content).await["changed"], 0);

    // Without the column they stay, and the column replaces them.
    let without = "Type,Name,Repayments\ntracking,Mortgage,yes\n";
    assert_eq!(load(&other, without).await["changed"], 0);
    assert_eq!(interest(&other).await, list);
    let with = "Type,Name,Interest\ntracking,Mortgage,28 2026-01-01\n";
    assert_eq!(load(&other, with).await["changed"], 1);
    let one = percentages(&[("28", "2026-01-01")]);
    assert_eq!(interest(&other).await, one);

    // An error loads nothing.
    let off = "Type,Name,Repayments,Interest\ntracking,Mortgage,,30% 2026-01-01\n";
    let answer = load(&other, off).await;
    assert_eq!(answer["applied"], false);
    assert_eq!(answer["errors"][0]["column"], "Interest");
    assert_eq!(answer["errors"][0]["line"], 2);
    assert_eq!(interest(&other).await, one);

    // Percentages that wait for regular repayments are not in the file, and loading it again
    // changes nothing.
    s.change(json!({ "repayments": false })).await;
    let content = saved(&s.app).await;
    assert!(!content.contains('%'), "{content}");
    assert_eq!(load(&s.app, &content).await["changed"], 0);
    assert_eq!(interest(&s.app).await, list);
    // An empty cell removes them.
    s.change(json!({ "repayments": true })).await;
    let empty = "Type,Name,Interest\ntracking,Mortgage,\n";
    assert_eq!(load(&s.app, empty).await["changed"], 1);
    assert_eq!(interest(&s.app).await, json!([]));
}

/// The check of a file calculates the interest itself, and the database does with its view.
#[tokio::test]
async fn both_calculations_are_the_same() {
    let s = setup().await;
    let mut random = StdRng::seed_from_u64(1);
    for _ in 0..200 {
        let list: Vec<InterestFrom> = ["2026-01-10", "2026-01-20"]
            .into_iter()
            .map(|from| {
                let h = random.random_range(0..=10_000);
                InterestFrom::parse(&format!("{}.{:02} {from}", h / 100, h % 100)).unwrap()
            })
            .collect();
        s.change(json!({ "interest": list })).await;
        let paid = random.random_range(1..2_000_000);
        let paid = format!("{}.{:02}", paid / 100, paid % 100);
        let date = format!("2026-01-{:02}", random.random_range(1..=28));
        let made = s.pay(&paid, &date).await;
        let shown = s.repayments().await;
        let expected =
            Percentages(list).of(Amount::parse(&paid).unwrap(), &Day::parse(&date).unwrap());
        assert_eq!(shown[0]["interest"], expected.to_string(), "{paid} {date}");
        let path = format!("/transfers/{}?version=1", id(&made));
        s.app.ok("DELETE", &path, Value::Null).await;
    }
}
