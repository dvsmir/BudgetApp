//! The scenarios of the payslip reading spec. All payslips here are made up.
//!
//! Two of them are also files in `tests/fixtures`, for the browser tests. A test compares them
//! with this code. After a change, write them again with `UPDATE_FIXTURES=1 cargo test payslips`.

use std::io::Write;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};

use crate::pay::setup;
use crate::support::{App, id};

/// The character at which the amounts of each column end.
const ENDS: [usize; 5] = [54, 65, 76, 87, 98];
const ADDRESS: &str = "Sample Lane 12";
const CITIZEN: &str = "900000012";
const BIRTH: &str = "31121999";
const IBAN: &str = "NL00BANK0123456789";
const EMPLOYEE: &str = "0004321";

/// A description and its amounts: this period, taxable by table, taxable at the special rate,
/// year to date, and retroactive.
type Row = (&'static str, [&'static str; 5]);

#[derive(Clone)]
struct Slip {
    /// The headings of 2024 or those of 2026.
    old: bool,
    employer: &'static str,
    period: (&'static str, &'static str),
    run: &'static str,
    /// As printed: day, month and year.
    date: &'static str,
    payments: Vec<Row>,
    deductions: Vec<Row>,
    /// The totals of payments and deductions, for this period and retroactive.
    totals: [[&'static str; 2]; 2],
    paid: &'static str,
}

/// January 2024: gross 5150.00, and 3755.00 paid.
fn january() -> Slip {
    Slip {
        old: true,
        employer: "EXAMPLE WORKS B.V.",
        period: ("01", "January 2024"),
        run: "001",
        date: "24-01-2024",
        payments: vec![
            ("Salary", ["5000,00", "5000,00", "", "5000,00", ""]),
            (
                "Correction 30%",
                ["1500,00-", "1500,00-", "", "1500,00-", ""],
            ),
            ("Lunch allowance", ["", "", "", "35,00", ""]),
            ("Travel allowance", ["150,00", "", "", "150,00", ""]),
            ("Exempt all.", ["1500,00", "", "", "1500,00", ""]),
        ],
        deductions: vec![
            ("Wage tax", ["1370,00", "", "", "1370,00", ""]),
            ("Canteen lunch", ["25,00", "", "", "25,00", ""]),
        ],
        totals: [["5150,00", ""], ["1395,00", ""]],
        paid: "3755,00",
    }
}

/// March 2026: gross 6340.00 with 240.00 for earlier months, and 3880.00 paid.
fn march() -> Slip {
    Slip {
        old: false,
        employer: "EXAMPLE WORKS B.V.",
        period: ("03", "March 2026"),
        run: "005",
        date: "24-03-2026",
        payments: vec![
            ("Salary", ["5000,00", "5000,00", "", "15000,00", ""]),
            ("Holiday allowance", ["400,00", "400,00", "", "1200,00", ""]),
            (
                "Insurance allow.",
                ["700,00", "", "700,00", "2100,00", "240,00"],
            ),
        ],
        deductions: vec![
            ("Wage tax", ["1550,00", "", "", "4650,00", ""]),
            ("Sports club", ["200,00", "", "", "600,00", ""]),
            (
                "Spec tax rate 50,00%",
                ["470,00", "", "", "1400,00", "240,00"],
            ),
        ],
        totals: [["6100,00", "240,00"], ["2220,00", "240,00"]],
        paid: "3880,00",
    }
}

/// Text at a place on the page.
type Text = (f64, f64, String);

impl Slip {
    fn table_row(description: &str, amounts: [&str; 5]) -> String {
        let mut row = format!("{description:<43}");
        for (end, amount) in ENDS.into_iter().zip(amounts) {
            let digits = amount.trim_end_matches('-');
            if !digits.is_empty() {
                let from = end + 1 - digits.len();
                assert!(from >= row.len(), "{amount} does not fit");
                row = format!("{row:<from$}{amount}");
            }
        }
        format!("{row:<100}")
    }

    fn texts(&self) -> Vec<Text> {
        let mut texts: Vec<Text> = vec![];
        let mut heading = |y: f64, parts: &[&str]| {
            for (index, part) in parts.iter().enumerate() {
                texts.push((45.0 + 60.0 * index as f64, y, (*part).to_owned()));
            }
        };
        let employee = if self.old { "empl.no." } else { "employee no." };
        heading(
            814.0,
            &[
                "cust.no.",
                employee,
                "per.",
                "c.",
                "no.",
                "depart.no.",
                "period description",
            ],
        );
        heading(761.0, &["birth date", "contr.date", "function"]);
        heading(
            683.0,
            &["name employer", "processing date", "cust.no.", employee],
        );
        if self.old {
            heading(
                530.0,
                &[
                    "payment/deductions/days/hours/amounts",
                    "taxable for",
                    "retroactive",
                ],
            );
        } else {
            let title = "payments / deductions / additions / days / hours / amounts";
            heading(530.0, &[title, "taxable for", "retroactive"]);
        }
        heading(
            521.0,
            &[
                "description",
                "this period",
                "table",
                "spec.rate",
                "year to date",
                "difference",
            ],
        );

        let mut row = |y: f64, text: String| texts.push((40.0, y, text));
        row(
            816.0,
            "    Parttime %                         100,000".into(),
        );
        let (number, period) = self.period;
        row(
            807.0,
            format!(
                "12345 {EMPLOYEE}   {number}  9 {}   321  {period}   Concerndate 01-03-2019",
                self.run
            ),
        );
        row(
            772.0,
            "  5000,00 month     28,85  14,00 173,33  40,00".into(),
        );
        row(754.0, format!(" {BIRTH} 01032019   Tester  {CITIZEN}"));
        row(
            674.0,
            format!(
                "{}     {}   12345  {EMPLOYEE}  321  {number} {} 9",
                self.employer, self.date, self.run
            ),
        );
        row(665.0, "Industry Road 1".into());
        row(648.0, format!("{:>40}", "A. Example"));
        row(639.0, format!("{ADDRESS:>44}"));

        let mut y = 514.0;
        let mut line = |text: String| {
            row(y, text);
            y -= 8.9;
        };
        for (name, rows, totals) in [
            ("payments", &self.payments, self.totals[0]),
            ("deductions", &self.deductions, self.totals[1]),
        ] {
            for (description, amounts) in rows {
                line(Self::table_row(description, *amounts));
            }
            let total = Self::table_row(&format!("{name:>40}"), [totals[0], "", "", "", totals[1]]);
            line(total);
            line(" ".repeat(100));
        }
        for (description, amounts) in [
            ("Worked days", ["22,00", "", "", "65,00", ""]),
            (
                "                                    days",
                ["22,00", "", "", "", ""],
            ),
            ("amounts:", [""; 5]),
            ("Taxing wages", ["5400,00", "", "", "16200,00", ""]),
            ("Wage tax", ["2260,00", "", "", "6290,00", ""]),
            ("Employment credit", ["250,00", "", "", "750,00", ""]),
        ] {
            line(Self::table_row(description, amounts));
        }
        for (y, name, totals) in [
            (97.0, "payments", self.totals[0]),
            (88.0, "deductions", self.totals[1]),
        ] {
            row(
                y,
                Self::table_row(&format!("{name:>40}"), [totals[0], "", "", "", totals[1]]),
            );
        }
        row(
            79.0,
            Self::table_row(&format!("{:>40}", "net"), [self.paid, "", "", "", ""]),
        );
        row(
            70.0,
            Self::table_row(&format!("{IBAN} A. EXAMPLE"), [self.paid, "", "", "", ""]),
        );
        texts
    }

    fn pdf(&self) -> Vec<u8> {
        pdf(&self.texts())
    }
}

/// A PDF of one page. Text at the left edge is in a font of a fixed width.
fn pdf(texts: &[Text]) -> Vec<u8> {
    let mut content = String::new();
    for (x, y, text) in texts {
        let font = if *x == 40.0 { "/F1 8.5" } else { "/F2 6" };
        let text = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        content.push_str(&format!("BT {font} Tf 1 0 0 1 {x} {y} Tm ({text}) Tj ET\n"));
    }
    let resources = "/Resources << /Font << /F1 5 0 R /F2 6 0 R >> >>";
    pdf_with(&content, resources)
}

fn pdf_with(content: &str, resources: &str) -> Vec<u8> {
    let font = |name: &str| {
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>")
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R {resources} >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ),
        font("Courier"),
        font("Helvetica"),
    ];
    let mut file = "%PDF-1.4\n".to_owned();
    let mut places = vec![];
    for (index, object) in objects.iter().enumerate() {
        places.push(file.len());
        file.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let table = file.len();
    file.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for place in places {
        file.push_str(&format!("{place:010} 00000 n \n"));
    }
    file.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
        objects.len() + 1
    ));
    file.into_bytes()
}

