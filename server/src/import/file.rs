//! Reading the app's CSV format into rows, and checking each row on its own.

use std::collections::HashMap;

use crate::date::Day;
use crate::ledger::{MAX_NOTE, MAX_PAYEE, Reason};
use crate::money::Amount;
use crate::text::{self, Name};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_ROWS: usize = 50_000;
const MAX_GROUP: usize = 100;

/// The columns of the format, in the documented order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Date,
    Account,
    Amount,
    Type,
    Category,
    Payee,
    Note,
    Tags,
    Group,
}

impl Column {
    pub const ALL: [Self; 9] = [
        Self::Date,
        Self::Account,
        Self::Amount,
        Self::Type,
        Self::Category,
        Self::Payee,
        Self::Note,
        Self::Tags,
        Self::Group,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Account => "Account",
            Self::Amount => "Amount",
            Self::Type => "Type",
            Self::Category => "Category",
            Self::Payee => "Payee",
            Self::Note => "Note",
            Self::Tags => "Tags",
            Self::Group => "Group",
        }
    }

    fn required(self) -> bool {
        matches!(self, Self::Date | Self::Account | Self::Amount | Self::Type)
    }
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Income,
    Expense,
    Refund,
    Transfer,
    Value,
    /// Value changes of a tracking account, by their reason.
    Interest,
    Dividend,
    Costs,
    Change,
}

impl Kind {
    fn parse(text: &str) -> Option<Self> {
        Some(match text.to_lowercase().as_str() {
            "income" => Self::Income,
            "expense" => Self::Expense,
            "refund" => Self::Refund,
            "transfer" => Self::Transfer,
            "value" => Self::Value,
            "interest" => Self::Interest,
            "dividend" => Self::Dividend,
            "costs" => Self::Costs,
            "change" => Self::Change,
            _ => return None,
        })
    }

