//! The configuration file: the categories, groups, accounts and keywords of a household as one
//! CSV file. Loading reads and checks the whole file, plans what it creates and changes, and
//! applies the plan in one transaction.

use std::collections::HashMap;

use axum::Extension;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::accounts::{self, AccountType, NewAccount};
use crate::auth::User;
use crate::bank_number;
use crate::categories::{self, CategoryType};
use crate::category_groups;
use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::import::file::{Lines, blank, describe};
use crate::interest::{self, InterestFrom, Percentages};
use crate::keywords::{self, Keywords, Owner};
use crate::money::{Amount, Currency};
use crate::text::{self, Name};

const MAX_FILE: usize = 1024 * 1024;

/// The columns of the file, in the order in which it is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Type,
    Name,
    Group,
    Keywords,
    Currency,
    OpeningBalance,
    OpeningDate,
    Number,
    Repayments,
    Interest,
}

impl Column {
    const ALL: [Self; 10] = [
        Self::Type,
        Self::Name,
        Self::Group,
        Self::Keywords,
        Self::Currency,
        Self::OpeningBalance,
        Self::OpeningDate,
        Self::Number,
        Self::Repayments,
        Self::Interest,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Type => "Type",
            Self::Name => "Name",
            Self::Group => "Group",
            Self::Keywords => "Keywords",
            Self::Currency => "Currency",
            Self::OpeningBalance => "Opening balance",
            Self::OpeningDate => "Opening date",
            Self::Number => "Number",
            Self::Repayments => "Repayments",
            Self::Interest => "Interest",
        }
    }
}

/// What a line describes, as the column Type writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Category(CategoryType),
    Account(AccountType),
}

impl Kind {
    const ALL: [Self; 4] = [
        Self::Category(CategoryType::Expense),
        Self::Category(CategoryType::Income),
        Self::Account(AccountType::OnBudget),
        Self::Account(AccountType::Tracking),
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Category(CategoryType::Expense) => "expense",
            Self::Category(CategoryType::Income) => "income",
            Self::Account(AccountType::OnBudget) => "account",
            Self::Account(AccountType::Tracking) => "tracking",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let text = text.to_lowercase();
        Self::ALL.into_iter().find(|kind| kind.name() == text)
    }

    /// For messages.
    fn what(self) -> &'static str {
        match self {
            Self::Category(CategoryType::Expense) => "expense category",
            Self::Category(CategoryType::Income) => "income category",
            Self::Account(_) => "account",
        }
    }
}

/// A category as it is in the app.
#[derive(Debug, sqlx::FromRow)]
struct Category {
    id: i64,
    r#type: CategoryType,
    name: String,
    name_key: String,
    archived: bool,
    group_name: Option<String>,
    group_key: Option<String>,
    #[sqlx(try_from = "String")]
    keywords: Keywords,
}

/// An account as it is in the app.
#[derive(Debug, sqlx::FromRow)]
struct Account {
    id: i64,
    r#type: AccountType,
    name: String,
    name_key: String,
    archived: bool,
    currency: Currency,
    opening_balance: Amount,
    opening_date: Day,
    bank_number: Option<String>,
    repayments: bool,
    #[sqlx(try_from = "String")]
    interest: Percentages,
    #[sqlx(try_from = "String")]
    keywords: Keywords,
}

/// Everything that the file can describe, as it is in the app.
#[derive(Debug, Default)]
struct Current {
    /// Keys of the names of the groups.
    groups: Vec<String>,
    /// Expense categories in the order of the Settings page, then income categories.
    categories: Vec<Category>,
    /// By name.
    accounts: Vec<Account>,
}

impl Current {
    async fn load(conn: &mut SqliteConnection) -> sqlx::Result<Self> {
        let groups = sqlx::query_scalar("SELECT name_key FROM category_groups")
            .fetch_all(&mut *conn)
            .await?;
        let categories = sqlx::query_as(concat!(
            "SELECT c.id, c.type, c.name, c.name_key, c.archived,
                 g.name AS group_name, g.name_key AS group_key, ",
            keywords::of_category!(),
            " AS keywords
             FROM categories c LEFT JOIN category_groups g ON g.id = c.group_id
             ORDER BY c.type = 'income', g.position NULLS LAST, c.position, c.name_key"
        ))
        .fetch_all(&mut *conn)
        .await?;
        let accounts = sqlx::query_as(concat!(
            "SELECT a.id, a.type, a.name, a.name_key, a.archived, a.currency, a.bank_number, a.repayments,
                 o.amount AS opening_balance, o.date AS opening_date, ",
            interest::of_account!(),
            " AS interest, ",
            keywords::of_account!(),
            " AS keywords
             FROM accounts a
             JOIN transactions o ON o.account_id = a.id
             JOIN transaction_lines l ON l.transaction_id = o.id AND l.kind = 'opening'
             ORDER BY a.name_key"
        ))
        .fetch_all(&mut *conn)
        .await?;
        Ok(Self {
            groups,
            categories,
            accounts,
        })
    }
}

/// The configuration file.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigurationCsv {
    /// A CSV file with the columns Type, Name, Group, Keywords, Currency, Opening balance,
    /// Opening date, Number, Repayments and Interest: one line for each category and account that is
    /// not archived.
    content: String,
}