fn body(file: &[u8]) -> Value {
    json!({ "content": BASE64_STANDARD.encode(file) })
}

async fn read(app: &App, slip: &Slip) -> Value {
    app.post("/payslips/read", body(&slip.pdf())).await
}

/// The message for a file that must be refused.
async fn refused(app: &App, file: &[u8]) -> String {
    let reply = app.call("POST", "/payslips/read", body(file)).await;
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(reply.body["field"], "content");
    reply.body["message"].as_str().unwrap().to_owned()
}

/// `description amount side group` of each line.
fn lines(read: &Value) -> Vec<String> {
    let all = read["lines"].as_array().unwrap();
    all.iter()
        .map(|l| {
            let side = if l["deduction"] == true { "-" } else { "+" };
            let group = l["group"].as_str().unwrap_or("?");
            let text = |name: &str| l[name].as_str().unwrap();
            format!("{} {} {side} {group}", text("description"), text("amount"))
        })
        .collect()
}

/// What the web app saves after the user chose the open groups.
fn to_save(read: &Value, open: &str) -> Value {
    let lines: Vec<Value> = read["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let group = l["group"].as_str().unwrap_or(open);
            json!({ "description": l["description"], "amount": l["amount"], "group": group })
        })
        .collect();
    json!({
        "payer": read["payer"], "period": read["period"], "date": read["date"],
        "currency": read["currency"], "reference": read["reference"], "lines": lines,
        "transactionIds": [],
    })
}