    /// The type as the column Type writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
            Self::Refund => "refund",
            Self::Transfer => "transfer",
            Self::Value => "value",
            Self::Interest => "interest",
            Self::Dividend => "dividend",
            Self::Costs => "costs",
            Self::Change => "change",
        }
    }

    /// Interest, dividend, costs or change: a value update of its amount.
    pub fn is_change(self) -> bool {
        self.reason().is_some()
    }

    /// The reason of a value change.
    pub fn reason(self) -> Option<Reason> {
        match self {
            Self::Interest => Some(Reason::Interest),
            Self::Dividend => Some(Reason::Dividend),
            Self::Costs => Some(Reason::Costs),
            Self::Change => Some(Reason::Market),
            _ => None,
        }
    }

    /// The type of a value change with a reason.
    pub fn of_reason(reason: Reason) -> Self {
        match reason {
            Reason::Interest => Self::Interest,
            Reason::Dividend => Self::Dividend,
            Reason::Costs => Self::Costs,
            Reason::Market => Self::Change,
        }
    }

    /// Income, expense or refund: a line of a transaction.
    pub fn is_line(self) -> bool {
        matches!(self, Self::Income | Self::Expense | Self::Refund)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowError {
    pub column: Column,
    pub message: String,
}

/// One row of the file, as written and as understood.
#[derive(Debug, Clone)]
pub struct Row {
    /// Line in the file where the row starts, counted from 1.
    pub line: u64,
    /// The values in the documented order of the columns. Missing columns are empty.
    pub values: [String; 9],
    pub date: Option<Day>,
    pub account: Option<Name>,
    pub amount: Option<Amount>,
    pub kind: Option<Kind>,
    pub category: Option<Name>,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub tags: Vec<Name>,
    pub group: Option<String>,
    pub errors: Vec<RowError>,
    /// For a statement whose number no account has: that number, which the column Account
    /// holds instead of a name.
    pub bank_number: Option<String>,
    /// The other side of a transfer, which the file does not have but the check adds.
    pub added: bool,
    /// The file's own values, when a change on the Import page made them different.
    pub original: Option<[String; 9]>,
    /// A row of a statement that neither keywords nor history sort: the user chooses its
    /// category on the Import page.
    pub to_sort: bool,
    /// The keyword of a category or account that sorted a row of a statement.
    pub keyword: Option<String>,
}

impl Row {
    pub fn error(&mut self, column: Column, message: impl Into<String>) {
        let message = message.into();
        let known = self
            .errors
            .iter()
            .any(|e| e.column == column && e.message == message);
        if !known {
            self.errors.push(RowError { column, message });
        }
    }

    /// Marks a row of a statement whose category is left to the user. Its missing category is
    /// an error only once the check knows that the row is saved, so it loses the error of
    /// parsing.
    pub fn sort_later(&mut self) {
        self.to_sort = true;
        if self.category.is_none() {
            self.errors
                .retain(|e| !(e.column == Column::Category && e.message == ENTER_CATEGORY));
        }
    }

    pub fn value(&self, column: Column) -> &str {
        &self.values[column as usize]
    }
}

/// Reads the text of a file. Fails for problems of the whole file, which stop the check.
pub fn read(content: &str) -> Result<Vec<Row>, String> {
    if content.len() > MAX_BYTES {
        return Err("A file can have at most 10 MB.".into());
    }
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(content.as_bytes());
    let mut records = reader.records();

    let header = loop {
        match records.next() {
            None => return Err("The file is empty.".into()),
            Some(record) => {
                let record = record.map_err(describe)?;
                if !blank(&record) {
                    break record;
                }
            }
        }
    };
    let columns = columns(&header)?;

    let mut rows = Vec::new();
    let mut lines = Lines::new(content);
    for record in records {
        let record = record.map_err(describe)?;
        let line = record.position().map_or(0, |p| lines.at(p.byte()));
        if blank(&record) {
            continue;
        }
        if record.len() != header.len() {
            return Err(format!(
                "Line {line} has {} values, but the first line names {} columns.",
                record.len(),
                header.len()
            ));
        }
        if rows.len() == MAX_ROWS {
            return Err(format!("A file can have at most {MAX_ROWS} rows."));
        }
        let mut values: [String; 9] = Default::default();
        for (column, value) in columns.iter().zip(record.iter()) {
            values[*column as usize] = value.to_owned();
        }
        rows.push(parse(line, values));
    }
    if rows.is_empty() {
        return Err("The file has no rows below the names of the columns.".into());
    }
    Ok(rows)
}

/// Line numbers of records, which come in order. The reader counts empty lines before a record
/// as part of it, so the line is that of its first character.
pub(crate) struct Lines<'a> {
    text: &'a [u8],
    byte: usize,
    line: u64,
}

impl<'a> Lines<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            byte: 0,
            line: 1,
        }
    }

    pub(crate) fn at(&mut self, byte: u64) -> u64 {
        let mut start = usize::try_from(byte)
            .unwrap_or(usize::MAX)
            .min(self.text.len());
        while start < self.text.len() && matches!(self.text[start], b'\n' | b'\r') {
            start += 1;
        }
        if start >= self.byte {
            self.line += self.text[self.byte..start]
                .iter()
                .filter(|b| **b == b'\n')
                .count() as u64;
            self.byte = start;
        }
        self.line
    }
}

pub(crate) fn describe(error: csv::Error) -> String {
    match error.position() {
        Some(position) => format!("Line {} cannot be read: {error}.", position.line()),
        None => format!("The file cannot be read: {error}."),
    }
}

/// An empty line, or a line of only commas as spreadsheets write them.
pub(crate) fn blank(record: &csv::StringRecord) -> bool {
    record.iter().all(|value| value.trim().is_empty())
}

fn columns(header: &csv::StringRecord) -> Result<Vec<Column>, String> {
    let known: HashMap<String, Column> = Column::ALL
        .iter()
        .map(|c| (c.name().to_lowercase(), *c))
        .collect();
    let mut columns = Vec::new();
    for name in header {
        let column = known
            .get(&name.trim().to_lowercase())
            .ok_or_else(|| format!("The column \"{}\" is unknown. The columns are Date, Account, Amount, Type, Category, Payee, Note, Tags and Group.", name.trim()))?;
        if columns.contains(column) {
            return Err(format!("The column {} is named twice.", column.name()));
        }
        columns.push(*column);
    }
    let missing: Vec<&str> = Column::ALL
        .iter()
        .filter(|c| c.required() && !columns.contains(c))
        .map(|c| c.name())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "The file needs the columns {}.",
            missing.join(", ")
        ));
    }
    Ok(columns)
}

