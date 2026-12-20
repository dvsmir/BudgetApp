//! Reading bank statements in MT940 format, as ABN AMRO exports them, without the database.
//! Each entry becomes the text of a date and an amount, which the CSV rules check later, and a
//! payee, a note and the other party's IBAN from its description.

use std::sync::LazyLock;

use regex::Regex;

use super::file::{MAX_BYTES, MAX_ROWS};
use crate::date::Day;
use crate::money::Amount;

/// A balance of a statement: at its start or at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    pub date: Day,
    pub currency: String,
    pub amount: Amount,
}

/// What the description of an entry says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Description {
    pub payee: Option<String>,
    pub note: Option<String>,
    /// The other party's IBAN, in SEPA descriptions.
    pub iban: Option<String>,
}

/// One entry of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The line of its `:61:`, counted from 1.
    pub line: u64,
    /// The value date as `2026-03-02`, also when it is not a real date, so that the CSV rules
    /// report it.
    pub date: String,
    /// The amount with a dot and a sign, such as `-42.10`, as the CSV rules read it.
    pub amount: String,
    pub description: Description,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// The line of its `:20:`.
    pub line: u64,
    /// The account number as written in `:25:`.
    pub number: String,
    pub opening: Balance,
    pub closing: Balance,
    pub entries: Vec<Entry>,
}

impl Statement {
    pub fn currency(&self) -> &str {
        &self.opening.currency
    }
}

/// Whether a text is MT940: one of its first five lines with text starts with `:20:`.
pub fn is_mt940(content: &str) -> bool {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(5)
        .any(|line| line.trim_start().starts_with(":20:"))
}

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^:(\d{2}[A-Z]?):(.*)$").unwrap());
static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{\d:").unwrap());
static BALANCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([CD])(\d{6})([A-Z]{3})(\d+,\d*)$").unwrap());
static ENTRY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{6})(\d{4})?(RC|RD|C|D)([A-Z])?(\d+,\d*)").unwrap());

/// A tag with its lines: the text after the tag, then each line that continues it.
struct Field {
    line: u64,
    tag: String,
    lines: Vec<String>,
}

/// Reads the statements of a file. Fails for problems of the whole file, with their line.
pub fn read(content: &str) -> Result<Vec<Statement>, String> {
    if content.len() > MAX_BYTES {
        return Err("A file can have at most 10 MB.".into());
    }
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let fields = fields(content);

    let mut statements = Vec::new();
    let mut current: Option<Building> = None;
    let mut rows = 0;
    // A description belongs to the entry right before it.
    let mut previous = String::new();
    for field in fields {
        let tag = std::mem::replace(&mut previous, field.tag.clone());
        if field.tag == "20" {
            if let Some(done) = current.take() {
                statements.push(done.finish()?);
            }
            current = Some(Building::new(field.line));
            continue;
        }
        // Lines before the first statement are headers of the file.
        let Some(building) = current.as_mut() else {
            continue;
        };
        let text = field.lines[0].trim();
        match field.tag.as_str() {
            "25" => building.number = Some(text.to_owned()),
            "60F" | "60M" => building.opening = Some(balance(&field)?),
            "62F" | "62M" => building.closing = Some(balance(&field)?),
            "61" => {
                rows += 1;
                if rows > MAX_ROWS {
                    return Err(format!("A file can have at most {MAX_ROWS} rows."));
                }
                building.entries.push(entry(&field)?);
            }
            "86" if tag == "61" => {
                if let Some(entry) = building.entries.last_mut() {
                    entry.description = describe(&field.lines);
                }
            }
            _ => {}
        }
    }
    if let Some(done) = current {
        statements.push(done.finish()?);
    }
    if statements.iter().all(|s| s.entries.is_empty()) {
        return Err("The file has no entries.".into());
    }
    Ok(statements)
}

/// Splits the text into tags with their lines. The line `-` or `-}` ends a statement, and
/// the lines after it up to the next tag are headers, as are the lines before the first tag.
/// SWIFT blocks around the text are left out.
fn fields(content: &str) -> Vec<Field> {
    let mut fields: Vec<Field> = Vec::new();
    // Whether lines without a tag continue the last tag.
    let mut continuing = false;
    for (at, line) in content.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        let number = at as u64 + 1;
        if let Some(found) = TAG.captures(line) {
            fields.push(Field {
                line: number,
                tag: found[1].to_owned(),
                lines: vec![found[2].to_owned()],
            });
            continuing = true;
        } else if matches!(line.trim(), "-" | "-}" | "}") {
            continuing = false;
        } else if BLOCK.is_match(line) || line.trim().is_empty() {
            // The start of a SWIFT block, or nothing.
        } else if continuing && let Some(last) = fields.last_mut() {
            last.lines.push(line.to_owned());
        }
    }
    fields
}