#[test]
fn fixtures_are_what_this_code_makes() {
    for (name, slip) in [
        ("payslip-2024.pdf", january()),
        ("payslip-2026.pdf", march()),
    ] {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        if std::env::var("UPDATE_FIXTURES").is_ok() {
            std::fs::write(&path, slip.pdf()).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), slip.pdf(), "{name}");
    }
}

#[test]
fn amounts_end_at_the_characters_of_their_columns() {
    let row = Slip::table_row(
        "Correction 30%",
        ["1,00", "22,00-", "333,00", "4444,00", "5,00-"],
    );
    let ends: Vec<usize> = row.match_indices(",00").map(|(at, _)| at + 2).collect();
    assert_eq!(ends, ENDS);
}

#[tokio::test]
async fn a_payslip_with_the_headings_of_2024() {
    let app = App::new().await;
    let found = read(&app, &january()).await;
    assert_eq!(found["payer"], "EXAMPLE WORKS B.V.");
    assert_eq!(found["period"], "January 2024");
    assert_eq!(found["date"], "2024-01-24");
    assert_eq!(found["currency"], "EUR");
    assert_eq!(found["savedId"], Value::Null);
    // Without the lunch allowance, which has an amount only for the year to date.
    assert_eq!(
        lines(&found),
        [
            "Salary 5000.00 + pay",
            "Correction 30% -1500.00 + pay",
            "Travel allowance 150.00 + allowance",
            "Exempt all. 1500.00 + pay",
            "Wage tax 1370.00 - tax",
            "Canteen lunch 25.00 - other",
        ]
    );
    // Reading saves nothing.
    let year = app.get("/deductions?year=2024&month=2026-12").await;
    assert_eq!(year["open"], json!([]));
    let saved = app.post("/pay-details", to_save(&found, "other")).await;
    assert_eq!(
        (&saved["gross"], &saved["net"]),
        (&json!("5150.00"), &json!("3755.00"))
    );
    assert_eq!(saved["fromPayslip"], true);
}