/// The categories, groups, accounts and keywords as a CSV file, without archived ones. Expense
/// categories come first in the order of the Settings page, then income categories, then
/// accounts.
#[utoipa::path(
    get, path = "/configuration/csv", tag = "configuration",
    responses((status = 200, body = ConfigurationCsv), (status = "default", body = ErrorBody))
)]
pub async fn save_configuration(State(db): State<Db>) -> ApiResult<axum::Json<ConfigurationCsv>> {
    // One transaction, so that all queries see the same data.
    let mut tx = db.reader().begin().await?;
    let current = Current::load(&mut tx).await?;
    let content = write(&current).map_err(ApiError::Internal)?;
    Ok(axum::Json(ConfigurationCsv { content }))
}

fn write(current: &Current) -> anyhow::Result<String> {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    writer.write_record(Column::ALL.map(Column::name))?;
    for category in current.categories.iter().filter(|c| !c.archived) {
        writer.write_record([
            Kind::Category(category.r#type).name(),
            &category.name,
            category.group_name.as_deref().unwrap_or(""),
            &category.keywords.0.join("; "),
            "",
            "",
            "",
            "",
            "",
            "",
        ])?;
    }
    for account in current.accounts.iter().filter(|a| !a.archived) {
        // Percentages kept while regular repayments are off are not written: loading refuses them.
        let interest: Vec<String> = match account.repayments {
            true => account.interest.0.iter().map(|p| p.to_string()).collect(),
            false => vec![],
        };
        writer.write_record([
            Kind::Account(account.r#type).name(),
            &account.name,
            "",
            &account.keywords.0.join("; "),
            account.currency.code(),
            &account.opening_balance.to_string(),
            account.opening_date.as_str(),
            account.bank_number.as_deref().unwrap_or(""),
            if account.repayments { "yes" } else { "" },
            &interest.join("; "),
        ])?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    Ok(String::from_utf8(bytes)?)
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigurationFile {
    content: String,
    /// Create and change what the file says, when it has no errors. Otherwise only check it.
    apply: bool,
}

/// An error at a line of the configuration file.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LineError {
    /// Counted from 1.
    line: u64,
    /// The name of the column. None for the line or the file as a whole.
    column: Option<String>,
    message: String,
}

impl LineError {
    fn new(line: u64, message: impl Into<String>) -> Self {
        Self {
            line,
            column: None,
            message: message.into(),
        }
    }

    fn at(line: u64, column: Column, message: impl Into<String>) -> Self {
        Self {
            column: Some(column.name().into()),
            ..Self::new(line, message)
        }
    }
}

/// How many of each the file creates.
#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    groups: usize,
    categories: usize,
    accounts: usize,
}

/// What loading the file does, or would do.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigurationLoad {
    /// Nothing changes while the file has errors. Then nothing is counted either.
    errors: Vec<LineError>,
    created: Created,
    /// Existing categories and accounts that the file changes.
    changed: usize,
    /// Whether the file was loaded.
    applied: bool,
}

/// Checks a configuration file, and loads it when asked and it has no errors. Loading creates
/// what the app does not have, and leaves alone what the file does not name.
#[utoipa::path(
    post, path = "/configuration/csv", tag = "configuration", request_body = ConfigurationFile,
    responses((status = 200, body = ConfigurationLoad), (status = "default", body = ErrorBody))
)]
pub async fn load_configuration(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<ConfigurationFile>,
) -> ApiResult<axum::Json<ConfigurationLoad>> {
    let mut tx = db.write().await?;
    let current = Current::load(&mut tx).await?;
    let plan = match read(&input.content, &current) {
        Ok(rows) => plan(rows, &current),
        Err(errors) => {
            return Ok(axum::Json(ConfigurationLoad {
                errors,
                created: Created::default(),
                changed: 0,
                applied: false,
            }));
        }
    };
    let (created, changed) = plan.counts();
    if input.apply {
        plan.apply(&mut tx, user.id).await?;
        tx.commit().await?;
    }
    Ok(axum::Json(ConfigurationLoad {
        errors: Vec::new(),
        created,
        changed,
        applied: input.apply,
    }))
}

/// A line of the file without errors. The outer `Option` of a value is `None` when the file does
/// not have its column.
#[derive(Debug)]
struct Row {
    item: Item,
    keywords: Option<Vec<Name>>,
}

#[derive(Debug)]
enum Item {
    Category {
        /// None for a new one.
        id: Option<i64>,
        r#type: CategoryType,
        name: Name,
        group: Option<Option<Name>>,
    },
    Account {
        id: i64,
        /// As it is shown.
        number: Option<Option<String>>,
        repayments: Option<bool>,
        interest: Option<Percentages>,
    },
    NewAccount(NewAccount),
}

