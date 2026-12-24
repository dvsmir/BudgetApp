//! The scenarios of the gross pay spec.

use serde_json::{Value, json};

use crate::budget::view;
use crate::support::{App, id};

pub struct Setup {
    pub app: App,
    pub bank: i64,
    pub salary: i64,
}

/// A bank account in euros and the income category "Salary".
pub async fn setup() -> Setup {
    let app = App::new().await;
    let bank = app.account("Bank", "EUR", "onBudget", "1000").await;
    let salary = app.category("income", "Salary").await;
    Setup { app, bank, salary }
}

impl Setup {
    /// Adds income and returns its transaction.
    pub async fn income(&self, date: &str, amount: &str) -> i64 {
        id(&self
            .app
            .simple("income", self.bank, date, amount, self.salary)
            .await)
    }

    pub async fn year(&self, year: i32) -> Value {
        let path = format!("/deductions?year={year}&month=2026-12");
        self.app.get(&path).await
    }

    async fn board(&self) -> Value {
        self.app.get("/dashboard?year=2026&month=2026-12").await
    }

    async fn refuse(&self, pay: Value) -> String {
        let reply = self.app.call("POST", "/pay-details", pay).await;
        assert_eq!(reply.status, 422, "{}", reply.body);
        assert_eq!(self.year(2026).await["open"], json!([]));
        reply.body["message"].as_str().unwrap().to_owned()
    }

    async fn change_income(&self, transaction: i64, date: &str, amount: &str) {
        let version = &self.app.get(&format!("/transactions/{transaction}")).await["version"];
        let path = format!("/transactions/{transaction}?version={version}");
        let body = crate::support::simple("income", self.bank, date, amount, self.salary);
        self.app.ok("PUT", &path, body).await;
    }
}

/// Pay details from lines such as `("Salary", "pay", "5400")`.
pub fn pay(payer: &str, date: &str, lines: &[(&str, &str, &str)], transactions: &[i64]) -> Value {
    let lines: Vec<Value> = lines
        .iter()
        .map(|(text, group, amount)| json!({ "description": text, "group": group, "amount": amount }))
        .collect();
    json!({
        "payer": payer, "period": "March 2026", "date": date, "currency": "EUR",
        "lines": lines, "transactionIds": transactions,
    })
}

/// Gross 5500.00 EUR and net 3880.00 EUR.
const SALARY: [(&str, &str, &str); 5] = [
    ("Salary", "pay", "5400"),
    ("Travel allowance", "allowance", "100"),
    ("Wage tax", "tax", "1400"),
    ("Contribution", "pension", "200"),
    ("Canteen lunch", "other", "20"),
];

fn currency<'a>(year: &'a Value, code: &str) -> &'a Value {
    let all = year["sources"].as_array().unwrap();
    all.iter().find(|c| c["currency"] == code).unwrap()
}

/// `gross tax pension commission other net without income` of a month, or of the year for 0.
fn row(year: &Value, code: &str, month: usize) -> String {
    let found = currency(year, code);
    let row = match month {
        0 => &found["total"],
        _ => &found["months"][month - 1],
    };
    let columns = [
        "gross",
        "tax",
        "pension",
        "commission",
        "other",
        "net",
        "withoutDetails",
        "arrived",
    ];
    columns.map(|c| row[c].as_str().unwrap()).join(" ")
}

#[tokio::test]
async fn gross_and_net() {
    let s = setup().await;
    let transaction = s.income("2026-03-25", "3880").await;
    let body = pay("Example Works", "2026-03-24", &SALARY, &[transaction]);
    let saved = s.app.post("/pay-details", body).await;
    assert_eq!(saved["gross"], "5500.00");
    assert_eq!(saved["deducted"], "1620.00");
    assert_eq!(saved["net"], "3880.00");
    assert_eq!(saved["state"], "matching");
    assert_eq!(saved["difference"], "0.00");
    assert_eq!(saved["period"], "March 2026");
    assert_eq!(saved["fromPayslip"], false);
    assert_eq!(saved["createdBy"], "Anna");
    assert_eq!(saved["lines"].as_array().unwrap().len(), 5);
    let entry = s.app.get(&format!("/transactions/{transaction}")).await;
    assert_eq!(entry["payDetailsId"], saved["id"]);
    s.app.check().await;
}