#[tokio::test]
async fn retroactive_amounts_are_lines_of_their_own() {
    let app = App::new().await;
    let found = read(&app, &march()).await;
    assert_eq!(found["period"], "March 2026");
    assert_eq!(
        lines(&found),
        [
            "Salary 5000.00 + pay",
            "Holiday allowance 400.00 + pay",
            "Insurance allow. 700.00 + allowance",
            "Insurance allow. (retroactive) 240.00 + allowance",
            "Wage tax 1550.00 - tax",
            "Sports club 200.00 - ?",
            "Spec tax rate 50,00% 470.00 - tax",
            "Spec tax rate 50,00% (retroactive) 240.00 - tax",
        ]
    );
    let saved = app.post("/pay-details", to_save(&found, "other")).await;
    assert_eq!(
        (&saved["gross"], &saved["net"]),
        (&json!("6340.00"), &json!("3880.00"))
    );

    // Corrections that change what is paid count too.
    let mut slip = march();
    slip.run = "006";
    slip.deductions[2].1[4] = "140,00";
    slip.totals[1][1] = "140,00";
    slip.paid = "3980,00";
    let found = read(&app, &slip).await;
    assert_eq!(
        lines(&found)[7],
        "Spec tax rate 50,00% (retroactive) 140.00 - tax"
    );
}

#[tokio::test]
async fn the_sum_of_retroactive_amounts_is_not_counted_twice() {
    let app = setup().await.app;
    // January is corrected by 300.00 of salary and 120.00 of tax. Their net is also a payment.
    let mut slip = march();
    slip.payments
        .insert(0, ("Net res retroactive", ["180,00", "", "", "", ""]));
    slip.payments[1].1[4] = "300,00";
    slip.deductions[0].1[4] = "120,00";
    slip.totals = [["6280,00", "540,00"], ["2220,00", "360,00"]];
    slip.paid = "4060,00";
    let shown = lines(&read(&app, &slip).await);
    assert!(shown.contains(&"Salary (retroactive) 300.00 + pay".to_owned()));
    assert!(shown.contains(&"Wage tax (retroactive) 120.00 - tax".to_owned()));
    assert!(!shown.iter().any(|line| line.starts_with("Net res")));

    // The row has another amount than the corrections, so nothing is left out.
    slip.payments[0].1[0] = "170,00";
    slip.totals[0][0] = "6270,00";
    slip.paid = "4050,00";
    let message = refused(&app, &slip.pdf()).await;
    assert!(
        message.contains("4230.00") && message.contains("4050.00"),
        "{message}"
    );
}

#[tokio::test]
async fn a_payslip_must_add_up() {
    let app = App::new().await;
    let change = |change: fn(&mut Slip)| {
        let mut slip = march();
        change(&mut slip);
        slip.pdf()
    };
    for (file, parts) in [
        (
            change(|s| s.totals[1][0] = "2240,00"),
            ["deductions", "2220.00", "2240.00"],
        ),
        (
            change(|s| s.totals[0][0] = "6000,00"),
            ["payments", "6100.00", "6000.00"],
        ),
        (
            change(|s| s.totals[0][1] = ""),
            ["retroactive payments", "240.00", "0.00"],
        ),
        (
            change(|s| s.paid = "3900,00"),
            ["was paid", "3880.00", "3900.00"],
        ),
    ] {
        let message = refused(&app, &file).await;
        assert!(parts.iter().all(|p| message.contains(p)), "{message}");
    }
}