/// Checks the values of one row on their own.
const ENTER_CATEGORY: &str = "Enter a category.";

pub fn parse(line: u64, values: [String; 9]) -> Row {
    let raw = values.clone();
    let value = |column: Column| raw[column as usize].trim().to_owned();
    let mut row = Row {
        line,
        values,
        date: None,
        account: None,
        amount: None,
        kind: None,
        category: None,
        payee: None,
        note: None,
        tags: Vec::new(),
        group: None,
        errors: Vec::new(),
        bank_number: None,
        added: false,
        original: None,
        to_sort: false,
        keyword: None,
    };

    let date = value(Column::Date);
    match Day::parse(&date) {
        Some(day) => row.date = Some(day),
        None if date.is_empty() => row.error(Column::Date, "Enter a date."),
        None => row.error(Column::Date, "Write the date as 2026-03-02."),
    }

    match text::name(&value(Column::Account)) {
        Ok(name) => row.account = Some(name),
        Err(_) if value(Column::Account).is_empty() => {
            row.error(Column::Account, "Enter an account.")
        }
        Err(_) => row.error(Column::Account, "The name is too long."),
    }

    let amount = value(Column::Amount);
    match Amount::parse(&amount) {
        Ok(parsed) => row.amount = Some(parsed),
        Err(_) if amount.is_empty() => row.error(Column::Amount, "Enter an amount."),
        Err("an amount has at most two decimals") => {
            row.error(Column::Amount, "An amount has at most two decimals.")
        }
        Err("the amount is too large") => row.error(Column::Amount, "The amount is too large."),
        Err(_) => row.error(
            Column::Amount,
            "Write the amount like -1234.56: a dot for decimals, no thousands separator and no currency.",
        ),
    }

    let kind = value(Column::Type);
    match Kind::parse(&kind) {
        Some(parsed) => row.kind = Some(parsed),
        None if kind.is_empty() => row.error(Column::Type, "Enter a type."),
        None => row.error(
            Column::Type,
            "The type is income, expense, refund, transfer, value, interest, dividend, costs or change.",
        ),
    }

    let category = value(Column::Category);
    if !category.is_empty() {
        match text::name(&category) {
            Ok(name) => row.category = Some(name),
            Err(_) => row.error(Column::Category, "The name is too long."),
        }
    }

    match text::optional("", &Some(value(Column::Payee)), MAX_PAYEE) {
        Ok(payee) => row.payee = payee,
        Err(_) => row.error(Column::Payee, "The text is too long."),
    }
    match text::optional("", &Some(value(Column::Note)), MAX_NOTE) {
        Ok(note) => row.note = note,
        Err(_) => row.error(Column::Note, "The text is too long."),
    }

    for tag in value(Column::Tags).split(';').map(str::trim) {
        if tag.is_empty() {
            continue;
        }
        match text::name(tag) {
            Ok(name) if row.tags.iter().any(|t| t.key == name.key) => {}
            Ok(name) => row.tags.push(name),
            Err(_) => row.error(Column::Tags, "A tag name is too long."),
        }
    }

    let group = value(Column::Group);
    if group.chars().count() > 100 {
        row.error(Column::Group, "The group is too long.");
    } else if !group.is_empty() {
        row.group = Some(group);
    }

    if let Some(kind) = row.kind {
        type_rules(&mut row, kind);
    }
    row
}