#[tokio::test]
async fn lines_can_be_below_zero() {
    let s = setup().await;
    let lines = [
        ("Salary", "pay", "5000"),
        ("Correction 30%", "pay", "-1500"),
        ("Exempt", "pay", "1500"),
        ("Wage tax", "tax", "1400"),
        ("Tax given back", "tax", "-50"),
    ];
    let body = pay("Example Works", "2026-03-24", &lines, &[]);
    let saved = s.app.post("/pay-details", body).await;
    assert_eq!(saved["gross"], "5000.00");
    assert_eq!(saved["deducted"], "1350.00");
    assert_eq!(saved["net"], "3650.00");
}

#[tokio::test]
async fn wrong_pay_details_are_refused() {
    let s = setup().await;
    let of = |lines: &[(&str, &str, &str)]| pay("Works", "2026-03-24", lines, &[]);
    for deducted in ["100", "150"] {
        let lines = [("Salary", "pay", "100"), ("Tax", "tax", deducted)];
        assert!(s.refuse(of(&lines)).await.contains("less than the gross"));
    }
    for (body, field) in [
        (of(&[]), "lines"),
        (of(&[("Salary", "pay", "0")]), "lines.0.amount"),
        (of(&[(" ", "pay", "10")]), "lines.0.description"),
        (pay(" ", "2026-03-24", &SALARY, &[]), "payer"),
    ] {
        let refused = s.app.refused("POST", "/pay-details", body).await;
        assert_eq!(refused, (422, "invalid".into(), field.into()));
    }
    let mut body = of(&SALARY);
    body["reference"] = json!("Some text of a payslip");
    s.refuse(body).await;
    assert_eq!(s.year(2026).await["open"], json!([]));
}

#[tokio::test]
async fn one_entry_for_several_payouts() {
    let s = setup().await;
    let payouts = [
        s.income("2026-03-05", "95").await,
        s.income("2026-03-20", "190").await,
    ];
    let lines = [("Pay", "pay", "300"), ("Commission", "commission", "15")];
    let body = pay("Studio", "2026-03-31", &lines, &payouts);
    let saved = s.app.post("/pay-details", body).await;
    assert_eq!(saved["state"], "matching");
    let year = s.year(2026).await;
    assert_eq!(
        row(&year, "EUR", 3),
        "300.00 0.00 0.00 15.00 0.00 285.00 0.00 285.00"
    );
}

#[tokio::test]
async fn income_that_does_not_fit_is_refused() {
    let s = setup().await;
    let lower = s.income("2026-03-25", "3800").await;
    let march = s.income("2026-03-26", "1880").await;
    let april = s.income("2026-04-01", "2000").await;
    let food = s.app.category("expense", "Food").await;
    let shop = s.app.simple("expense", s.bank, "2026-03-25", "5", food);
    let shop = id(&shop.await);
    let dollars = s.app.account("Dollars", "USD", "onBudget", "0").await;
    let usd = s
        .app
        .simple("income", dollars, "2026-03-25", "3880", s.salary);
    let usd = id(&usd.await);
    let of = |ids: &[i64]| pay("Example Works", "2026-03-24", &SALARY, ids);
    for (ids, message) in [
        (vec![lower], "80.00 EUR more"),
        (vec![lower, march], "1800.00 EUR less"),
        (vec![march, april], "one month"),
        (vec![shop], "with income"),
        (vec![usd], "in EUR"),
        (vec![lower, lower], "twice"),
        (vec![9999], "does not exist"),
    ] {
        let refused = s.refuse(of(&ids)).await;
        assert!(refused.contains(message), "{refused}");
    }

    // A transaction belongs to one entry only.
    let exact = s.income("2026-03-27", "3880").await;
    s.app.post("/pay-details", of(&[exact])).await;
    let reply = s.app.call("POST", "/pay-details", of(&[exact])).await;
    assert_eq!(reply.status, 422);
    let message = reply.body["message"].as_str().unwrap();
    assert!(message.contains("already belongs"), "{message}");
}