#[tokio::test]
async fn files_that_cannot_be_read() {
    let app = App::new().await;
    let whole = march().pdf();
    let mut large = whole.clone();
    large.resize(2 * 1024 * 1024 + 1, b' ');
    let other: Vec<Text> = vec![(40.0, 700.0, "Payslip of another service".into())];
    // A row in which an amount ends at another character.
    let mut moved = march().texts();
    let row = moved
        .iter_mut()
        .find(|t| t.2.starts_with("Holiday"))
        .unwrap();
    row.2 = row.2.replace("400,00 ", " 400,00");
    let mut thousands = march();
    thousands.payments[0].1[0] = "5.000,00";
    // The library fails on text without a font.
    let no_font = pdf_with("BT 1 0 0 1 40 700 Tm (Salary) Tj ET\n", "/Resources << >>");
    let picture = pdf_with("0 0 100 100 re f\n", "/Resources << >>");
    for (file, message) in [
        (b"Date,Account\n".to_vec(), "not a PDF"),
        (vec![], "not a PDF"),
        (whole[..1500].to_vec(), "damaged"),
        (no_font, "damaged"),
        (large, "larger than 2 MB"),
        (picture, "no text"),
        (pdf(&other), "layout"),
        (pdf(&moved), "layout"),
        (thousands.pdf(), "layout"),
    ] {
        let found = refused(&app, &file).await;
        assert!(found.contains(message), "{message}: {found}");
    }
    // Without its headings, its totals or its net amount it is another layout.
    for missing in [
        "this period",
        "period description",
        "name employer",
        "retroactive",
        "      payments ",
        "    deductions ",
        "           net ",
        IBAN,
    ] {
        let mut texts = march().texts();
        texts.retain(|t| !t.2.contains(missing));
        let found = refused(&app, &pdf(&texts)).await;
        assert!(found.contains("layout"), "{missing}: {found}");
    }
    let cut = json!({ "content": "abc" });
    assert_eq!(app.refused("POST", "/payslips/read", cut).await.0, 422);
    // After all of these, the next payslip is read.
    read(&app, &march()).await;
}

#[tokio::test]
async fn groups_are_learned_from_the_latest_payslip() {
    let app = App::new().await;
    let mut first = march();
    first.deductions[1].0 = "Contribution fund";
    first
        .deductions
        .push(("Canteen lunch", ["30,00", "", "", "30,00", ""]));
    first
        .payments
        .push(("Canteen lunch", ["30,00", "", "", "30,00", ""]));
    first.totals = [["6130,00", "240,00"], ["2250,00", "240,00"]];
    let found = read(&app, &first).await;
    assert_eq!(lines(&found)[4], "Canteen lunch 30.00 + allowance");
    assert_eq!(lines(&found)[6], "Contribution fund 200.00 - ?");
    assert_eq!(lines(&found)[9], "Canteen lunch 30.00 - other");
    let mut saved = to_save(&found, "pension");
    // The user can also choose another group than the usual one.
    saved["lines"][9]["group"] = json!("commission");
    app.post("/pay-details", saved).await;

    let mut next = first.clone();
    next.period = ("04", "April 2026");
    next.date = "24-04-2026";
    next.employer = "Example  Works B.V.";
    next.deductions[2].0 = "Spec tax rate 49,50%";
    let found = read(&app, &next).await;
    let shown = lines(&found);
    assert_eq!(shown[4], "Canteen lunch 30.00 + allowance");
    assert_eq!(shown[6], "Contribution fund 200.00 - pension");
    assert_eq!(shown[7], "Spec tax rate 49,50% 470.00 - tax");
    assert_eq!(shown[9], "Canteen lunch 30.00 - commission");

    // The latest choice counts, and only for the same employer.
    let mut saved = to_save(&found, "pension");
    saved["lines"][6]["group"] = json!("other");
    app.post("/pay-details", saved).await;
    next.period = ("05", "May 2026");
    assert_eq!(
        lines(&read(&app, &next).await)[6],
        "Contribution fund 200.00 - other"
    );
    next.employer = "OTHER EMPLOYER B.V.";
    assert_eq!(
        lines(&read(&app, &next).await)[6],
        "Contribution fund 200.00 - ?"
    );
}