/// The columns by their place in the first line. A place without a name has none.
fn columns(header: &csv::StringRecord) -> Result<Vec<Option<Column>>, String> {
    let mut columns = Vec::new();
    for name in header.iter().map(str::trim) {
        if name.is_empty() {
            columns.push(None);
            continue;
        }
        let column = Column::ALL
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                format!(
                    "The column \u{201c}{name}\u{201d} is unknown. The columns are Type, Name, \
                     Group, Keywords, Currency, Opening balance, Opening date, \
                     Number, Repayments and Interest."
                )
            })?;
        if columns.contains(&Some(column)) {
            return Err(format!("The column {} is named twice.", column.name()));
        }
        columns.push(Some(column));
    }
    for column in [Column::Type, Column::Name] {
        if !columns.contains(&Some(column)) {
            return Err(format!("The file needs the column {}.", column.name()));
        }
    }
    Ok(columns)
}

/// Reads the file and checks every line against the app.
fn read(content: &str, current: &Current) -> Result<Vec<Row>, Vec<LineError>> {
    let whole = |message: String| vec![LineError::new(1, message)];
    if content.len() > MAX_FILE {
        return Err(whole("A configuration file has at most 1 MB.".into()));
    }
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(content.as_bytes());
    let mut lines = Lines::new(content);
    let mut header: Option<Vec<Option<Column>>> = None;
    let mut check = Check {
        current,
        errors: Vec::new(),
        seen: HashMap::new(),
        numbers: Vec::new(),
        named: Vec::new(),
    };
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|error| whole(describe(error)))?;
        if blank(&record) {
            continue;
        }
        let line = record.position().map_or(0, |p| lines.at(p.byte()));
        match &header {
            None => {
                let named = columns(&record).map_err(|m| vec![LineError::new(line, m)])?;
                header = Some(named);
            }
            Some(columns) => rows.extend(check.row(&Cells {
                line,
                columns,
                record: &record,
            })),
        }
    }
    if header.is_none() {
        return Err(whole("The file is empty.".into()));
    }
    check.numbers();
    if check.errors.is_empty() {
        Ok(rows)
    } else {
        check.errors.sort_by_key(|error| error.line);
        Err(check.errors)
    }
}

/// The cells of one line.
struct Cells<'a> {
    line: u64,
    columns: &'a [Option<Column>],
    record: &'a csv::StringRecord,
}

impl Cells<'_> {
    /// None when the file does not have the column.
    fn get(&self, column: Column) -> Option<&str> {
        let at = self.columns.iter().position(|c| *c == Some(column))?;
        Some(self.record.get(at).unwrap_or("").trim())
    }

    fn filled(&self, column: Column) -> Option<&str> {
        self.get(column).filter(|text| !text.is_empty())
    }

    /// Whether a cell is filled under no name of a column.
    fn beyond(&self) -> bool {
        self.record.iter().enumerate().any(|(at, text)| {
            !text.trim().is_empty() && self.columns.get(at).copied().flatten().is_none()
        })
    }
}

/// A number that the file gives to an account.
struct Given {
    line: u64,
    number: String,
    account: String,
}

/// The check of the lines, one after the other.
struct Check<'a> {
    current: &'a Current,
    errors: Vec<LineError>,
    /// Lines by the type of a category, or none for an account, and the key of the name.
    seen: HashMap<(Option<CategoryType>, String), u64>,
    numbers: Vec<Given>,
    /// Accounts whose number the file decides.
    named: Vec<i64>,
}

/// The message of an error of a value.
fn message(error: ApiError) -> String {
    match error {
        ApiError::Invalid { message, .. } => message,
        other => format!("{other:?}"),
    }
}

/// A message such as "the amount is too large" as a sentence.
fn sentence(message: &str) -> String {
    let (first, rest) = message.split_at(1);
    format!("{}{rest}.", first.to_uppercase())
}