#[tokio::test]
async fn a_payslip_waits_for_the_salary() {
    let s = setup().await;
    let body = pay("Example Works", "2026-03-24", &SALARY, &[]);
    let saved = s.app.post("/pay-details", body.clone()).await;
    assert_eq!(saved["state"], "waiting");
    assert_eq!(saved["difference"], Value::Null);
    let year = s.year(2026).await;
    assert_eq!(year["open"][0]["id"], saved["id"]);
    assert_eq!(year["sources"], json!([]));

    let transaction = s.income("2026-04-01", "3880").await;
    // Nothing is known about this salary until the payslip is connected.
    assert_eq!(s.year(2026).await["sources"], json!([]));

    // It counts in the month of the salary, not in the month of the payslip.
    let mut body = body;
    body["transactionIds"] = json!([transaction]);
    let path = format!("/pay-details/{}?version=1", saved["id"]);
    s.app.ok("PUT", &path, body).await;
    let year = s.year(2026).await;
    assert_eq!(year["open"], json!([]));
    assert_eq!(
        row(&year, "EUR", 3),
        "0.00 0.00 0.00 0.00 0.00 0.00 0.00 0.00"
    );
    assert_eq!(
        row(&year, "EUR", 4),
        "5500.00 1400.00 200.00 0.00 20.00 3880.00 0.00 3880.00"
    );
}

#[tokio::test]
async fn income_that_fits_is_suggested() {
    let s = setup().await;
    let first = s.income("2026-03-14", "3880").await;
    let last = s.income("2026-04-24", "3880").await;
    s.income("2026-03-13", "3880").await; // In the month, but 11 days before.
    s.income("2026-04-25", "3880").await; // 32 days after.
    s.income("2026-02-28", "3880").await;
    s.income("2026-03-25", "3880.01").await;
    let path = "/pay-details/candidates?currency=EUR&date=2026-03-24&net=3880.00";
    let list = |found: Value| -> Vec<(i64, bool)> {
        let all = found.as_array().unwrap();
        all.iter()
            .map(|c| (id(c), c["fits"] == true))
            .collect::<Vec<_>>()
    };
    let fitting = |found: Value| -> Vec<i64> {
        let all = list(found);
        all.into_iter().filter(|c| c.1).map(|c| c.0).collect()
    };
    let all = list(s.app.get(path).await);
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!(fitting(s.app.get(path).await), [first, last]);

    // Income of other pay details is not offered, and the own one always is.
    let body = pay("Example Works", "2026-03-24", &SALARY, &[first]);
    let saved = s.app.post("/pay-details", body).await;
    assert_eq!(fitting(s.app.get(path).await), [last]);
    let own = format!("{path}&pay={}", saved["id"]);
    assert_eq!(fitting(s.app.get(&own).await), [first, last]);
    let later = own.replace("2026-03-24", "2026-09-24");
    assert_eq!(list(s.app.get(&later).await), [(first, false)]);

    let rubles = path.replace("EUR", "RUB");
    assert_eq!(s.app.get(&rubles).await, json!([]));
    // Without a net amount nothing fits.
    let open = path.replace("&net=3880.00", "");
    assert_eq!(fitting(s.app.get(&open).await), Vec::<i64>::new());
    // The transaction from which the form was opened is listed.
    let far = format!("{}&transaction={last}", path.replace("2026-03", "2026-08"));
    assert_eq!(list(s.app.get(&far).await), [(last, false)]);
}

#[tokio::test]
async fn income_can_change_later() {
    let s = setup().await;
    let transaction = s.income("2026-03-25", "3880").await;
    let body = pay("Example Works", "2026-03-24", &SALARY, &[transaction]);
    let saved = s.app.post("/pay-details", body).await;

    s.change_income(transaction, "2026-03-25", "3900").await;
    let year = s.year(2026).await;
    assert_eq!(year["open"][0]["id"], saved["id"]);
    assert_eq!(year["open"][0]["state"], "notMatching");
    assert_eq!(year["open"][0]["difference"], "20.00");
    assert_eq!(
        row(&year, "EUR", 3),
        "0.00 0.00 0.00 0.00 0.00 0.00 3900.00 3900.00"
    );
    // It counts again when it matches again, also in another month.
    s.change_income(transaction, "2026-05-25", "3880").await;
    let year = s.year(2026).await;
    assert_eq!(year["open"], json!([]));
    assert_eq!(
        row(&year, "EUR", 5),
        "5500.00 1400.00 200.00 0.00 20.00 3880.00 0.00 3880.00"
    );

    // An expense is no income.
    let food = s.app.category("expense", "Food").await;
    let path = format!("/transactions/{transaction}?version=3");
    let body = crate::support::simple("expense", s.bank, "2026-05-25", "10", food);
    s.app.ok("PUT", &path, body).await;
    let year = s.year(2026).await;
    assert_eq!(year["open"][0]["state"], "notMatching");
    assert_eq!(year["open"][0]["difference"], "-3880.00");

    s.app
        .ok("DELETE", &path.replace("=3", "=4"), Value::Null)
        .await;
    assert_eq!(s.year(2026).await["open"][0]["state"], "waiting");
}