#[tokio::test]
async fn the_same_payslip_is_recognized() {
    let app = App::new().await;
    let found = read(&app, &march()).await;
    let saved = app.post("/pay-details", to_save(&found, "other")).await;
    assert_eq!(read(&app, &march()).await["savedId"], saved["id"]);
    let again = app.refused("POST", "/pay-details", to_save(&found, "other"));
    assert_eq!(again.await.1, "already_saved");

    // A bonus in the same month has another run, and another month another period.
    let mut bonus = march();
    bonus.run = "006";
    let bonus = read(&app, &bonus).await;
    assert_eq!(bonus["savedId"], Value::Null);
    app.post("/pay-details", to_save(&bonus, "other")).await;
    let mut april = march();
    april.period = ("04", "April 2026");
    assert_eq!(read(&app, &april).await["savedId"], Value::Null);

    // Also after it was changed, but not after it was deleted.
    let path = format!("/pay-details/{}?version=1", saved["id"]);
    let mut changed = to_save(&found, "pension");
    changed["payer"] = json!("Works");
    changed["reference"] = Value::Null;
    app.ok("PUT", &path, changed).await;
    assert_eq!(read(&app, &march()).await["savedId"], saved["id"]);
    app.ok("DELETE", &path.replace("=1", "=2"), Value::Null)
        .await;
    assert_eq!(read(&app, &march()).await["savedId"], Value::Null);
}

#[tokio::test]
async fn a_payslip_is_connected_to_its_salary() {
    let s = setup().await;
    let salary = s.income("2026-03-25", "3880").await;
    let found = read(&s.app, &march()).await;
    let path = "/pay-details/candidates?currency=EUR&date=2026-03-24&net=3880.00";
    let fitting = s.app.get(path).await;
    assert_eq!(
        (id(&fitting[0]), &fitting[0]["fits"]),
        (salary, &json!(true))
    );
    let mut body = to_save(&found, "other");
    body["transactionIds"] = json!([salary]);
    let saved = s.app.post("/pay-details", body).await;
    assert_eq!(saved["state"], "matching");
}

/// Keeps everything that is written to the log.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn personal_data_is_not_kept() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::info!("the log is kept");

    let app = App::new().await;
    let found = read(&app, &march()).await;
    app.post("/pay-details", to_save(&found, "other")).await;
    refused(&app, &march().pdf()[..1500]).await;

    let mut stored = vec![];
    for file in std::fs::read_dir(app.dir.path()).unwrap() {
        let path = file.unwrap().path();
        if path.is_file() {
            stored.extend(std::fs::read(path).unwrap());
        }
    }
    let log = log.0.lock().unwrap().clone();
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(has(&stored, "Sports club") && has(&log, "the log is kept"));
    let encoded = BASE64_STANDARD.encode(march().pdf());
    for secret in [
        ADDRESS,
        CITIZEN,
        BIRTH,
        IBAN,
        EMPLOYEE,
        "A. E",
        "%PDF",
        &encoded[..40],
    ] {
        assert!(!has(&stored, secret), "{secret} is in the database");
        assert!(!has(&log, secret), "{secret} is in the log");
    }
    let answer = found.to_string();
    for secret in [ADDRESS, CITIZEN, BIRTH, IBAN, EMPLOYEE] {
        assert!(!answer.contains(secret), "{secret}");
    }
}