#[derive(Default)]
struct Building {
    line: u64,
    number: Option<String>,
    opening: Option<Balance>,
    closing: Option<Balance>,
    entries: Vec<Entry>,
}

impl Building {
    fn new(line: u64) -> Self {
        Self {
            line,
            ..Default::default()
        }
    }

    fn finish(self) -> Result<Statement, String> {
        let line = self.line;
        let missing =
            |what: &str| format!("The statement that starts on line {line} has no {what}.");
        let number = self
            .number
            .filter(|n| !n.is_empty())
            .ok_or_else(|| missing("account number (:25:)"))?;
        let opening = self
            .opening
            .ok_or_else(|| missing("opening balance (:60F:)"))?;
        let closing = self
            .closing
            .ok_or_else(|| missing("closing balance (:62F:)"))?;
        let statement = Statement {
            line,
            number,
            opening,
            closing,
            entries: self.entries,
        };
        adds_up(&statement)?;
        Ok(statement)
    }
}

/// The opening balance and the entries make the closing balance. An entry whose amount cannot
/// be read gets its own error at the column Amount, so the sum is not checked then.
fn adds_up(statement: &Statement) -> Result<(), String> {
    let mut sum = statement.opening.amount;
    for entry in &statement.entries {
        match Amount::parse(&entry.amount) {
            Ok(amount) => sum = sum.plus(amount),
            Err(_) => return Ok(()),
        }
    }
    if sum != statement.closing.amount {
        return Err(format!(
            "The statement that starts on line {} does not add up: it opens with {} and its entries make {}, but it closes with {}. The file may be cut off.",
            statement.line, statement.opening.amount, sum, statement.closing.amount
        ));
    }
    Ok(())
}

/// `YYMMDD` as a date text. Years 00 to 79 are 2000 to 2079.
fn date(text: &str) -> String {
    let year: u32 = text[0..2].parse().unwrap_or(0);
    let century = if year < 80 { 2000 } else { 1900 };
    format!("{}-{}-{}", century + year, &text[2..4], &text[4..6])
}

/// `1000,` is `1000`, `335,5` is `335.5`, `6,69` is `6.69`.
fn amount(text: &str, negative: bool) -> String {
    let (whole, decimals) = text.split_once(',').unwrap_or((text, ""));
    let sign = if negative { "-" } else { "" };
    if decimals.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{decimals}")
    }
}

fn balance(field: &Field) -> Result<Balance, String> {
    let text = field.lines[0].trim();
    let unreadable = || {
        format!(
            "Line {}: the balance \"{text}\" cannot be read.",
            field.line
        )
    };
    let found = BALANCE.captures(text).ok_or_else(unreadable)?;
    let date = Day::parse(&date(&found[2])).ok_or_else(unreadable)?;
    let amount = Amount::parse(&amount(&found[4], &found[1] == "D")).map_err(|_| unreadable())?;
    Ok(Balance {
        date,
        currency: found[3].to_owned(),
        amount,
    })
}

fn entry(field: &Field) -> Result<Entry, String> {
    let text = field.lines[0].trim();
    let found = ENTRY
        .captures(text)
        .ok_or_else(|| format!("Line {}: the entry \"{text}\" cannot be read.", field.line))?;
    // A debit and the reversal of a credit take money out.
    let negative = matches!(&found[3], "D" | "RC");
    Ok(Entry {
        line: field.line,
        date: date(&found[1]),
        amount: amount(&found[5], negative),
        description: Description::default(),
    })
}