#[tokio::test]
async fn payouts_that_move_to_another_month_do_not_match() {
    let s = setup().await;
    let payouts = [
        s.income("2026-03-05", "95").await,
        s.income("2026-03-20", "190").await,
    ];
    let lines = [("Pay", "pay", "300"), ("Commission", "commission", "15")];
    s.app
        .post(
            "/pay-details",
            pay("Studio", "2026-03-31", &lines, &payouts),
        )
        .await;
    s.change_income(payouts[1], "2026-04-02", "190").await;
    let open = &s.year(2026).await["open"][0];
    assert_eq!(open["state"], "notMatching");
    assert_eq!(open["difference"], "0.00");
}

#[tokio::test]
async fn undoing_an_import_keeps_the_pay_details() {
    let s = setup().await;
    let content = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n\
                   2026-03-25,Bank,3880.00,income,Salary,Example Works,,,\n";
    let mut file = json!({ "fileName": "a.csv", "content": content });
    let checked = s.app.post("/imports/check", file.clone()).await;
    file["fingerprint"] = checked["fingerprint"].clone();
    let import = id(&s.app.post("/imports", file).await);
    let path = "/pay-details/candidates?currency=EUR&date=2026-03-24&net=3880";
    let transaction = id(&s.app.get(path).await[0]);
    let body = pay("Example Works", "2026-03-24", &SALARY, &[transaction]);
    s.app.post("/pay-details", body).await;

    let path = format!("/imports/{import}?version=1");
    s.app.ok("DELETE", &path, Value::Null).await;
    let year = s.year(2026).await;
    assert_eq!(year["open"][0]["state"], "waiting");
    assert_eq!(year["sources"], json!([]));
}

#[tokio::test]
async fn a_month_with_and_without_details() {
    let s = setup().await;
    let transaction = s.income("2026-03-25", "3880").await;
    s.income("2026-03-10", "300").await;
    let rubles = s.app.account("Rubles", "RUB", "onBudget", "0").await;
    s.app
        .simple("income", rubles, "2026-07-01", "50000", s.salary)
        .await;

    // Nothing is known to have deductions at first.
    assert_eq!(s.year(2026).await["sources"], json!([]));

    // Pay details change nothing on the dashboard and in the budget.
    let start = json!({ "month": "2026-01", "expected": null });
    s.app.ok("PUT", "/budget/first-month", start).await;
    let before = (
        s.board().await,
        view(&s.app, "2026-03", "EUR").await,
        s.app.get("/accounts").await,
    );
    let body = pay("Example Works", "2026-03-24", &SALARY, &[transaction]);
    s.app.post("/pay-details", body).await;
    let after = (
        s.board().await,
        view(&s.app, "2026-03", "EUR").await,
        s.app.get("/accounts").await,
    );
    assert_eq!(before, after);
    let shown = &after.0["currencies"][0]["total"];
    assert_eq!(
        (&shown["income"], &shown["costs"]),
        (&json!("4180.00"), &json!("0.00"))
    );

    let year = s.year(2026).await;
    let expected = "5500.00 1400.00 200.00 0.00 20.00 3880.00 300.00 4180.00";
    assert_eq!(row(&year, "EUR", 3), expected);
    assert_eq!(row(&year, "EUR", 0), expected);
    let all = year["sources"].as_array().unwrap();
    assert_eq!(all.len(), 1, "no deductions are known in rubles");
    assert_eq!(
        (&year["firstYear"], &year["lastYear"]),
        (&json!(2026), &json!(2026))
    );
    assert_eq!(s.year(2025).await["sources"], json!([]));
    let wrong = s
        .app
        .refused("GET", "/deductions?year=0&month=2026-12", Value::Null);
    assert_eq!(wrong.await.0, 422);
}