/// The rules that depend on the type.
fn type_rules(row: &mut Row, kind: Kind) {
    if let Some(amount) = row.amount {
        let wrong = match kind {
            Kind::Expense => (!amount.is_negative()).then_some("An expense is below zero."),
            Kind::Income => (!amount.is_positive()).then_some("Income is above zero."),
            Kind::Refund => (!amount.is_positive()).then_some("A refund is above zero."),
            Kind::Transfer => (amount == Amount::ZERO).then_some("A transfer is not zero."),
            Kind::Value => None,
            Kind::Dividend if !amount.is_positive() => Some("A dividend is above zero."),
            _ if amount == Amount::ZERO => Some("A value change is not zero."),
            _ => None,
        };
        if let Some(message) = wrong {
            row.error(Column::Amount, message);
        }
    }
    if kind.is_line() && row.category.is_none() && row.value(Column::Category).trim().is_empty() {
        row.error(Column::Category, ENTER_CATEGORY);
    }
    if !row.tags.is_empty() && !matches!(kind, Kind::Expense | Kind::Refund) {
        row.error(Column::Tags, "Only expenses and refunds have tags.");
    }
    match kind {
        Kind::Transfer => {
            if row.payee.is_some() {
                row.error(Column::Payee, "A transfer has no payee.");
            }
            if row.group.is_none() {
                row.error(
                    Column::Group,
                    "A transfer needs two rows with the same group.",
                );
            }
        }
        Kind::Value => {
            for (column, filled) in [
                (Column::Category, row.category.is_some()),
                (Column::Payee, row.payee.is_some()),
                (Column::Group, row.group.is_some()),
            ] {
                if filled {
                    row.error(
                        column,
                        format!("A value update has no {}.", column.name().to_lowercase()),
                    );
                }
            }
        }
        _ if kind.is_change() => {
            for (column, filled) in [
                (Column::Category, row.category.is_some()),
                (Column::Group, row.group.is_some()),
            ] {
                if filled {
                    row.error(
                        column,
                        format!("A value change has no {}.", column.name().to_lowercase()),
                    );
                }
            }
        }
        _ => {}
    }
}

/// Rows that become one transaction or one transfer, by their position in the list of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    Transaction(Vec<usize>),
    Transfer([usize; 2]),
    Value(usize),
    /// Interest, dividend, costs or change.
    Change(usize),
}

/// Puts rows together by their group and checks what the rows of a group must share.
/// Rows whose type is unknown belong to no unit.
pub fn group(rows: &mut [Row]) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        let Some(kind) = row.kind else { continue };
        match (&row.group, kind) {
            (_, Kind::Value) => units.push((i, Unit::Value(i))),
            (_, kind) if kind.is_change() => units.push((i, Unit::Change(i))),
            (None, Kind::Transfer) => {}
            (None, _) => units.push((i, Unit::Transaction(vec![i]))),
            (Some(group), _) => {
                let at = *index.entry(group.clone()).or_insert_with(|| {
                    groups.push((group.clone(), Vec::new()));
                    groups.len() - 1
                });
                groups[at].1.push(i);
            }
        }
    }

    for (_, members) in groups {
        let transfers = members
            .iter()
            .filter(|i| rows[**i].kind == Some(Kind::Transfer))
            .count();
        let first = members[0];
        if transfers > 0 && transfers < members.len() {
            for i in &members {
                rows[*i].error(
                    Column::Group,
                    "A group is either one transfer or one split transaction, not both.",
                );
            }
        } else if transfers > 0 {
            if members.len() == 2 {
                units.push((first, Unit::Transfer([members[0], members[1]])));
            } else {
                let message = if members.len() == 1 {
                    "A transfer needs two rows with this group.".to_owned()
                } else {
                    format!(
                        "A transfer has two rows, but {} rows have this group.",
                        members.len()
                    )
                };
                for i in &members {
                    rows[*i].error(Column::Group, message.clone());
                }
            }
        } else {
            split_rules(rows, &members);
            units.push((first, Unit::Transaction(members)));
        }
    }
    units.sort_by_key(|(first, _)| *first);
    units.into_iter().map(|(_, unit)| unit).collect()
}