/// Keys of ABN AMRO's SEPA descriptions.
const KEYS: [&str; 16] = [
    "TRTP", "IBAN", "BIC", "NAME", "REMI", "EREF", "MARF", "CSID", "ORDP", "BENM", "ID", "ADDR",
    "ISDT", "RTRN", "SVCL", "CNTP",
];

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").unwrap());
static WHEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{2}\.\d{2}\.\d{2}/\d{2}[.:]\d{2}").unwrap());
/// Labels of ABN AMRO's older SEPA layout, such as `NAAM: J DE VRIES`.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(IBAN|BIC|NAAM|OMSCHRIJVING|KENMERK|MACHTIGING|INCASSANT|BETALINGSKENM\.):")
        .unwrap()
});
/// The widest line of a field: 65 characters, of which the first line gives 4 to its tag.
const FULL_LINE: usize = 65;
static REMI_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(USTD//|STRD/(ISSR/[^/]*/)?CUR/)").unwrap());

/// Reads payee, note and IBAN from the lines of `:86:`.
pub fn describe(lines: &[String]) -> Description {
    let first = lines.first().map(|l| l.trim_start()).unwrap_or("");
    if first.starts_with('/') {
        // SEPA text is wrapped inside words, so its lines are joined as they are.
        sepa(&lines.concat())
    } else if ["BEA", "GEA", "eCom"].iter().any(|p| first.starts_with(p)) {
        card(&lines.join("  "))
    } else if first.starts_with("SEPA ") && LABEL.is_match(&lines.join(" ")) {
        labelled(&unwrapped(lines))
    } else {
        other(&lines.join("  "))
    }
}

fn cleaned(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

fn sepa(text: &str) -> Description {
    let mut fields: Vec<(&str, String)> = Vec::new();
    for part in text.split('/').skip(1) {
        if KEYS.contains(&part) {
            fields.push((part, String::new()));
        } else if let Some((_, value)) = fields.last_mut() {
            if !value.is_empty() || part.is_empty() {
                value.push('/');
            }
            value.push_str(part);
        }
    }
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.trim_matches('/').to_owned())
    };
    let note = get("REMI").map(|remi| REMI_CODE.replace(&remi, "").into_owned());
    Description {
        payee: get("NAME").as_deref().and_then(cleaned),
        note: note.as_deref().and_then(cleaned),
        iban: get("IBAN")
            .map(|iban| iban.trim().to_owned())
            .filter(|iban| !iban.is_empty()),
    }
}

/// The lines of a field as one text. A full line was wrapped, also inside a word, so it goes on
/// without a space; a shorter one ended a part of its own.
fn unwrapped(lines: &[String]) -> String {
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
        text.push_str(line);
        let width = if at == 0 { FULL_LINE - 4 } else { FULL_LINE };
        if line.chars().count() < width {
            text.push(' ');
        }
    }
    text
}

/// ABN AMRO's older SEPA layout: the kind, such as "SEPA OVERBOEKING", then labelled parts such
/// as `IBAN: NL02RABO0123456789`, `NAAM: J DE VRIES` and `OMSCHRIJVING: Rent December`.
fn labelled(text: &str) -> Description {
    let labels: Vec<_> = LABEL.captures_iter(text).collect();
    let get = |key: &str| {
        let at = labels.iter().position(|found| &found[1] == key)?;
        let start = labels[at].get(0).unwrap().end();
        let end = labels
            .get(at + 1)
            .map_or(text.len(), |next| next.get(0).unwrap().start());
        cleaned(&text[start..end])
    };
    Description {
        payee: get("NAAM"),
        note: get("OMSCHRIJVING"),
        iban: get("IBAN").map(|iban| iban.replace(' ', "")),
    }
}

/// A card payment or a cash withdrawal: the method, the shop with the card number, the number
/// and time of the payment, and the place.
fn card(text: &str) -> Description {
    let mut payee = None;
    let mut place = Vec::new();
    for (at, field) in SPACES.split(text.trim()).enumerate() {
        let field = field.trim();
        if at == 0 || field.is_empty() {
            // The method, such as "BEA, GOOGLE PAY".
            continue;
        }
        if let Some((shop, _)) = field.split_once(",PAS") {
            // The older layout has the time before the shop.
            let shop = WHEN.replace(shop, "");
            payee = cleaned(&shop);
        } else if field.starts_with("NR:")
            || field.starts_with("KAARTNUMMER:")
            || (WHEN.is_match(field) && WHEN.replace(field, "").trim().is_empty())
        {
            // The number and the time of the payment, and the end of the card's number.
        } else {
            place.push(field);
        }
    }
    if payee.is_none() && !place.is_empty() {
        payee = cleaned(place.remove(0));
    }
    Description {
        payee,
        note: cleaned(&place.join(" ")),
        iban: None,
    }
}