#[tokio::test]
async fn a_year_of_two_payers() {
    let s = setup().await;
    for month in 1..=12 {
        let transaction = s.income(&format!("2026-{month:02}-25"), "3880").await;
        let name = if month == 12 {
            "Example Works"
        } else {
            "EXAMPLE  works"
        };
        let date = format!("2026-{month:02}-24");
        s.app
            .post("/pay-details", pay(name, &date, &SALARY, &[transaction]))
            .await;
    }
    let lines = [("Pay", "pay", "300"), ("Commission", "commission", "15")];
    for month in 1..=3 {
        let transaction = s.income(&format!("2026-{month:02}-05"), "285").await;
        let date = format!("2026-{month:02}-28");
        s.app
            .post("/pay-details", pay("Studio", &date, &lines, &[transaction]))
            .await;
    }
    let year = s.year(2026).await;
    let sources = year["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 1);
    let sums = ["gross", "deducted", "net"].map(|c| sources[0]["total"][c].as_str().unwrap());
    assert_eq!(sums, ["66900.00", "19485.00", "47415.00"]);

    // What a new entry starts with.
    let known = s.app.get("/pay-details/payers").await;
    assert_eq!(
        known[1],
        json!({ "payer": "Studio", "currency": "EUR", "lines": [
            { "description": "Pay", "group": "pay" },
            { "description": "Commission", "group": "commission" },
        ] })
    );
    assert_eq!(known.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn change_and_delete() {
    let s = setup().await;
    let transaction = s.income("2026-03-25", "3880").await;
    let body = pay("Example Works", "2026-03-24", &SALARY, &[transaction]);
    let saved = s.app.post("/pay-details", body).await;
    let path = format!("/pay-details/{}", saved["id"]);

    // Every part can change, with the same transaction.
    let lines = [("Fee", "pay", "4000"), ("Kept", "commission", "120")];
    let mut changed = pay("Studio", "2026-03-31", &lines, &[transaction]);
    changed["period"] = Value::Null;
    let first = format!("{path}?version=1");
    let now = s.app.ok("PUT", &first, changed.clone()).await;
    assert_eq!(now["payer"], "Studio");
    assert_eq!(now["period"], Value::Null);
    assert_eq!(now["date"], "2026-03-31");
    assert_eq!(now["lines"].as_array().unwrap().len(), 2);
    assert_eq!(
        (&now["state"], &now["version"]),
        (&json!("matching"), &json!(2))
    );

    // An older copy changes nothing.
    for method in ["PUT", "DELETE"] {
        let refused = s.app.refused(method, &first, changed.clone()).await;
        assert_eq!((refused.0, refused.1.as_str()), (409, "version_conflict"));
    }
    // A refused change leaves the lines and the connection as they were.
    let second = format!("{path}?version=2");
    let mut wrong = changed.clone();
    wrong["lines"][0]["amount"] = json!("5000");
    assert_eq!(s.app.refused("PUT", &second, wrong).await.0, 422);
    assert_eq!(s.app.get(&path).await, now);

    s.app.ok("DELETE", &second, Value::Null).await;
    assert_eq!(s.app.refused("GET", &path, Value::Null).await.0, 404);
    assert_eq!(s.app.refused("PUT", &second, changed).await.0, 404);
    let entry = s.app.get(&format!("/transactions/{transaction}")).await;
    assert_eq!(entry["payDetailsId"], Value::Null);
    // The salary stays, but nothing is known about its deductions any more.
    assert_eq!(s.year(2026).await["sources"], json!([]));
    assert_eq!(
        s.board().await["currencies"][0]["total"]["income"],
        "3880.00"
    );
}

#[tokio::test]
async fn the_breakdown_has_each_kind_of_pay_and_deduction() {
    let s = setup().await;
    let mut ids = vec![];
    for (date, amount) in [
        ("2026-03-10", "95.88"),
        ("2026-03-12", "70"),
        ("2026-04-10", "48"),
        ("2026-04-25", "3000"),
    ] {
        ids.push(s.income(date, amount).await);
    }
    // The client paid 100.00. The service kept 3.00, and converting the money cost 1.12.
    let lines = |lines: &[(&str, &str, &str)]| -> Vec<Value> {
        lines
            .iter()
            .map(|(d, g, a)| json!({ "description": d, "group": g, "amount": a }))
            .collect()
    };
    for (id, date, lines) in [
        (
            ids[0],
            "2026-03-10",
            lines(&[
                ("Client payment", "pay", "100"),
                ("Service commission", "commission", "3"),
                ("Conversion commission", "commission", "1.12"),
            ]),
        ),
        (
            ids[2],
            "2026-04-10",
            lines(&[
                ("client payment", "pay", "50"),
                ("Service commission", "commission", "2"),
            ]),
        ),
        (
            ids[3],
            "2026-04-25",
            lines(&[
                ("Salary", "pay", "4000"),
                ("Tax rate 50,00%", "tax", "700"),
                ("Tax rate 49,50% (retroactive)", "tax", "300"),
            ]),
        ),
    ] {
        let body = json!({ "payer": "Studio", "date": date, "currency": "EUR",
            "lines": lines, "transactionIds": [id] });
        s.app.post("/pay-details", body).await;
    }
    let year = s.app.get("/deductions?year=2026&month=2026-12").await;
    let euros = &year["sources"][0];
    let rows: Vec<String> = euros["breakdown"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
            let months = &r["months"];
            [&r["group"], &r["name"], &months[2], &months[3], &r["total"]]
                .map(text)
                .join(" | ")
        })
        .collect();
    assert_eq!(
        rows,
        [
            "pay | Salary | 0.00 | 4000.00 | 4000.00",
            "pay | Client payment | 100.00 | 50.00 | 150.00",
            "tax | Tax rate | 0.00 | 1000.00 | 1000.00",
            "commission | Service commission | 3.00 | 2.00 | 5.00",
            "commission | Conversion commission | 1.12 | 0.00 | 1.12",
        ]
    );
    let total = &euros["total"];
    assert_eq!(total["gross"], "4150.00");
    assert_eq!(total["deducted"], "1006.12");
    assert_eq!(
        (&total["net"], &total["arrived"]),
        (&json!("3143.88"), &json!("3213.88"))
    );
}

#[tokio::test]
async fn only_payments_with_deductions_are_on_the_page() {
    let s = setup().await;
    let interest = s.app.category("income", "Interest").await;
    let add = async |date: &str, amount: &str, payee: &str, category: i64| {
        let line = json!({ "type": "income", "amount": amount, "categoryId": category });
        let body = json!({ "accountId": s.bank, "date": date, "amount": amount,
            "payee": payee, "lines": [line] });
        id(&s.app.post("/transactions", body).await)
    };
    let december = add("2025-12-24", "3700", "Example Works", s.salary).await;
    let january = add("2026-01-25", "3800", "EXAMPLE  Works", s.salary).await;
    let march = add("2026-03-25", "3880", "Example Works", s.salary).await;
    // The same payer for something else.
    add("2026-03-31", "5", "Example Works", interest).await;

    let body = pay("Example Works", "2026-03-24", &SALARY, &[march]);
    let saved = s.app.post("/pay-details", body).await;
    let year = s.year(2026).await;
    let euros = currency(&year, "EUR");
    let has: Vec<bool> = euros["months"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["hasDetails"].as_bool().unwrap())
        .collect();
    assert_eq!(has.iter().filter(|h| **h).count(), 1);
    assert!(has[2]);
    // Without a payslip, only what arrived is known.
    assert_eq!(
        row(&year, "EUR", 1),
        "0.00 0.00 0.00 0.00 0.00 0.00 3800.00 3800.00"
    );
    assert_eq!(
        row(&year, "EUR", 3),
        "5500.00 1400.00 200.00 0.00 20.00 3880.00 0.00 3880.00"
    );
    assert_eq!(euros["missing"][0]["id"], january);
    assert_eq!(euros["missing"][0]["amount"], "3800.00");
    assert_eq!(euros["missing"].as_array().unwrap().len(), 1);
    // A payslip of one year is enough to know the salary of another one.
    let before = s.year(2025).await;
    assert_eq!(currency(&before, "EUR")["missing"][0]["id"], december);
    assert_eq!(currency(&before, "EUR")["total"]["arrived"], "3700.00");

    // Without any payslip, nothing is known again.
    let path = format!("/pay-details/{}?version=1", saved["id"]);
    s.app.ok("DELETE", &path, Value::Null).await;
    assert_eq!(s.year(2026).await["sources"], json!([]));
}

#[tokio::test]
async fn a_salary_counts_from_every_payer() {
    let s = setup().await;
    let dollars = s.app.account("Dollars", "USD", "onBudget", "0").await;
    let bonus = s.app.category("income", "Bonus").await;
    let add = async |account: i64, date: &str, amount: &str, payee: Value, category: i64| {
        let line = json!({ "type": "income", "amount": amount, "categoryId": category });
        let body = json!({ "accountId": account, "date": date, "amount": amount,
            "payee": payee, "lines": [line] });
        id(&s.app.post("/transactions", body).await)
    };
    let march = add(
        s.bank,
        "2026-03-25",
        "3880",
        json!("Example Works"),
        s.salary,
    )
    .await;
    // History without a payer, and an earlier employer.
    let unnamed = add(s.bank, "2023-05-25", "3000", Value::Null, s.salary).await;
    let earlier = add(s.bank, "2023-06-25", "2500", json!("Old Works"), s.salary).await;
    // Another category without a payer, and the salary in a currency without any payslip.
    add(s.bank, "2023-05-26", "40", Value::Null, bonus).await;
    add(dollars, "2023-05-27", "50", Value::Null, s.salary).await;
    assert_eq!(s.year(2023).await["sources"], json!([]));

    let body = pay("Example Works", "2026-03-24", &SALARY, &[march]);
    s.app.post("/pay-details", body).await;
    let year = s.year(2023).await;
    assert_eq!(year["sources"].as_array().unwrap().len(), 1);
    let salary = currency(&year, "EUR");
    assert_eq!(salary["total"]["arrived"], "5500.00");
    assert_eq!(salary["total"]["withoutDetails"], "5500.00");
    assert_eq!(salary["total"]["gross"], "0.00");
    let missing: Vec<_> = { salary["missing"].as_array().unwrap().iter() }
        .map(|m| m["id"].clone())
        .collect();
    assert_eq!(missing, [json!(unnamed), json!(earlier)]);
}

#[tokio::test]
async fn each_category_is_a_source() {
    let s = setup().await;
    let lessons = s.app.category("income", "Lessons").await;
    let project = s.app.category("income", "Side project").await;
    // One payment service pays for both, and clients also pay for lessons directly.
    let payout = async |date: &str, amount: &str, payee: &str, category: i64| {
        let lines = json!([{ "type": "income", "amount": amount, "categoryId": category }]);
        let body = json!({ "accountId": s.bank, "date": date, "amount": amount,
            "payee": payee, "lines": lines });
        id(&s.app.post("/transactions", body).await)
    };
    let service = "Payment service";
    let first = payout("2026-03-10", "95.88", service, lessons).await;
    let second = payout("2026-03-12", "95.88", service, project).await;
    payout("2026-04-10", "48", service, lessons).await;
    payout("2026-04-12", "20", service, project).await;
    payout("2026-04-14", "70", "A client", lessons).await;
    let lines = [
        ("Client payment", "pay", "100"),
        ("Service", "commission", "4.12"),
    ];
    for (date, transaction) in [("2026-03-10", first), ("2026-03-12", second)] {
        let body = pay(service, date, &lines, &[transaction]);
        s.app.post("/pay-details", body).await;
    }

    let year = s.year(2026).await;
    let shown: Vec<_> = year["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let missing = x["missing"].as_array().unwrap();
            assert_eq!(missing.len(), 1);
            let of = |column: &str| x["total"][column].as_str().unwrap().to_owned();
            let category = x["categoryId"].as_i64().unwrap();
            (
                category,
                of("gross"),
                of("arrived"),
                missing[0]["amount"].clone(),
            )
        })
        .collect();
    let row = |category, arrived: &str, missing: &str| {
        (
            category,
            "100.00".to_owned(),
            arrived.to_owned(),
            json!(missing),
        )
    };
    assert_eq!(
        shown,
        [
            row(lessons, "143.88", "48.00"),
            row(project, "115.88", "20.00")
        ]
    );
}

#[tokio::test]
async fn a_payment_of_two_categories_is_one_source() {
    let s = setup().await;
    let bonus = s.app.category("income", "Bonus").await;
    let lines = json!([
        { "type": "income", "amount": "3000", "categoryId": s.salary },
        { "type": "income", "amount": "880", "categoryId": bonus },
    ]);
    let body = json!({ "accountId": s.bank, "date": "2026-03-25", "amount": "3880",
        "payee": "Example Works", "lines": lines });
    let salary = id(&s.app.post("/transactions", body).await);
    let body = pay("Example Works", "2026-03-24", &SALARY, &[salary]);
    s.app.post("/pay-details", body).await;
    let year = s.year(2026).await;
    assert_eq!(year["sources"].as_array().unwrap().len(), 1);
    assert_eq!(year["sources"][0]["categoryId"], s.salary);
    assert_eq!(
        row(&year, "EUR", 3),
        "5500.00 1400.00 200.00 0.00 20.00 3880.00 0.00 3880.00"
    );
}