impl Check<'_> {
    fn error(&mut self, cells: &Cells, column: Column, message: impl Into<String>) {
        self.errors.push(LineError::at(cells.line, column, message));
    }

    /// The line as understood, or none when it has errors.
    fn row(&mut self, cells: &Cells) -> Option<Row> {
        let before = self.errors.len();
        if cells.beyond() {
            self.errors.push(LineError::new(
                cells.line,
                "This line has more values than the first line names columns. Write a value with \
                 a comma between double quotes.",
            ));
            return None;
        }
        let Some(kind) = Kind::parse(cells.get(Column::Type).unwrap_or("")) else {
            self.error(
                cells,
                Column::Type,
                "Write the type as expense, income, account or tracking.",
            );
            return None;
        };
        let what = kind.what();
        let name = match cells.filled(Column::Name) {
            Some(text) => text::name(text).map_err(message),
            None => Err(format!("Write the name of the {what}.")),
        };
        let name = match name {
            Ok(name) => name,
            Err(message) => {
                self.error(cells, Column::Name, message);
                return None;
            }
        };
        let place = match kind {
            Kind::Category(r#type) => (Some(r#type), name.key.clone()),
            Kind::Account(_) => (None, name.key.clone()),
        };
        if let Some(earlier) = self.seen.get(&place) {
            let message = format!("This {what} is on line {earlier} already.");
            self.error(cells, Column::Name, message);
            return None;
        }
        self.seen.insert(place, cells.line);

        let item = match kind {
            Kind::Category(r#type) => self.category(cells, r#type, name),
            Kind::Account(r#type) => self.account(cells, r#type, name),
        };
        let keywords = cells.get(Column::Keywords).map(|text| {
            let texts = text.split(';').filter(|t| !t.trim().is_empty());
            let short = match kind {
                Kind::Category(_) => "category",
                Kind::Account(_) => "account",
            };
            keywords::clean_list(texts, short)
        });
        let keywords = keywords.transpose().unwrap_or_else(|message| {
            self.error(cells, Column::Keywords, message);
            None
        });
        (self.errors.len() == before)
            .then_some(item)
            .flatten()
            .map(|item| Row { item, keywords })
    }

    fn category(&mut self, cells: &Cells, r#type: CategoryType, name: Name) -> Option<Item> {
        for (column, what) in [
            (Column::Currency, "a currency"),
            (Column::OpeningBalance, "an opening balance"),
            (Column::OpeningDate, "an opening date"),
            (Column::Number, "a number"),
            (Column::Repayments, "repayments"),
            (Column::Interest, "interest"),
        ] {
            if cells.filled(column).is_some() {
                self.error(cells, column, format!("Only accounts have {what}."));
            }
        }
        let group = match cells.filled(Column::Group) {
            Some(_) if r#type == CategoryType::Income => {
                self.no_group(cells);
                return None;
            }
            Some(text) => match text::name(text) {
                Ok(group) => Some(group),
                Err(error) => {
                    self.error(cells, Column::Group, message(error));
                    return None;
                }
            },
            None => None,
        };
        let existing = self
            .current
            .categories
            .iter()
            .find(|c| c.r#type == r#type && c.name_key == name.key);
        Some(Item::Category {
            id: existing.map(|c| c.id),
            r#type,
            name,
            group: cells.get(Column::Group).map(|_| group),
        })
    }

    fn no_group(&mut self, cells: &Cells) {
        self.error(
            cells,
            Column::Group,
            "Only expense categories have a group.",
        );
    }

    fn account(&mut self, cells: &Cells, r#type: AccountType, name: Name) -> Option<Item> {
        if cells.filled(Column::Group).is_some() {
            self.no_group(cells);
        }
        let existing = self
            .current
            .accounts
            .iter()
            .find(|a| a.name_key == name.key);
        let new = existing.is_none();
        // Filled cells are checked for an existing account too, although they change nothing.
        let currency = self.value(cells, Column::Currency, new, "a currency", |text| {
            Currency::from_code(&text.to_uppercase())
                .ok_or_else(|| "Write the currency as EUR, USD or RUB.".into())
        });
        let opening_balance = self.value(
            cells,
            Column::OpeningBalance,
            new,
            "an opening balance",
            |text| Amount::parse(text).map_err(sentence),
        );
        let opening_date = self.value(cells, Column::OpeningDate, new, "an opening date", |text| {
            Day::parse(text).ok_or_else(|| "Write the date as 2026-03-02.".into())
        });
        let number = cells
            .get(Column::Number)
            .map(bank_number::normalise)
            .transpose();
        let number = match number {
            Ok(number) => number,
            Err(message) => {
                self.error(cells, Column::Number, message);
                None
            }
        };
        if let Some(account) = existing
            && cells.get(Column::Number).is_some()
        {
            self.named.push(account.id);
        }
        if let Some(Some(number)) = &number {
            self.numbers.push(Given {
                line: cells.line,
                number: number.clone(),
                account: name.shown.clone(),
            });
        }
        let on_budget = existing.is_some_and(|a| a.r#type == AccountType::OnBudget);
        let repayments = self.repayments(cells, r#type, on_budget);
        let regular = r#type == AccountType::Tracking
            && repayments.unwrap_or(existing.is_some_and(|a| a.repayments));
        let interest = self.interest(cells, regular);
        if let Some(account) = existing {
            return Some(Item::Account {
                id: account.id,
                number,
                repayments,
                interest,
            });
        }
        Some(Item::NewAccount(NewAccount {
            name: name.shown,
            currency: currency?,
            r#type,
            opening_balance: opening_balance?,
            opening_date: opening_date?,
            bank_number: number.flatten(),
            repayments: repayments.unwrap_or(false),
            interest: interest.unwrap_or_default().0,
        }))
    }

    /// The interest percentages of the line, or none without the column or with an error. An
    /// account without regular repayments keeps what it has, because saving leaves it out.
    fn interest(&mut self, cells: &Cells, regular: bool) -> Option<Percentages> {
        let text = cells.get(Column::Interest)?;
        if !regular {
            if !text.is_empty() {
                self.error(
                    cells,
                    Column::Interest,
                    "Only tracking accounts with repayments have interest.",
                );
            }
            return None;
        }
        let list: Result<Vec<_>, _> = text
            .split(';')
            .filter(|t| !t.trim().is_empty())
            .map(InterestFrom::parse)
            .collect();
        list.map_err(Into::into)
            .and_then(interest::clean)
            .map_err(|message: String| self.error(cells, Column::Interest, message))
            .ok()
    }

    /// Whether the line turns regular repayments on, or none without the column or with an error.
    /// `on_budget` says that the app has the account as an on-budget one, which the file cannot
    /// change.
    fn repayments(&mut self, cells: &Cells, r#type: AccountType, on_budget: bool) -> Option<bool> {
        let text = cells.get(Column::Repayments)?;
        if text.is_empty() {
            return Some(false);
        }
        let problem = if !text.eq_ignore_ascii_case("yes") {
            "Write yes, or leave it empty."
        } else if r#type == AccountType::OnBudget {
            "Only tracking accounts have repayments."
        } else if on_budget {
            "This account is on-budget in the app, and only tracking accounts have repayments."
        } else {
            return Some(true);
        };
        self.error(cells, Column::Repayments, problem);
        None
    }

    /// The value of a filled cell. An empty one is an error when the value is needed.
    fn value<T>(
        &mut self,
        cells: &Cells,
        column: Column,
        needed: bool,
        what: &str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> Option<T> {
        let result = match cells.filled(column) {
            Some(text) => parse(text),
            None if needed => Err(format!("A new account needs {what}.")),
            None => return None,
        };
        result
            .map_err(|message| self.error(cells, column, message))
            .ok()
    }

    /// Checks that no two accounts have the same number after the load: the numbers that the
    /// file gives, and those of the accounts whose number it does not decide.
    fn numbers(&mut self) {
        let mut holders: HashMap<String, String> = self
            .current
            .accounts
            .iter()
            .filter(|a| !self.named.contains(&a.id))
            .filter_map(|a| {
                let number = a.bank_number.as_deref()?;
                Some((bank_number::key(number), a.name.clone()))
            })
            .collect();
        for given in std::mem::take(&mut self.numbers) {
            let key = bank_number::key(&given.number);
            if let Some(holder) = holders.get(&key) {
                let message = format!("The account \u{201c}{holder}\u{201d} has this number.");
                self.errors
                    .push(LineError::at(given.line, Column::Number, message));
            } else {
                holders.insert(key, given.account);
            }
        }
    }
}

/// What a load does, in the order of the file. Lines that change nothing are not in it.
#[derive(Debug, Default)]
struct Plan {
    groups: Vec<Name>,
    categories: Vec<CategoryStep>,
    accounts: Vec<AccountStep>,
}

/// Groups are named by their key, as new ones have no id yet.
#[derive(Debug)]
enum CategoryStep {
    Create {
        r#type: CategoryType,
        name: Name,
        group: Option<String>,
        keywords: Vec<Name>,
    },
    /// Only what changes is set.
    Change {
        id: i64,
        group: Option<Option<String>>,
        keywords: Option<Vec<Name>>,
    },
}

#[derive(Debug)]
enum AccountStep {
    Create {
        account: NewAccount,
        keywords: Vec<Name>,
    },
    /// Only what changes is set.
    Change {
        id: i64,
        number: Option<Option<String>>,
        repayments: Option<bool>,
        interest: Option<Percentages>,
        keywords: Option<Vec<Name>>,
    },
}

fn plan(rows: Vec<Row>, current: &Current) -> Plan {
    let mut plan = Plan::default();
    // The keywords when they differ from those of the app.
    let other = |new: Option<Vec<Name>>, old: &Keywords| {
        new.filter(|new| !new.iter().map(|k| &k.shown).eq(&old.0))
    };
    for Row { item, keywords } in rows {
        match item {
            Item::Category {
                id,
                r#type,
                name,
                group,
            } => {
                if let Some(Some(group)) = &group
                    && !current.groups.contains(&group.key)
                    && !plan.groups.iter().any(|g| g.key == group.key)
                {
                    plan.groups.push(group.clone());
                }
                let group = group.map(|group| group.map(|g| g.key));
                let existing = current.categories.iter().find(|c| Some(c.id) == id);
                let Some(category) = existing else {
                    plan.categories.push(CategoryStep::Create {
                        r#type,
                        name,
                        group: group.flatten(),
                        keywords: keywords.unwrap_or_default(),
                    });
                    continue;
                };
                let group = group.filter(|group| *group != category.group_key);
                let keywords = other(keywords, &category.keywords);
                if group.is_some() || keywords.is_some() {
                    plan.categories.push(CategoryStep::Change {
                        id: category.id,
                        group,
                        keywords,
                    });
                }
            }
            Item::Account {
                id,
                number,
                repayments,
                interest,
            } => {
                let Some(account) = current.accounts.iter().find(|a| a.id == id) else {
                    continue;
                };
                let number = number.filter(|number| *number != account.bank_number);
                let repayments = repayments.filter(|on| *on != account.repayments);
                let interest = interest.filter(|list| *list != account.interest);
                let keywords = other(keywords, &account.keywords);
                if number.is_some()
                    || repayments.is_some()
                    || interest.is_some()
                    || keywords.is_some()
                {
                    plan.accounts.push(AccountStep::Change {
                        id,
                        number,
                        repayments,
                        interest,
                        keywords,
                    });
                }
            }
            Item::NewAccount(account) => plan.accounts.push(AccountStep::Create {
                account,
                keywords: keywords.unwrap_or_default(),
            }),
        }
    }
    plan
}

impl Plan {
    /// What is created, and how many categories and accounts are changed.
    fn counts(&self) -> (Created, usize) {
        let new_categories = self
            .categories
            .iter()
            .filter(|step| matches!(step, CategoryStep::Create { .. }))
            .count();
        let new_accounts = self
            .accounts
            .iter()
            .filter(|step| matches!(step, AccountStep::Create { .. }))
            .count();
        let created = Created {
            groups: self.groups.len(),
            categories: new_categories,
            accounts: new_accounts,
        };
        let steps = self.categories.len() + self.accounts.len();
        (created, steps - new_categories - new_accounts)
    }

    async fn apply(self, conn: &mut SqliteConnection, user: i64) -> ApiResult<()> {
        for group in self.groups {
            category_groups::insert(conn, group).await?;
        }
        let groups: HashMap<String, i64> =
            sqlx::query_as("SELECT name_key, id FROM category_groups")
                .fetch_all(&mut *conn)
                .await?
                .into_iter()
                .collect();
        let id_of = |group: Option<String>| group.and_then(|key| groups.get(&key).copied());
        for step in self.categories {
            match step {
                CategoryStep::Create {
                    r#type,
                    name,
                    group,
                    keywords,
                } => {
                    let id = categories::insert(conn, r#type, name, id_of(group), None).await?;
                    keywords::replace(conn, Owner::Category(id), &keywords).await?;
                }
                CategoryStep::Change {
                    id,
                    group,
                    keywords,
                } => {
                    if let Some(group) = group {
                        category_groups::place(conn, id, id_of(group), None).await?;
                    }
                    if let Some(keywords) = keywords {
                        keywords::replace(conn, Owner::Category(id), &keywords).await?;
                    }
                    sqlx::query("UPDATE categories SET version = version + 1 WHERE id = ?")
                        .bind(id)
                        .execute(&mut *conn)
                        .await?;
                }
            }
        }
        // Accounts give up their numbers first, so that they can swap them.
        for step in &self.accounts {
            if let AccountStep::Change {
                id,
                number: Some(_),
                ..
            } = step
            {
                accounts::set_bank_number(conn, *id, "").await?;
            }
        }
        for step in self.accounts {
            match step {
                AccountStep::Create { account, keywords } => {
                    let id = accounts::insert(conn, user, &account).await?;
                    keywords::replace(conn, Owner::Account(id), &keywords).await?;
                }
                AccountStep::Change {
                    id,
                    number,
                    repayments,
                    interest,
                    keywords,
                } => {
                    if let Some(Some(number)) = number {
                        accounts::set_bank_number(conn, id, &number).await?;
                    }
                    if let Some(repayments) = repayments {
                        sqlx::query("UPDATE accounts SET repayments = ? WHERE id = ?")
                            .bind(repayments)
                            .bind(id)
                            .execute(&mut *conn)
                            .await?;
                    }
                    if let Some(interest) = interest {
                        interest::replace(conn, id, &interest).await?;
                    }
                    if let Some(keywords) = keywords {
                        keywords::replace(conn, Owner::Account(id), &keywords).await?;
                    }
                    sqlx::query("UPDATE accounts SET version = version + 1 WHERE id = ?")
                        .bind(id)
                        .execute(&mut *conn)
                        .await?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn category(id: i64, r#type: CategoryType, name: &str) -> Category {
        Category {
            id,
            r#type,
            name: name.into(),
            name_key: name.to_lowercase(),
            archived: false,
            group_name: None,
            group_key: None,
            keywords: Keywords::default(),
        }
    }

    fn account(id: i64, name: &str, number: Option<&str>) -> Account {
        Account {
            id,
            r#type: AccountType::OnBudget,
            name: name.into(),
            name_key: name.to_lowercase(),
            archived: false,
            currency: Currency::Eur,
            opening_balance: Amount::ZERO,
            opening_date: Day::parse("2026-01-01").unwrap(),
            bank_number: number.map(Into::into),
            repayments: false,
            interest: Percentages::default(),
            keywords: Keywords::default(),
        }
    }

    /// An app with the expense category "Groceries", the income category "Salary", and the
    /// accounts "Joint EUR" and "Savings" with numbers.
    fn app() -> Current {
        Current {
            groups: vec!["home".into()],
            categories: vec![
                category(1, CategoryType::Expense, "Groceries"),
                category(2, CategoryType::Income, "Salary"),
            ],
            accounts: vec![
                account(1, "Joint EUR", Some("NL91ABNA0417164300")),
                account(2, "Savings", Some("123456789")),
            ],
        }
    }

    const HEADER: &str = "Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number,Repayments,Interest\n";

    fn rows(content: &str, current: &Current) -> Vec<Row> {
        read(content, current).unwrap_or_else(|errors| panic!("{errors:?}"))
    }

    /// The errors as "line column: message".
    fn errors(content: &str, current: &Current) -> Vec<String> {
        read(content, current)
            .expect_err("the file has errors")
            .into_iter()
            .map(|e| match e.column {
                Some(column) => format!("{} {column}: {}", e.line, e.message),
                None => format!("{}: {}", e.line, e.message),
            })
            .collect()
    }

    fn shown(keywords: &Option<Vec<Name>>) -> Vec<&str> {
        let list = keywords.as_ref().expect("the file has the column Keywords");
        list.iter().map(|k| k.shown.as_str()).collect()
    }

    #[test]
    fn a_category_and_an_account() {
        let content = format!(
            "{HEADER}expense,Groceries,Food,ALBERT HEIJN; JUMBO,,,,\n\
             account,Joint EUR,,,EUR,120.00,2024-12-02,NL91 ABNA 0417 1643 00\n"
        );
        let rows = rows(&content, &Current::default());
        assert_eq!(rows.len(), 2);
        let Item::Category {
            id: None,
            r#type: CategoryType::Expense,
            name,
            group: Some(Some(group)),
        } = &rows[0].item
        else {
            panic!("{:?}", rows[0]);
        };
        assert_eq!((&*name.shown, &*group.shown), ("Groceries", "Food"));
        assert_eq!(shown(&rows[0].keywords), ["ALBERT HEIJN", "JUMBO"]);
        let Item::NewAccount(account) = &rows[1].item else {
            panic!("{:?}", rows[1]);
        };
        assert_eq!(account.name, "Joint EUR");
        assert_eq!(account.currency, Currency::Eur);
        assert_eq!(account.r#type, AccountType::OnBudget);
        assert_eq!(account.opening_balance.to_string(), "120.00");
        assert_eq!(account.opening_date.as_str(), "2024-12-02");
        assert_eq!(account.bank_number.as_deref(), Some("NL91ABNA0417164300"));
    }

    #[test]
    fn a_file_of_keywords_from_before() {
        let content = "Type,Name,Keywords\nexpense,groceries,LIDL\naccount,Savings,\n";
        let rows = rows(content, &app());
        assert!(matches!(
            &rows[0].item,
            Item::Category {
                id: Some(1),
                group: None,
                ..
            }
        ));
        assert_eq!(shown(&rows[0].keywords), ["LIDL"]);
        assert!(matches!(
            &rows[1].item,
            Item::Account {
                id: 2,
                number: None,
                repayments: None,
                interest: None
            }
        ));
        assert!(shown(&rows[1].keywords).is_empty());
    }

    #[test]
    fn columns_by_name() {
        // In any order and letter case, with the mark of a spreadsheet, columns without a name,
        // and short lines.
        let content = "\u{feff}\n opening DATE ,NAME,currency,type,Opening balance,,\n\
                       2026-01-01,Card,usd,Tracking,-5,,\n,GROCERIES,,Expense\n,,,,,,\n";
        let found = rows(content, &app());
        let Item::NewAccount(card) = &found[0].item else {
            panic!("{:?}", found[0]);
        };
        assert_eq!(card.r#type, AccountType::Tracking);
        assert_eq!(card.currency, Currency::Usd);
        assert!(found[0].keywords.is_none());
        assert!(matches!(found[1].item, Item::Category { id: Some(1), .. }));
        assert_eq!(found.len(), 2);

        for (header, message) in [
            (
                "Type,Name,Nummer",
                "1: The column \u{201c}Nummer\u{201d} is unknown.",
            ),
            ("Type,Name,type", "1: The column Type is named twice."),
            ("Name,Keywords", "1: The file needs the column Type."),
            ("\nType,Keywords", "2: The file needs the column Name."),
            ("", "1: The file is empty."),
        ] {
            let found = errors(&format!("{header}\nexpense,A,B\n"), &app());
            if header.is_empty() {
                assert_eq!(errors("", &app()), [message]);
            } else {
                assert!(
                    found.len() == 1 && found[0].starts_with(message),
                    "{found:?}"
                );
            }
        }
        assert_eq!(
            errors(&"x".repeat(MAX_FILE + 1), &app()),
            ["1: A configuration file has at most 1 MB."]
        );
    }

    #[test]
    fn two_errors() {
        let content = format!(
            "{HEADER}expense,A,,,,,,\nexpense,B,,,,,,\nexpens,C,,,,,,\n\n\n\n\n\
             account,Pounds,,,GBP,0,2026-01-01,\n"
        );
        assert_eq!(
            errors(&content, &app()),
            [
                "4 Type: Write the type as expense, income, account or tracking.",
                "9 Currency: Write the currency as EUR, USD or RUB.",
            ]
        );
    }

    #[test]
    fn a_number_of_another_account() {
        // The domestic number is the same as the IBAN of "Joint EUR".
        let row = "account,Savings,,,,,,417164300\n";
        assert_eq!(
            errors(&format!("{HEADER}{row}"), &app()),
            ["2 Number: The account \u{201c}Joint EUR\u{201d} has this number."]
        );
        // Unless the file takes it away there, before or after.
        let joint = "account,Joint EUR,,,,,,\n";
        assert_eq!(rows(&format!("{HEADER}{row}{joint}"), &app()).len(), 2);
        // Without the column, the file does not decide it, and the account keeps it.
        assert_eq!(rows("Type,Name\naccount,Savings\n", &app()).len(), 1);
        // Two lines with the same number.
        let new = "account,New,,,EUR,0,2026-01-01,0041.71.64.300\n";
        assert_eq!(
            errors(&format!("{HEADER}{joint}{row}{new}"), &app()),
            ["4 Number: The account \u{201c}Savings\u{201d} has this number."]
        );
    }

    #[test]
    fn an_error_in_each_column() {
        let long = "x".repeat(101);
        for (row, expected) in [
            (
                "expense,,,,,,,",
                "Name: Write the name of the expense category.",
            ),
            ("tracking,,,,,,,", "Name: Write the name of the account."),
            (
                &*format!("expense,{long},,,,,,"),
                "Name: The name is too long.",
            ),
            (
                &*format!("expense,A,{long},,,,,"),
                "Group: The name is too long.",
            ),
            (
                "income,Salary,Food,,,,,",
                "Group: Only expense categories have a group.",
            ),
            (
                "account,Savings,Food,,,,,",
                "Group: Only expense categories have a group.",
            ),
            (
                "expense,A,,X; x,,,,",
                "Keywords: The category has the keyword \u{201c}x\u{201d} already.",
            ),
            (
                "account,Savings,,X; x,,,,",
                "Keywords: The account has the keyword \u{201c}x\u{201d} already.",
            ),
            (
                &*format!("expense,A,,{long},,,,"),
                "Keywords: A keyword has at most 100 characters.",
            ),
            (
                "account,N,,,,1,2026-01-01,",
                "Currency: A new account needs a currency.",
            ),
            (
                "account,N,,,EUR,,2026-01-01,",
                "Opening balance: A new account needs an opening balance.",
            ),
            (
                "account,N,,,EUR,1,,",
                "Opening date: A new account needs an opening date.",
            ),
            // Also for an account that exists, where the value would change nothing.
            (
                "account,Savings,,,,1.234,,",
                "Opening balance: An amount has at most two decimals.",
            ),
            (
                "account,Savings,,,,\"1,5\",,",
                "Opening balance: An amount must look like 1234.56.",
            ),
            (
                "account,Savings,,,,,02-03-2026,",
                "Opening date: Write the date as 2026-03-02.",
            ),
            (
                "account,Savings,,,,,,1/2",
                "Number: A number has only letters and digits.",
            ),
            (
                "expense,A,,,EUR,,,",
                "Currency: Only accounts have a currency.",
            ),
            ("income,A,,,,,,1", "Number: Only accounts have a number."),
            (
                "expense,A,,,,,,,yes",
                "Repayments: Only accounts have repayments.",
            ),
            (
                "account,N,,,EUR,1,2026-01-01,,yes",
                "Repayments: Only tracking accounts have repayments.",
            ),
            (
                "tracking,N,,,EUR,1,2026-01-01,,no",
                "Repayments: Write yes, or leave it empty.",
            ),
            (
                "expense,A,,,,,,,,30% 2026-01-01",
                "Interest: Only accounts have interest.",
            ),
            (
                "account,N,,,EUR,1,2026-01-01,,,30% 2026-01-01",
                "Interest: Only tracking accounts with repayments have interest.",
            ),
            (
                "tracking,N,,,EUR,1,2026-01-01,,,30% 2026-01-01",
                "Interest: Only tracking accounts with repayments have interest.",
            ),
            (
                "tracking,N,,,EUR,1,2026-01-01,,yes,30%",
                "Interest: Write each percentage with its date, such as 29.5% 2027-01-01.",
            ),
            (
                "tracking,N,,,EUR,1,2026-01-01,,yes,101% 2026-01-01",
                "Interest: A percentage is from 0 to 100, with at most two decimals.",
            ),
            (
                "tracking,N,,,EUR,1,2026-01-01,,yes,30% 2026-01-01; 31% 2026-01-01",
                "Interest: Two percentages start on 2026-01-01.",
            ),
            // The file cannot change the type of an account that the app has.
            (
                "tracking,Savings,,,,,,,yes",
                "Repayments: This account is on-budget in the app, and only tracking accounts have \
                 repayments.",
            ),
        ] {
            assert_eq!(
                errors(&format!("{HEADER}{row}\n"), &app()),
                [format!("2 {expected}")],
                "{row}"
            );
        }
        let found = errors(&format!("{HEADER}expense,A,,X,,,,,,,Y\n"), &app());
        assert!(
            found[0].starts_with("2: This line has more values"),
            "{found:?}"
        );
        // Every empty cell of a new account.
        assert_eq!(errors("Type,Name\naccount,N\n", &app()).len(), 3);
    }

    #[test]
    fn repeated_lines() {
        let content = "Type,Name\nexpense,Groceries\nincome,Groceries\nexpense,GROCERIES\n\
                       account,Savings\ntracking,savings\nincome,New\nincome,new\n";
        assert_eq!(
            errors(content, &app()),
            [
                "4 Name: This expense category is on line 2 already.",
                "6 Name: This account is on line 5 already.",
                "8 Name: This income category is on line 7 already.",
            ]
        );
    }

    #[test]
    fn only_what_differs_is_planned() {
        let mut current = app();
        current.categories[0].keywords = Keywords(vec!["LIDL".into()]);
        let content = format!(
            "{HEADER}expense,Groceries,,LIDL,,,,\n\
             account,Joint EUR,,,USD,5,2020-01-01,nl91 abna 0417 1643 00\n\
             tracking,Savings,,,,,,\n\
             expense,New,HOME,,,,,\nexpense,Newer,Fun,,,,,\nexpense,Newest,fun,,,,,\n"
        );
        let plan = plan(rows(&content, &current), &current);
        assert_eq!(
            plan.counts(),
            (
                Created {
                    groups: 1,
                    categories: 3,
                    accounts: 0
                },
                1
            )
        );
        assert_eq!(plan.groups[0].shown, "Fun");
    }
}