/// Any other text: the payee up to the first wide space, and the rest as the note.
fn other(text: &str) -> Description {
    let text = text.trim();
    let (payee, note) = match SPACES.find(text) {
        Some(gap) => (&text[..gap.start()], &text[gap.end()..]),
        None => (text, ""),
    };
    Description {
        payee: cleaned(payee),
        note: cleaned(note),
        iban: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up statement in ABN AMRO's layout.
    fn statement(entries: &str, opening: &str, closing: &str) -> String {
        format!(
            "ABNANL2A\r\n940\r\nABNANL2A\r\n:20:ABN AMRO BANK NV\r\n:25:417164300\r\n:28:12345/1\r\n:60F:{opening}\r\n{entries}:62F:{closing}\r\n-\r\n"
        )
    }

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|l| (*l).to_owned()).collect()
    }

    #[test]
    fn recognises_mt940_by_its_content() {
        assert!(is_mt940(&statement("", "C241202EUR0,", "C241203EUR0,")));
        assert!(is_mt940("\u{feff}:20:STATEMENT\n:25:1\n"));
        assert!(is_mt940("{1:F01ABNANL2AXXX}{2:O940}{4:\r\n:20:X\r\n"));
        assert!(!is_mt940(
            "Date,Account,Amount,Type\n2026-01-01,A,1,income\n"
        ));
        assert!(!is_mt940("a\nb\nc\nd\ne\n:20:late\n"));
    }

    #[test]
    fn several_days_in_one_file() {
        let day = |d: &str, open: &str, close: &str, entry: &str| {
            format!(
                ":20:ABN AMRO BANK NV\n:25:417164300\n:60F:C2412{d}EUR{open}\n{entry}:62F:C2412{d}EUR{close}\n-\n"
            )
        };
        let mut text = String::from("ABNANL2A\n940\nABNANL2A\n");
        for d in 1..=30 {
            let balance = 99 + d;
            let entry = format!(
                ":61:2412{d:02}12{d:02}C1,N658NONREF\n:86:/TRTP/SEPA OVERBOEKING/NAME/A/EREF/X\n"
            );
            text.push_str(&day(
                &format!("{d:02}"),
                &format!("{balance},"),
                &format!("{},", balance + 1),
                &entry,
            ));
        }
        let statements = read(&text).unwrap();
        assert_eq!(statements.len(), 30);
        assert!(statements.iter().all(|s| s.entries.len() == 1));
        assert_eq!(statements[29].closing.amount, Amount::parse("130").unwrap());
    }

    #[test]
    fn reads_a_statement() {
        let text = statement(
            ":61:2412031203D42,1N426NONREF\r\n:86:BEA, GOOGLE PAY                  ALBERT HEIJN 1234,PAS123\r\nNR:AB123456, 03.12.24/14:33      AMSTERDAM\r\n:61:2412031203C1000,N658NONREF\r\n:86:/TRTP/SEPA OVERBOEKING/IBAN/NL02RABO0123456789/BIC/RABONL2U/NAME/\r\nJ DE VRIES/REMI/Rent December/EREF/NOTPROVIDED\r\n",
            "C241202EUR120,00",
            "C241203EUR1077,90",
        );
        let statements = read(&text).unwrap();
        let s = &statements[0];
        assert_eq!(
            (s.line, s.number.as_str(), s.currency()),
            (4, "417164300", "EUR")
        );
        assert_eq!(s.opening.date.as_str(), "2024-12-02");
        assert_eq!(s.closing.amount, Amount::parse("1077.90").unwrap());
        assert_eq!(s.entries.len(), 2);
        let card = &s.entries[0];
        assert_eq!(
            (card.line, card.date.as_str(), card.amount.as_str()),
            (8, "2024-12-03", "-42.1")
        );
        assert_eq!(card.description.payee.as_deref(), Some("ALBERT HEIJN 1234"));
        assert_eq!(card.description.note.as_deref(), Some("AMSTERDAM"));
        let rent = &s.entries[1];
        assert_eq!(rent.amount, "1000");
        assert_eq!(rent.description.payee.as_deref(), Some("J DE VRIES"));
        assert_eq!(rent.description.iban.as_deref(), Some("NL02RABO0123456789"));
    }

    #[test]
    fn lf_and_swift_blocks() {
        let text = "{1:F01ABNANL2AXXXX0000000000}{2:O940}{4:\n:20:X\n:25:NL91ABNA0417164300EUR\n:60M:D241202EUR10,\n:61:241203C10,NTRFNONREF\n:62M:C241203EUR0,\n-}\n";
        let s = &read(text).unwrap()[0];
        assert_eq!(s.number, "NL91ABNA0417164300EUR");
        assert_eq!(s.opening.amount, Amount::parse("-10").unwrap());
        assert_eq!(s.entries[0].amount, "10");
        assert_eq!(s.entries[0].description, Description::default());
    }

    #[test]
    fn headers_between_statements_and_a_line_with_a_dash() {
        let one = |d: &str, open: &str, close: &str| {
            format!(
                "ABNANL2A\r\n940\r\nABNANL2A\r\n:20:ABN AMRO BANK NV\r\n:25:417164300\r\n:60F:C2412{d}EUR{open}\r\n:61:2412{d}12{d}D1,N247NONREF\r\n:86:/TRTP/SEPA INCASSO/NAME/ENERGY/REMI/December\r\n- January/EREF/X\r\n:62F:C2412{d}EUR{close}\r\n-\r\n"
            )
        };
        let text = one("02", "10,", "9,") + &one("03", "9,", "8,");
        let statements = read(&text).unwrap();
        assert_eq!(statements.len(), 2);
        assert_eq!(statements[1].line, 15);
        let note = statements[0].entries[0].description.note.clone();
        assert_eq!(note.as_deref(), Some("December- January"));
    }

    #[test]
    fn signs_of_entries() {
        let text = statement(
            ":61:2412031203D10,NTRFNONREF\n:61:2412031203C20,NTRFNONREF\n:61:2412031203RD25,00NTRFNONREF\n:61:2412031203RC5,NTRFNONREF\n:61:2412031203DR1,50NTRFNONREF\n",
            "C241202EUR100,",
            "C241203EUR128,50",
        );
        let amounts: Vec<String> = read(&text).unwrap()[0]
            .entries
            .iter()
            .map(|e| e.amount.clone())
            .collect();
        // The last one has the funds code R.
        assert_eq!(amounts, ["-10", "20", "25.00", "-5", "-1.50"]);
    }

    #[test]
    fn amounts_with_any_number_of_decimals() {
        assert_eq!(amount("1000,", false), "1000");
        assert_eq!(amount("335,5", true), "-335.5");
        assert_eq!(amount("6,69", true), "-6.69");
        assert_eq!(
            Amount::parse(&amount("1000,", false)).unwrap(),
            Amount::parse("1000.00").unwrap()
        );
        assert_eq!(
            Amount::parse(&amount("335,5", false)).unwrap(),
            Amount::parse("335.50").unwrap()
        );
        // Three decimals are left to the CSV rules, which report them at the column Amount.
        assert!(Amount::parse(&amount("1,234", false)).is_err());
        let text = statement(
            ":61:2412031203D1,234NTRFNONREF\n",
            "C241202EUR10,",
            "C241203EUR0,",
        );
        assert_eq!(read(&text).unwrap()[0].entries[0].amount, "-1.234");
    }

    #[test]
    fn a_statement_adds_up() {
        let ok = statement(
            ":61:2412031203D6,50N426NONREF\n:61:2412031203D60,25N247NONREF\n:61:2412031203C1000,N658NONREF\n",
            "C241202EUR120,00",
            "C241203EUR1053,25",
        );
        assert!(read(&ok).is_ok());
        let missing = statement(
            ":61:2412031203D20,N426NONREF\n",
            "C241202EUR100,",
            "C241203EUR50,",
        );
        let error = read(&missing).unwrap_err();
        assert!(
            error.contains("starts on line 4 does not add up"),
            "{error}"
        );
    }

    #[test]
    fn problems_of_the_whole_file() {
        for (text, message) in [
            (
                ":20:X\n:60F:C241202EUR0,\n:61:241203C1,N\n:62F:C241203EUR1,\n",
                "starts on line 1 has no account number",
            ),
            (
                ":20:X\n:25:1\n:61:241203C1,N\n:62F:C241203EUR1,\n",
                "has no opening balance",
            ),
            (
                ":20:X\n:25:1\n:60F:C241202EUR0,\n:61:241203C1,N\n",
                "has no closing balance",
            ),
            (
                ":20:X\n:25:1\n:60F:C241202EUR0,\n:61:241203C1,N\n:62F:X\n",
                "Line 5: the balance",
            ),
            (
                ":20:X\n:25:1\n:60F:C241202EUR0,\n:61:hello\n:62F:C241203EUR1,\n",
                "Line 4: the entry",
            ),
            (
                ":20:X\n:25:1\n:60F:C241202EUR0,\n:62F:C241203EUR0,\n",
                "no entries",
            ),
        ] {
            let error = read(text).unwrap_err();
            assert!(error.contains(message), "{text:?}: {error}");
        }
    }

    #[test]
    fn limits_of_a_file() {
        let entry = ":61:241203C1,N\n";
        let many = format!(
            ":20:X\n:25:1\n:60F:C241202EUR0,\n{}:62F:C241203EUR0,\n",
            entry.repeat(MAX_ROWS + 1)
        );
        assert!(read(&many).unwrap_err().contains("at most 50000 rows"));
        let large = format!(":20:X\n{}", "x".repeat(MAX_BYTES));
        assert!(read(&large).unwrap_err().contains("10 MB"));
    }

    #[test]
    fn sepa_descriptions() {
        let d = describe(&lines(&[
            "/TRTP/SEPA OVERBOEKING/IBAN/NL02RABO0123456789/BIC/RABONL2U/NAME/J DE VRIES/REMI/Rent December/EREF/NOTPROVIDED",
        ]));
        assert_eq!(d.payee.as_deref(), Some("J DE VRIES"));
        assert_eq!(d.note.as_deref(), Some("Rent December"));
        assert_eq!(d.iban.as_deref(), Some("NL02RABO0123456789"));

        // Wrapped inside a word, and iDEAL whose type has a slash.
        let d = describe(&lines(&[
            "/TRTP/IDEAL/WERO/IBAN/NL02RABO0123456789/BIC/RABONL2U/NAME/BOL.C",
            "OM/REMI/Order 1234/EREF/NOTPROVIDED",
        ]));
        assert_eq!(d.payee.as_deref(), Some("BOL.COM"));
        assert_eq!(d.note.as_deref(), Some("Order 1234"));

        // A direct debit, with its keys in another order.
        let d = describe(&lines(&[
            "/TRTP/SEPA INCASSO ALGEMEEN DOORLOPEND/CSID/NL00ZZZ000000000000",
            "/NAME/ENERGY B.V./MARF/123/REMI/December - January/IBAN/NL02RA",
            "BO0123456789/BIC/RABONL2U/EREF/0000",
        ]));
        assert_eq!(d.payee.as_deref(), Some("ENERGY B.V."));
        assert_eq!(d.note.as_deref(), Some("December - January"));
        assert_eq!(d.iban.as_deref(), Some("NL02RABO0123456789"));

        // A slash inside a description is kept, codes before it are not.
        let d = describe(&lines(&[
            "/TRTP/SEPA OVERBOEKING/NAME/SHOP/REMI/USTD//Order 12/34 paid/EREF/X",
        ]));
        assert_eq!(d.note.as_deref(), Some("Order 12/34 paid"));
        let d = describe(&lines(&[
            "/TRTP/SEPA OVERBOEKING/NAME/SHOP/REMI/STRD/CUR/RF18539007547034/EREF/X",
        ]));
        assert_eq!(d.note.as_deref(), Some("RF18539007547034"));
        // No REMI and no IBAN.
        let d = describe(&lines(&["/TRTP/SEPA OVERBOEKING/NAME/SHOP/EREF/X"]));
        assert_eq!((d.note, d.iban), (None, None));
    }

    #[test]
    fn card_payments() {
        let d = describe(&lines(&[
            "BEA, GOOGLE PAY                  ALBERT HEIJN 1234,PAS123",
            "NR:AB123456, 03.12.24/14:33      AMSTERDAM",
        ]));
        assert_eq!(d.payee.as_deref(), Some("ALBERT HEIJN 1234"));
        assert_eq!(d.note.as_deref(), Some("AMSTERDAM"));
        assert_eq!(d.iban, None);

        // With the card itself, the shop has no card number, and the card's number ends the text.
        let d = describe(&lines(&[
            "BEA, BETAALPAS                   BAKERY DE VRIES",
            "NR:AB123456, 06.11.26/15:05      HAARLEM",
            "KAARTNUMMER: **1234",
        ]));
        assert_eq!(d.payee.as_deref(), Some("BAKERY DE VRIES"));
        assert_eq!(d.note.as_deref(), Some("HAARLEM"));

        // Lines that are not padded: the shop's card number does not join the next line.
        let d = describe(&lines(&[
            "BEA, BETAALPAS                   SHOP,PAS502",
            "NR:44661172, 27.08.26/11:36      UTRECHT",
        ]));
        assert_eq!(
            (d.payee.as_deref(), d.note.as_deref()),
            (Some("SHOP"), Some("UTRECHT"))
        );

        // The place goes on to a third line.
        let d = describe(&lines(&[
            "BEA, BETAALPAS                   FISH SHOP,PAS502",
            "NR:2D97DG   28.08.26/11.37       BUNSCHOTEN",
            "SPAKENBURG",
        ]));
        assert_eq!(d.payee.as_deref(), Some("FISH SHOP"));
        assert_eq!(d.note.as_deref(), Some("BUNSCHOTEN SPAKENBURG"));

        // The older layout, with the time before the shop.
        let d = describe(&lines(&["BEA   NR:XXXX   03.12.24/14.33 SHOP,PAS123"]));
        assert_eq!(d.payee.as_deref(), Some("SHOP"));
        assert_eq!(d.note, None);

        // A cash withdrawal and an online payment.
        let d = describe(&lines(&[
            "GEA, BETAALPAS                   GELDAUTOMAAT 12,PAS123",
            "NR:AB12, 03.12.24/14:33          DELFT",
        ]));
        assert_eq!(d.payee.as_deref(), Some("GELDAUTOMAAT 12"));
        let d = describe(&lines(&[
            "eCom, Apple Pay                  WEBSHOP,PAS123",
            "NR:AB12, 03.12.24/14:33          ONLINE",
        ]));
        assert_eq!(d.payee.as_deref(), Some("WEBSHOP"));
    }

    /// The made-up export in the layout of ABN AMRO: one statement per business day, with the
    /// weekend in Monday's statement.
    #[test]
    fn the_fixture_of_an_abn_amro_export() {
        let text = include_str!("../../tests/fixtures/abn-amro.sta");
        assert!(text.contains("\r\n"), "the bank's line ends");
        let statements = read(text).unwrap();
        assert_eq!(statements.len(), 10);
        let entries: Vec<&Entry> = statements.iter().flat_map(|s| &s.entries).collect();
        assert_eq!(entries.len(), 19);
        for pair in statements.windows(2) {
            assert_eq!(pair[0].closing, pair[1].opening);
        }
        for statement in &statements {
            let latest = statement
                .entries
                .iter()
                .map(|e| e.date.clone())
                .max()
                .unwrap();
            assert_eq!(statement.closing.date.as_str(), latest);
        }
        let monday: Vec<&str> = statements[5]
            .entries
            .iter()
            .map(|e| e.date.as_str())
            .collect();
        assert_eq!(monday, ["2024-12-07", "2024-12-08", "2024-12-09"]);

        let amounts: Vec<&str> = entries.iter().map(|e| e.amount.as_str()).collect();
        assert!(
            amounts.contains(&"1000") && amounts.contains(&"-112.5") && amounts.contains(&"-6.69")
        );
        let described = |payee: &str| {
            let found = entries
                .iter()
                .find(|e| e.description.payee.as_deref() == Some(payee))
                .unwrap_or_else(|| panic!("no payee {payee}"));
            found.description.clone()
        };
        // Wrapped inside words.
        let energy = described("POLDER ENERGIE B.V.");
        assert_eq!(energy.note.as_deref(), Some("Termijnbedrag december 2024"));
        assert_eq!(energy.iban.as_deref(), Some("NL44RABO0987654321"));
        // A space that falls on the wrap is lost, in a name and in a description.
        assert!(described("MEGASTORE EU SARL").iban.is_some());
        let webshop = described("WEBSHOP VOORBEELD");
        let note = webshop.note.as_deref();
        assert_eq!(
            note,
            Some("0050001234567890 1234567890123456 Bestelling1234")
        );
        // A place on a third line, and the other party's own numbers.
        assert_eq!(
            described("BAKKERIJ DE KORENAAR").note.as_deref(),
            Some("BUNSCHOTEN SPAKENBURG")
        );
        let insurer = described("ZORGVERZEKERAAR VOORBEELD N.V.");
        assert_eq!(
            insurer.note.as_deref(),
            Some("Factuurnr: 123456 Klantnr: 789")
        );
        let costs = described("ABN AMRO BANK N.V.");
        assert_eq!(
            costs.note.as_deref(),
            Some("BASISPAKKET BETALEN 3,95 BETAALPAS 1,50")
        );
        let savings = entries
            .iter()
            .filter(|e| e.description.iban.as_deref() == Some("NL02ABNA0123456789"))
            .count();
        assert_eq!(savings, 3);
    }

    /// Layouts of ABN AMRO's exports, with made-up text.
    #[test]
    fn layouts_of_a_real_export() {
        // A shop behind a payment service keeps its star.
        let d = describe(&lines(&[
            "BEA, GOOGLE PAY                  SQ*COFFEE BAR,PAS502",
            "NR:44661172, 27.08.26/11:36      UTRECHT",
        ]));
        assert_eq!(d.payee.as_deref(), Some("SQ*COFFEE BAR"));
        // The other party's own numbers in a description are part of the note, also when
        // they look like the card rule's "NR:".
        let d = describe(&lines(&[
            "/TRTP/SEPA INCASSO ALGEMEEN DOORLOPEND/CSID/NL00ZZZ000000000000/NAME/I",
            "NSURER N.V./MARF/123/REMI/Factuurnr: 123456 Klantnr: 789/IBAN/NL44RA",
            "BO0987654321/BIC/RABONL2U/EREF/0000",
        ]));
        assert_eq!(d.payee.as_deref(), Some("INSURER N.V."));
        assert_eq!(d.note.as_deref(), Some("Factuurnr: 123456 Klantnr: 789"));
        // iDEAL writes its references before the order in the description, and they stay.
        let d = describe(&lines(&[
            "/TRTP/IDEAL/IBAN/NL44RABO0987654321/BIC/RABONL2U/NAME/WEBSHOP/REMI/0",
            "050001234567890 1234567890123456 Order 42/EREF/01-01-2026 12:00 0050001234567890",
        ]));
        assert_eq!(d.payee.as_deref(), Some("WEBSHOP"));
        assert_eq!(
            d.note.as_deref(),
            Some("0050001234567890 1234567890123456 Order 42")
        );
    }

    /// The lines of a made-up description in the older layout, in cells of 33 characters.
    fn cells(rows: &[&[&str]]) -> Vec<String> {
        rows.iter()
            .map(|cells| {
                let (last, before) = cells.split_last().unwrap();
                before
                    .iter()
                    .map(|c| format!("{c:<33}"))
                    .collect::<String>()
                    + last
            })
            .collect()
    }

    #[test]
    fn older_sepa_descriptions() {
        // A transfer without a description, as from a savings account.
        let d = describe(&cells(&[
            &["SEPA OVERBOEKING", "IBAN: NL02RABO0123456789"],
            &["BIC: RABONL2U", "NAAM: J DE VRIES"],
            &["KENMERK: NOTPROVIDED"],
        ]));
        assert_eq!(d.payee.as_deref(), Some("J DE VRIES"));
        assert_eq!(d.note, None);
        assert_eq!(d.iban.as_deref(), Some("NL02RABO0123456789"));

        let d = describe(&cells(&[
            &["SEPA OVERBOEKING", "IBAN: NL02RABO0123456789"],
            &["BIC: RABONL2U", "NAAM: J DE VRIES"],
            &["OMSCHRIJVING: Rent December", "KENMERK: 1234567"],
        ]));
        assert_eq!(d.payee.as_deref(), Some("J DE VRIES"));
        assert_eq!(d.note.as_deref(), Some("Rent December"));

        // A direct debit: the creditor's id and the mandate are not kept.
        let d = describe(&cells(&[
            &[
                "SEPA INCASSO ALGEMEEN DOORLOPEND",
                "INCASSANT: NL00ZZZ000000000000",
            ],
            &["NAAM: ENERGY B.V.", "MACHTIGING: 123"],
            &["OMSCHRIJVING: December - January"],
            &["IBAN: NL44RABO0987654321", "KENMERK: 0042"],
        ]));
        assert_eq!(d.payee.as_deref(), Some("ENERGY B.V."));
        assert_eq!(d.note.as_deref(), Some("December - January"));
        assert_eq!(d.iban.as_deref(), Some("NL44RABO0987654321"));

        // A long description fills its line and goes on in the next one, inside a word.
        let long = "OMSCHRIJVING: Order 1234 of the new garden furniture, deli";
        let first = format!("{:<33}{}", "NAAM: WEBSHOP", &long[..32]);
        let wrapped = vec![
            format!("{:<33}{}", "SEPA IDEAL", "IBAN: NL44RABO0987654321"),
            first,
            format!("{}{}", &long[32..], "very in May"),
        ];
        assert_eq!(wrapped[1].chars().count(), FULL_LINE);
        let d = describe(&wrapped);
        assert_eq!(d.payee.as_deref(), Some("WEBSHOP"));
        assert_eq!(
            d.note.as_deref(),
            Some("Order 1234 of the new garden furniture, delivery in May")
        );

        // Text that starts like it but has no labels is other text.
        let d = describe(&lines(&["SEPA OVERBOEKING                 SHOP"]));
        assert_eq!(d.payee.as_deref(), Some("SEPA OVERBOEKING"));
    }

    #[test]
    fn other_text() {
        let d = describe(&lines(&[
            "ABN AMRO BANK N.V.               BASISPAKKET BETALEN         3,95",
            "BETAALPAS                   1,50",
        ]));
        assert_eq!(d.payee.as_deref(), Some("ABN AMRO BANK N.V."));
        assert_eq!(
            d.note.as_deref(),
            Some("BASISPAKKET BETALEN 3,95 BETAALPAS 1,50")
        );
        // German subfields fall into this rule too.
        let d = describe(&lines(&["166?00SEPA-UEBERWEISUNG?20EREF+X"]));
        assert_eq!(d.payee.as_deref(), Some("166?00SEPA-UEBERWEISUNG?20EREF+X"));
        assert_eq!(d.note, None);
    }

    #[test]
    fn an_entry_without_description() {
        let text = statement(
            ":61:2412031203D1,N426NONREF\n:61:2412031203D1,N426NONREF\n:86:SHOP  CITY\n",
            "C241202EUR2,",
            "C241203EUR0,",
        );
        let entries = &read(&text).unwrap()[0].entries;
        assert_eq!(entries[0].description, Description::default());
        assert_eq!(entries[1].description.payee.as_deref(), Some("SHOP"));
    }
}