/// The rows of a split transaction share account, date and payee.
fn split_rules(rows: &mut [Row], members: &[usize]) {
    let first = &rows[members[0]];
    let account = first.account.as_ref().map(|a| a.key.clone());
    let date = first.date.clone();
    let payees: Vec<String> = members
        .iter()
        .filter_map(|i| rows[*i].payee.as_ref().map(|p| p.to_lowercase()))
        .collect();
    let mut message = None;
    if members
        .iter()
        .any(|i| rows[*i].account.as_ref().map(|a| a.key.clone()) != account)
    {
        message = Some("All rows of a group are in the same account.");
    } else if members.iter().any(|i| rows[*i].date != date) {
        message = Some("All rows of a group have the same date.");
    } else if payees.iter().any(|p| *p != payees[0]) {
        message = Some("All rows of a group have the same payee, or no payee.");
    } else if members.len() > MAX_GROUP {
        message = Some("A transaction has at most 100 lines.");
    }
    if let Some(message) = message {
        for i in members {
            rows[*i].error(Column::Group, message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n";

    fn rows(body: &str) -> Vec<Row> {
        read(&format!("{HEADER}{body}")).unwrap()
    }

    fn errors(row: &Row) -> Vec<(&'static str, &str)> {
        row.errors
            .iter()
            .map(|e| (e.column.name(), e.message.as_str()))
            .collect()
    }

    #[test]
    fn a_row_to_sort_waits_for_its_category() {
        let mut rows = rows(
            "2026-03-02,Joint EUR,-42.10,expense,,Albert Heijn,,,\n\
             2026-13-03,Joint EUR,-1.10,expense,,Bakery,,,\n",
        );
        assert_eq!(errors(&rows[0]), [("Category", "Enter a category.")]);
        rows[0].sort_later();
        assert!(rows[0].to_sort);
        assert!(rows[0].errors.is_empty(), "{:?}", rows[0].errors);
        // Other errors stay.
        rows[1].sort_later();
        assert_eq!(errors(&rows[1]).len(), 1, "{:?}", rows[1].errors);
        assert_ne!(errors(&rows[1])[0].1, "Enter a category.");
    }

    #[test]
    fn reads_a_row() {
        let rows = rows("2026-03-02,Joint EUR,-42.10,expense,Groceries,Albert Heijn,,,\n");
        let row = &rows[0];
        assert_eq!(row.line, 2);
        assert_eq!(row.date, Day::parse("2026-03-02"));
        assert_eq!(row.amount, Amount::parse("-42.10").ok());
        assert_eq!(row.kind, Some(Kind::Expense));
        assert_eq!(row.account.as_ref().unwrap().key, "joint eur");
        assert_eq!(row.payee.as_deref(), Some("Albert Heijn"));
        assert!(row.errors.is_empty(), "{:?}", row.errors);
    }

    #[test]
    fn reads_quotes_marks_and_empty_lines() {
        let rows = rows(
            "\n2026-03-02,Joint EUR,-42.10,expense,Rent,,\"Rent, March\n2nd part\",,\n\n,,,,,,,,\n2026-03-03,Joint EUR,-1,expense,Rent,,\"say \"\"hi\"\"\",,\n",
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].note.as_deref(), Some("Rent, March\n2nd part"));
        assert_eq!(rows[0].line, 3);
        assert_eq!(rows[1].line, 7);
        assert_eq!(rows[1].note.as_deref(), Some("say \"hi\""));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_first_column() {
        let rows = read("\u{feff}date,account,amount,type\n2026-01-01,A,1,transfer\n").unwrap();
        assert_eq!(rows[0].date, Day::parse("2026-01-01"));
    }

    #[test]
    fn columns_in_any_order_and_letter_case() {
        let rows = read(" type ,AMOUNT,account,date\nexpense,-1,A,2026-01-01\n").unwrap();
        assert_eq!(rows[0].kind, Some(Kind::Expense));
        assert_eq!(rows[0].value(Column::Category), "");
    }

    #[test]
    fn problems_of_the_whole_file() {
        for (file, message) in [
            ("", "empty"),
            ("\n\n", "empty"),
            ("Date,Account,Amount,Type\n", "no rows"),
            (
                "Date,Account,Amount,Type,Catgory\n",
                "\"Catgory\" is unknown",
            ),
            ("Date,Account,Amount,Type,date\n", "Date is named twice"),
            ("Date,Account,Category\n", "needs the columns Amount, Type"),
            (
                "Date,Account,Amount,Type\n2026-01-01,A,1\n",
                "Line 2 has 3 values",
            ),
        ] {
            let error = read(file).unwrap_err();
            assert!(error.contains(message), "{file:?}: {error}");
        }
    }

    #[test]
    fn limits_of_a_file() {
        let row = "2026-01-01,A,1,income,B,,,,\n";
        let many = format!("{HEADER}{}", row.repeat(MAX_ROWS + 1));
        assert!(read(&many).unwrap_err().contains("at most 50000 rows"));
        assert_eq!(
            read(&format!("{HEADER}{}", row.repeat(MAX_ROWS)))
                .unwrap()
                .len(),
            MAX_ROWS
        );
        let large = format!(
            "{HEADER}2026-01-01,A,1,income,B,,{},,\n",
            "x".repeat(MAX_BYTES)
        );
        assert!(read(&large).unwrap_err().contains("10 MB"));
    }

    #[test]
    fn checks_each_value() {
        for (row, column, message) in [
            (",A,-1,expense,B,,,,", "Date", "Enter a date."),
            ("2026-02-30,A,-1,expense,B,,,,", "Date", "2026-03-02"),
            ("02-03-2026,A,-1,expense,B,,,,", "Date", "2026-03-02"),
            (
                "2026-01-01,,-1,expense,B,,,,",
                "Account",
                "Enter an account.",
            ),
            ("2026-01-01,A,,expense,B,,,,", "Amount", "Enter an amount."),
            (
                "2026-01-01,A,\"-1,234.56\",expense,B,,,,",
                "Amount",
                "no thousands",
            ),
            ("2026-01-01,A,-€5.00,expense,B,,,,", "Amount", "no currency"),
            (
                "2026-01-01,A,-1.234,expense,B,,,,",
                "Amount",
                "two decimals",
            ),
            (
                "2026-01-01,A,-9999999999999,expense,B,,,,",
                "Amount",
                "too large",
            ),
            ("2026-01-01,A,-1,,B,,,,", "Type", "Enter a type."),
            ("2026-01-01,A,-1,spending,B,,,,", "Type", "income, expense"),
            (
                "2026-01-01,A,42.10,expense,B,,,,",
                "Amount",
                "An expense is below zero.",
            ),
            ("2026-01-01,A,0,expense,B,,,,", "Amount", "below zero"),
            (
                "2026-01-01,A,-1,income,B,,,,",
                "Amount",
                "Income is above zero.",
            ),
            (
                "2026-01-01,A,-1,refund,B,,,,",
                "Amount",
                "A refund is above zero.",
            ),
            (
                "2026-01-01,A,0,transfer,,,,,T",
                "Amount",
                "A transfer is not zero.",
            ),
            (
                "2026-01-01,A,-1,expense,,,,,",
                "Category",
                "Enter a category.",
            ),
            (
                "2026-01-01,A,1,income,B,,,x,",
                "Tags",
                "Only expenses and refunds",
            ),
            (
                "2026-01-01,A,1,transfer,,,,x,T",
                "Tags",
                "Only expenses and refunds",
            ),
            (
                "2026-01-01,A,1,transfer,,Shop,,,T",
                "Payee",
                "A transfer has no payee.",
            ),
            (
                "2026-01-01,A,1,transfer,,,,,",
                "Group",
                "two rows with the same group",
            ),
            (
                "2026-01-01,A,1,value,B,,,,",
                "Category",
                "A value update has no category.",
            ),
            ("2026-01-01,A,1,value,,P,,,", "Payee", "no payee"),
            ("2026-01-01,A,1,value,,,,,G", "Group", "no group"),
            ("2026-01-01,A,1,fee,,,,,", "Type", "costs or change."),
            (
                "2026-01-01,A,0,interest,,,,,",
                "Amount",
                "A value change is not zero.",
            ),
            ("2026-01-01,A,0,costs,,,,,", "Amount", "not zero"),
            ("2026-01-01,A,0,change,,,,,", "Amount", "not zero"),
            (
                "2026-01-01,A,-5,dividend,,,,,",
                "Amount",
                "A dividend is above zero.",
            ),
            (
                "2026-01-01,A,1,interest,B,,,,",
                "Category",
                "A value change has no category.",
            ),
            (
                "2026-01-01,A,1,dividend,,,,x,",
                "Tags",
                "Only expenses and refunds",
            ),
            (
                "2026-01-01,A,1,change,,,,,G",
                "Group",
                "A value change has no group.",
            ),
        ] {
            let rows = rows(&format!("{row}\n"));
            let found = errors(&rows[0]);
            assert!(
                found
                    .iter()
                    .any(|(c, m)| *c == column && m.contains(message)),
                "{row}: {found:?}"
            );
        }
    }

    #[test]
    fn lengths_follow_the_forms() {
        let long = |n: usize| "x".repeat(n);
        let ok = rows(&format!(
            "2026-01-01,{},-1,expense,{},{},{},{},{}\n",
            long(100),
            long(100),
            long(MAX_PAYEE),
            long(MAX_NOTE),
            long(100),
            long(100)
        ));
        assert!(ok[0].errors.is_empty(), "{:?}", ok[0].errors);
        let wrong = rows(&format!(
            "2026-01-01,{},-1,expense,{},{},{},{},{}\n",
            long(101),
            long(101),
            long(MAX_PAYEE + 1),
            long(MAX_NOTE + 1),
            long(101),
            long(101)
        ));
        let columns: Vec<&str> = errors(&wrong[0]).iter().map(|(c, _)| *c).collect();
        assert_eq!(
            columns,
            ["Account", "Category", "Payee", "Note", "Tags", "Group"]
        );
    }

    #[test]
    fn whole_rubles_and_types_in_any_case() {
        let rows = rows("2026-01-01,Rubles,27000,Income,Salary,,,,\n");
        assert_eq!(rows[0].amount, Amount::parse("27000.00").ok());
        assert_eq!(rows[0].kind, Some(Kind::Income));
    }

    #[test]
    fn tags_are_split_and_repeated_ones_dropped() {
        let rows = rows("2026-01-01,A,-1,expense,B,,,kids; Trip ;;KIDS,\n");
        let tags: Vec<&str> = rows[0].tags.iter().map(|t| t.shown.as_str()).collect();
        assert_eq!(tags, ["kids", "Trip"]);
    }

    fn grouped(body: &str) -> (Vec<Row>, Vec<Unit>) {
        let mut rows = rows(body);
        let units = group(&mut rows);
        (rows, units)
    }

    #[test]
    fn a_split_and_a_single_row() {
        let (rows, units) = grouped(
            "2026-03-04,A,-80.00,expense,Groceries,Lidl,,,S1\n\
             2026-03-05,A,2500,income,Salary,,,,\n\
             2026-03-04,a,-25.00,expense,Household,,detergent,,S1\n",
        );
        assert!(rows.iter().all(|r| r.errors.is_empty()));
        assert_eq!(
            units,
            [Unit::Transaction(vec![0, 2]), Unit::Transaction(vec![1])]
        );
    }

    #[test]
    fn rows_of_a_split_share_account_date_and_payee() {
        for (second, message) in [
            ("2026-03-04,B,-1,expense,X,,,,S", "same account"),
            ("2026-03-05,A,-1,expense,X,,,,S", "same date"),
            ("2026-03-04,A,-1,expense,X,Aldi,,,S", "same payee"),
        ] {
            let (rows, _) = grouped(&format!("2026-03-04,A,-1,expense,X,Lidl,,,S\n{second}\n"));
            for row in &rows {
                assert!(
                    errors(row)
                        .iter()
                        .any(|(c, m)| *c == "Group" && m.contains(message)),
                    "{second}: {:?}",
                    row.errors
                );
            }
        }
        let (rows, _) =
            grouped("2026-03-04,A,-1,expense,X,LIDL,,,S\n2026-03-04,A,-1,expense,X,,,,S\n");
        assert!(rows.iter().all(|r| r.errors.is_empty()));
        let (rows, _) = grouped(&"2026-03-04,A,-1,expense,X,,,,S\n".repeat(MAX_GROUP + 1));
        assert!(
            errors(&rows[0])
                .iter()
                .any(|(_, m)| m.contains("at most 100 lines"))
        );
    }

    #[test]
    fn transfers_need_exactly_two_rows() {
        let (rows, units) =
            grouped("2026-03-09,A,-300,transfer,,,,,T7\n2026-03-10,R,27000,transfer,,,,,T7\n");
        assert!(rows.iter().all(|r| r.errors.is_empty()));
        assert_eq!(units, [Unit::Transfer([0, 1])]);

        for (body, message) in [
            ("2026-03-09,A,-300,transfer,,,,,T\n", "needs two rows"),
            (
                "2026-03-09,A,-3,transfer,,,,,T\n2026-03-09,B,3,transfer,,,,,T\n2026-03-09,C,3,transfer,,,,,T\n",
                "3 rows have this group",
            ),
            (
                "2026-03-09,A,-3,transfer,,,,,T\n2026-03-09,A,-3,expense,X,,,,T\n",
                "not both",
            ),
        ] {
            let (rows, units) = grouped(body);
            assert!(units.is_empty(), "{body}");
            for row in &rows {
                assert!(
                    errors(row)
                        .iter()
                        .any(|(c, m)| *c == "Group" && m.contains(message)),
                    "{body}: {:?}",
                    row.errors
                );
            }
        }
    }

    #[test]
    fn value_changes_with_payee_and_note() {
        let rows = rows(
            "2026-12-31,Savings,12.34,interest,,ABN AMRO,,,
             2026-12-31,Brokerage,40,DIVIDEND,,Broker,Q4,,
             2026-12-31,Brokerage,-2.50,Costs,,,,,
             2026-12-31,Brokerage,-310,change,,,,,
             2026-12-31,Mortgage,-310.25,interest,,,,,
             2026-12-31,Brokerage,10800,value,,,Statement of March,,
",
        );
        for row in &rows {
            assert!(row.errors.is_empty(), "{}: {:?}", row.line, row.errors);
        }
        let kinds: Vec<Option<Kind>> = rows.iter().map(|r| r.kind).collect();
        use Kind::*;
        let expected = [Interest, Dividend, Costs, Change, Interest, Value].map(Some);
        assert_eq!(kinds, expected);
        assert_eq!(rows[0].payee.as_deref(), Some("ABN AMRO"));
        assert_eq!(rows[1].note.as_deref(), Some("Q4"));
        assert_eq!(rows[5].note.as_deref(), Some("Statement of March"));
        let reasons: Vec<Option<Reason>> = rows.iter().map(|r| r.kind?.reason()).collect();
        let expected = [
            Some(Reason::Interest),
            Some(Reason::Dividend),
            Some(Reason::Costs),
            Some(Reason::Market),
            Some(Reason::Interest),
            None,
        ];
        assert_eq!(reasons, expected);
    }

    #[test]
    fn value_changes_are_units_of_their_own() {
        let (_, units) = grouped(
            "2026-12-31,Savings,12.34,interest,,,,,
2026-12-31,Savings,13,value,,,,,
",
        );
        assert_eq!(units, [Unit::Change(0), Unit::Value(1)]);
        // Even with a group, which is an error.
        let (rows, units) = grouped(
            "2026-12-31,Savings,1,costs,,,,,G
",
        );
        assert_eq!(units, [Unit::Change(0)]);
        assert_eq!(rows[0].errors.len(), 1);
    }

    #[test]
    fn value_rows_are_units_of_their_own() {
        let (_, units) = grouped("2026-03-31,Brokerage,10800,value,,,,,\n");
        assert_eq!(units, [Unit::Value(0)]);
    }
}
