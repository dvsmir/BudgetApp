//! Importing transactions from the app's CSV format or from MT940 bank statements: checking
//! a file, importing it as one batch, and undoing an import.

mod change;
mod check;
mod connect;
pub(crate) mod file;
mod mt940;

use std::collections::HashSet;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{QueryBuilder, SqliteConnection};
use utoipa::ToSchema;

pub use self::change::{ChangedCategory, RowChange};
use self::check::{Checked, Named};
use self::file::{Kind, Unit};
use crate::auth::User;
use crate::categories::{self, CategoryType};
use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Json, Path};
use crate::ledger::{self, Reason};
use crate::money::{Amount, Currency};
use crate::tags;

/// Requests with a file may be this large. A file of 10 MB grows with JSON escapes.
pub const MAX_BODY: usize = 16 * 1024 * 1024;

/// A file to check.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportFile {
    pub file_name: String,
    /// The text of the file.
    pub content: String,
    /// Lines of possible duplicates to import anyway.
    #[serde(default)]
    #[schema(required = false)]
    pub include: Vec<u64>,
    /// Categories and tags chosen on the Import page, at most one change per line.
    #[serde(default)]
    #[schema(required = false)]
    pub changes: Vec<RowChange>,
}

/// A checked file to import.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewImport {
    pub file_name: String,
    pub content: String,
    #[serde(default)]
    #[schema(required = false)]
    pub include: Vec<u64>,
    #[serde(default)]
    #[schema(required = false)]
    pub changes: Vec<RowChange>,
    /// From the check the user saw. When the file would now be imported differently, nothing
    /// is imported and the new check is returned.
    pub fingerprint: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CellError {
    /// Name of the column, such as `Amount`.
    pub column: String,
    pub message: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CheckedRow {
    /// Line in the file where the row starts.
    pub line: u64,
    /// Date, Account, Amount, Type, Category, Payee, Note, Tags and Group, as written.
    pub values: Vec<String>,
    pub errors: Vec<CellError>,
    pub account_id: Option<i64>,
    /// Part of a possible duplicate of an existing transaction or transfer.
    pub duplicate: bool,
    /// A possible duplicate that the user chose to import.
    pub included: bool,
    /// Names a category or tag that the import creates.
    pub new_names: bool,
    /// For a value row: the difference recorded as a value update. Zero records nothing.
    pub recorded: Option<Amount>,
    /// The other side of a transfer, which the file does not have. It has the line of the
    /// entry before it.
    pub added: bool,
    /// The file's own values, when a change made them different. `values` has the changes.
    pub original: Option<Vec<String>>,
    /// The payee as rows of the same payee share it: letters only, in lower case. None
    /// without a payee.
    pub payee_key: Option<String>,
    /// Which categories the Import page offers for the row. None when it cannot be changed.
    pub category_choice: Option<CategoryChoice>,
    /// For a value change: whether a dividend fits its amount, which is above zero.
    pub dividend_fits: bool,
    /// The keyword of a category or account that sorted a row of a statement, unless the row
    /// was changed on the Import page.
    pub keyword: Option<String>,
}

/// The categories that a row can get on the Import page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum CategoryChoice {
    /// Money out: an expense category.
    Expense,
    /// Money in: an income category makes it income, an expense category a refund.
    Both,
    /// A transfer that may have a category: an expense category or none.
    Transfer,
    /// A value change of a tracking account: a reason instead of a category. A dividend only
    /// for money in.
    Reason,
}

/// The bank's balance at the end of the latest statement of an account in the file.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BankBalance {
    pub date: Day,
    /// The closing balance of the statement.
    pub balance: Amount,
    /// The account's balance at the end of that date after the import.
    pub app_balance: Amount,
    /// The bank's balance minus the app's. Zero when they match.
    pub difference: Amount,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub account_id: i64,
    pub name: String,
    pub currency: Currency,
    /// Transactions, sides of transfers and value updates that the import adds.
    pub transactions: u32,
    pub income: Amount,
    /// Below zero.
    pub expenses: Amount,
    pub refunds: Amount,
    /// Transfers in and out together.
    pub transfers: Amount,
    pub values: Amount,
    pub balance_now: Amount,
    pub balance_after: Amount,
    /// For an MT940 file.
    pub bank: Option<BankBalance>,
}

/// An account that rows name but that does not exist. The user can create it and check again.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissingAccount {
    /// As first written in the file. For a statement, its number.
    pub name: String,
    pub rows: u32,
    pub first_date: Option<Day>,
    /// For a statement: the bank account number for the new account.
    pub number: Option<String>,
    /// For a statement: the currency of its balances.
    pub currency: Option<Currency>,
    /// For a statement: the opening balance of the earliest statement of the number.
    pub opening_balance: Option<Amount>,
}

/// How the file was read: by its content, not its name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImportFormat {
    /// The app's CSV format.
    #[default]
    Csv,
    /// Bank statements in MT940, as ABN AMRO exports them.
    Mt940,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewCategory {
    pub name: String,
    pub r#type: CategoryType,
}

/// What importing a file would do. Nothing is saved by a check.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportCheck {
    pub file_name: String,
    pub format: ImportFormat,
    pub first_date: Option<Day>,
    pub last_date: Option<Day>,
    pub accounts: Vec<AccountSummary>,
    pub new_categories: Vec<NewCategory>,
    pub new_tags: Vec<String>,
    /// Accounts that the file names but that do not exist. Archived accounts are not missing.
    pub missing_accounts: Vec<MissingAccount>,
    /// Rows with at least one error. The file cannot be imported while there are any.
    pub errors: u32,
    pub duplicates: u32,
    /// Transactions, transfers and value updates that the import adds.
    pub transactions: u32,
    pub rows: Vec<CheckedRow>,
    pub fingerprint: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub id: i64,
    pub transactions: u32,
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    pub id: i64,
    pub file_name: String,
    pub created_by: String,
    /// UTC, such as `2026-12-15T18:46:19Z`.
    pub created_at: String,
    /// Transactions, transfers and value updates of the import that still exist.
    pub transactions: i64,
    /// How many of them were changed after the import.
    pub changed: i64,
}

fn file_name(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 255 {
        return Err(ApiError::invalid(
            "fileName",
            "Give the file a name of at most 255 characters.",
        ));
    }
    Ok(name.to_owned())
}

/// Reads, groups and checks a file. An MT940 file becomes rows of the CSV format first.
async fn run(
    conn: &mut SqliteConnection,
    content: &str,
    include: &[u64],
    changes: &[RowChange],
) -> ApiResult<Checked> {
    let invalid = |message: String| ApiError::invalid("content", message);
    let (mut rows, statements, format) = if mt940::is_mt940(content) {
        let statements = mt940::read(content).map_err(invalid)?;
        let (rows, statements) = connect::connect(conn, &statements).await?;
        (rows, statements, ImportFormat::Mt940)
    } else {
        let rows = file::read(content).map_err(invalid)?;
        (rows, Default::default(), ImportFormat::Csv)
    };
    change::apply(&mut rows, changes)?;
    let units = file::group(&mut rows);
    let include: HashSet<u64> = include.iter().copied().collect();
    let mut checked = check::check(conn, rows, units, &include, statements).await?;
    checked.format = format;
    Ok(checked)
}

fn rows_of(unit: &Unit) -> Vec<usize> {
    match unit {
        Unit::Transaction(rows) => rows.clone(),
        Unit::Transfer(pair) => pair.to_vec(),
        Unit::Value(row) | Unit::Change(row) => vec![*row],
    }
}

/// Which categories a row of a unit can get. A transfer gets one only where a transfer may
/// have a category, which depends on both accounts, and only on a side that the file has.
fn category_choice(checked: &Checked, unit: &Unit, row: usize) -> Option<CategoryChoice> {
    let data = &checked.rows[row];
    match unit {
        Unit::Value(_) => None,
        Unit::Change(_) => Some(CategoryChoice::Reason),
        Unit::Transfer([a, b]) => {
            let (from, to) = (checked.account_of(*a)?, checked.account_of(*b)?);
            let allowed = ledger::transfer_allows_category(
                (from.r#type, from.currency),
                (to.r#type, to.currency),
            );
            (allowed && !data.added).then_some(CategoryChoice::Transfer)
        }
        Unit::Transaction(_) => match data.kind? {
            Kind::Expense => Some(CategoryChoice::Expense),
            Kind::Income | Kind::Refund if data.amount?.is_positive() => Some(CategoryChoice::Both),
            _ => None,
        },
    }
}

/// The answer to a check, with its fingerprint.
fn report(file_name: String, checked: &Checked) -> ImportCheck {
    let mut rows: Vec<CheckedRow> = checked
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| CheckedRow {
            line: row.line,
            values: row.values.to_vec(),
            errors: row
                .errors
                .iter()
                .map(|e| CellError {
                    column: e.column.name().to_owned(),
                    message: e.message.clone(),
                })
                .collect(),
            account_id: checked.account_of(i).map(|a| a.id),
            duplicate: false,
            included: false,
            new_names: matches!(checked.resolved[i].category, Some(Named::New(_)))
                || checked.resolved[i]
                    .tags
                    .iter()
                    .any(|t| matches!(t, Named::New(_))),
            recorded: None,
            added: row.added,
            original: row.original.as_ref().map(|values| values.to_vec()),
            payee_key: row
                .payee
                .as_deref()
                .map(connect::stem)
                .filter(|key| !key.is_empty()),
            category_choice: None,
            dividend_fits: false,
            keyword: row.keyword.clone(),
        })
        .collect();

    let mut accounts: Vec<AccountSummary> = checked
        .accounts
        .iter()
        .map(|a| AccountSummary {
            account_id: a.id,
            name: a.name.clone(),
            currency: a.currency,
            transactions: 0,
            income: Amount::ZERO,
            expenses: Amount::ZERO,
            refunds: Amount::ZERO,
            transfers: Amount::ZERO,
            values: Amount::ZERO,
            balance_now: a.balance,
            balance_after: a.balance,
            bank: None,
        })
        .collect();
    for bank in &checked.banks {
        accounts[bank.account].bank = Some(BankBalance {
            date: bank.date.clone(),
            balance: bank.balance,
            app_balance: bank.app_balance,
            difference: bank.balance.plus(bank.app_balance.negated()),
        });
    }
    let (mut duplicates, mut transactions) = (0, 0);
    for planned in &checked.units {
        let members = rows_of(&planned.unit);
        for row in &members {
            rows[*row].duplicate = planned.duplicate;
            rows[*row].included = planned.included;
            rows[*row].recorded = planned.difference;
            rows[*row].category_choice = category_choice(checked, &planned.unit, *row);
            rows[*row].dividend_fits = matches!(planned.unit, Unit::Change(_))
                && checked.rows[*row].amount.is_some_and(Amount::is_positive);
        }
        if planned.duplicate {
            duplicates += 1;
        }
        if !planned.saved() {
            continue;
        }
        transactions += 1;
        let mut counted = HashSet::new();
        for row in members {
            let (Some(at), Some(kind)) = (checked.resolved[row].account, checked.rows[row].kind)
            else {
                continue;
            };
            let amount = planned
                .difference
                .or(checked.rows[row].amount)
                .unwrap_or(Amount::ZERO);
            let summary = &mut accounts[at];
            if counted.insert(at) {
                summary.transactions += 1;
            }
            let total = match kind {
                Kind::Income => &mut summary.income,
                Kind::Expense => &mut summary.expenses,
                Kind::Refund => &mut summary.refunds,
                Kind::Transfer => &mut summary.transfers,
                Kind::Value | Kind::Interest | Kind::Dividend | Kind::Costs | Kind::Change => {
                    &mut summary.values
                }
            };
            *total = total.plus(amount);
            summary.balance_after = summary.balance_after.plus(amount);
        }
        // Calculated interest changes the value of the account, but is no row and no entry.
        if let Some((row, _, interest)) = check::repayment_interest(checked, &planned.unit)
            && let Some(at) = checked.resolved[row].account
        {
            let summary = &mut accounts[at];
            summary.values = summary.values.plus(interest);
            summary.balance_after = summary.balance_after.plus(interest);
        }
    }

    let dates: Vec<&Day> = checked
        .rows
        .iter()
        .filter_map(|r| r.date.as_ref())
        .collect();
    let mut check = ImportCheck {
        file_name,
        format: checked.format,
        first_date: dates.iter().min().map(|d| (*d).clone()),
        last_date: dates.iter().max().map(|d| (*d).clone()),
        accounts,
        new_categories: checked
            .new_categories
            .iter()
            .map(|(t, n)| NewCategory {
                name: n.shown.clone(),
                r#type: *t,
            })
            .collect(),
        new_tags: checked.new_tags.iter().map(|t| t.shown.clone()).collect(),
        missing_accounts: checked
            .missing_accounts
            .iter()
            .map(|m| MissingAccount {
                name: m.name.clone(),
                rows: m.rows,
                first_date: m.first_date.clone(),
                number: m.number.clone(),
                currency: m.currency,
                opening_balance: m.opening_balance,
            })
            .collect(),
        errors: rows.iter().filter(|r| !r.errors.is_empty()).count() as u32,
        duplicates,
        transactions,
        rows,
        fingerprint: String::new(),
    };
    let json = serde_json::to_vec(&check).expect("a check can be written as JSON");
    check.fingerprint = Sha256::digest(&json)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    check
}

/// Check a file without saving anything.
#[utoipa::path(
    post, path = "/imports/check", tag = "imports", request_body = ImportFile,
    responses((status = 200, body = ImportCheck), (status = "default", body = ErrorBody))
)]
pub async fn check_file(
    State(db): State<Db>,
    Json(input): Json<ImportFile>,
) -> ApiResult<axum::Json<ImportCheck>> {
    let name = file_name(&input.file_name)?;
    // One transaction, so that the check sees one state of the data.
    let mut tx = db.reader().begin().await?;
    let checked = run(&mut tx, &input.content, &input.include, &input.changes).await?;
    Ok(axum::Json(report(name, &checked)))
}

pub enum Imported {
    Done(ImportResult),
    /// Boxed, because a check is much larger than a result.
    Changed(Box<ImportCheck>),
}

impl IntoResponse for Imported {
    fn into_response(self) -> Response {
        match self {
            Self::Done(result) => (StatusCode::CREATED, axum::Json(result)).into_response(),
            Self::Changed(check) => (StatusCode::CONFLICT, axum::Json(check)).into_response(),
        }
    }
}

/// Import a checked file at once. When the data changed since the check, imports nothing and
/// answers 409 with the new check.
#[utoipa::path(
    post, path = "/imports", tag = "imports", request_body = NewImport,
    responses(
        (status = 201, body = ImportResult),
        (status = 409, body = ImportCheck),
        (status = "default", body = ErrorBody)
    )
)]
pub async fn add_import(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<NewImport>,
) -> ApiResult<Imported> {
    let name = file_name(&input.file_name)?;
    let mut tx = db.write().await?;
    let checked = run(&mut tx, &input.content, &input.include, &input.changes).await?;
    let check = report(name.clone(), &checked);
    if check.fingerprint != input.fingerprint {
        return Ok(Imported::Changed(Box::new(check)));
    }
    if checked.has_errors() {
        return Err(ApiError::invalid(
            "content",
            "The file has errors. Correct it and choose it again.",
        ));
    }
    let id = save(&mut tx, user.id, &name, &checked).await?;
    tx.commit().await?;
    Ok(Imported::Done(ImportResult {
        id,
        transactions: check.transactions,
    }))
}

/// A transaction row to insert, with its id chosen in advance.
struct NewEntry {
    id: i64,
    account: i64,
    date: Day,
    amount: Amount,
    payee: Option<String>,
    note: Option<String>,
}

struct NewLine {
    id: i64,
    entry: i64,
    position: i64,
    kind: &'static str,
    amount: Amount,
    category: Option<i64>,
    transfer: Option<i64>,
    note: Option<String>,
    /// Of a value update.
    reason: Option<Reason>,
}

struct NewTransfer {
    id: i64,
    category: Option<i64>,
    note: Option<String>,
}

/// Rows per statement, far below the limit of variables in a statement.
const BATCH: usize = 1000;

/// The next id of a table. Ids of deleted records are not used again.
async fn next_id(conn: &mut SqliteConnection, table: &str) -> sqlx::Result<i64> {
    let sql = format!(
        "SELECT max(coalesce((SELECT max(id) FROM {table}), 0),
                    coalesce((SELECT seq FROM sqlite_sequence WHERE name = '{table}'), 0)) + 1"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(conn)
        .await
}

/// Saves everything that the check planned, in a few large statements. The check ran in this
/// same transaction, so it saw exactly the data that the rows are added to. The database's own
/// constraints and its consistency check guard against a mistake in the check.
async fn save(
    conn: &mut SqliteConnection,
    user: i64,
    name: &str,
    checked: &Checked,
) -> ApiResult<i64> {
    let import: i64 = sqlx::query_scalar(
        "INSERT INTO imports (file_name, created_by) VALUES (?, ?) RETURNING id",
    )
    .bind(name)
    .bind(user)
    .fetch_one(&mut *conn)
    .await?;
    let mut categories = Vec::new();
    for (r#type, name) in &checked.new_categories {
        categories.push(categories::insert(conn, *r#type, name.clone(), None, Some(import)).await?);
    }
    let mut tags = Vec::new();
    for name in &checked.new_tags {
        tags.push(tags::insert(conn, name.clone(), Some(import)).await?);
    }
    let category = |named: Named| match named {
        Named::Existing(id) => id,
        Named::New(at) => categories[at],
    };
    let tag = |named: &Named| match named {
        Named::Existing(id) => *id,
        Named::New(at) => tags[*at],
    };
    let account = |row: usize| checked.account_of(row).map(|a| a.id).unwrap_or_default();
    let date = |row: usize| {
        checked.rows[row]
            .date
            .clone()
            .expect("checked rows have a date")
    };
    let amount = |row: usize| checked.rows[row].amount.unwrap_or(Amount::ZERO);

    let (mut next_entry, mut next_line, mut next_transfer) = (
        next_id(conn, "transactions").await?,
        next_id(conn, "transaction_lines").await?,
        next_id(conn, "transfers").await?,
    );
    let mut entries = Vec::new();
    let mut lines = Vec::new();
    let mut line_tags = Vec::new();
    let mut transfers = Vec::new();
    let mut entry = |account: i64, date: Day, amount: Amount, payee, note| {
        next_entry += 1;
        entries.push(NewEntry {
            id: next_entry - 1,
            account,
            date,
            amount,
            payee,
            note,
        });
        next_entry - 1
    };

    for planned in checked.units.iter().filter(|u| u.saved()) {
        match &planned.unit {
            Unit::Transaction(rows) => {
                let single = rows.len() == 1;
                let total = rows
                    .iter()
                    .fold(Amount::ZERO, |sum, r| sum.plus(amount(*r)));
                let payee = rows.iter().find_map(|r| checked.rows[*r].payee.clone());
                let note = if single {
                    checked.rows[rows[0]].note.clone()
                } else {
                    None
                };
                let id = entry(account(rows[0]), date(rows[0]), total, payee, note);
                for (position, row) in (0i64..).zip(rows) {
                    let data = &checked.rows[*row];
                    lines.push(NewLine {
                        id: next_line,
                        entry: id,
                        position,
                        kind: match data.kind {
                            Some(Kind::Income) => "income",
                            Some(Kind::Refund) => "refund",
                            _ => "expense",
                        },
                        amount: amount(*row),
                        category: checked.resolved[*row].category.map(category),
                        transfer: None,
                        note: if single { None } else { data.note.clone() },
                        reason: None,
                    });
                    line_tags.extend(
                        checked.resolved[*row]
                            .tags
                            .iter()
                            .map(|t| (next_line, tag(t))),
                    );
                    next_line += 1;
                }
            }
            Unit::Transfer([a, b]) => {
                let (from, to) = if amount(*a).is_negative() {
                    (*a, *b)
                } else {
                    (*b, *a)
                };
                transfers.push(NewTransfer {
                    id: next_transfer,
                    category: checked.resolved[from]
                        .category
                        .or(checked.resolved[to].category)
                        .map(category),
                    note: checked.rows[from]
                        .note
                        .clone()
                        .or(checked.rows[to].note.clone()),
                });
                for row in [from, to] {
                    let id = entry(account(row), date(row), amount(row), None, None);
                    lines.push(NewLine {
                        id: next_line,
                        entry: id,
                        position: 0,
                        kind: "transfer",
                        amount: amount(row),
                        category: None,
                        transfer: Some(next_transfer),
                        note: None,
                        reason: None,
                    });
                    next_line += 1;
                }
                next_transfer += 1;
            }
            Unit::Value(row) => {
                let difference = planned
                    .difference
                    .expect("a saved value row has a difference");
                let note = checked.rows[*row].note.clone();
                let id = entry(account(*row), date(*row), difference, None, note);
                lines.push(NewLine {
                    id: next_line,
                    entry: id,
                    position: 0,
                    kind: "revaluation",
                    amount: difference,
                    category: None,
                    transfer: None,
                    note: None,
                    reason: Some(Reason::Market),
                });
                next_line += 1;
            }
            Unit::Change(row) => {
                let data = &checked.rows[*row];
                let (payee, note) = (data.payee.clone(), data.note.clone());
                let id = entry(account(*row), date(*row), amount(*row), payee, note);
                lines.push(NewLine {
                    id: next_line,
                    entry: id,
                    position: 0,
                    kind: "revaluation",
                    amount: amount(*row),
                    category: None,
                    transfer: None,
                    note: None,
                    reason: data.kind.and_then(Kind::reason),
                });
                next_line += 1;
            }
        }
    }

    for part in transfers.chunks(BATCH) {
        QueryBuilder::new("INSERT INTO transfers (id, category_id, note, created_by) ")
            .push_values(part, |mut row, t| {
                row.push_bind(t.id)
                    .push_bind(t.category)
                    .push_bind(t.note.clone())
                    .push_bind(user);
            })
            .build()
            .execute(&mut *conn)
            .await?;
    }
    for part in entries.chunks(BATCH) {
        QueryBuilder::new(
            "INSERT INTO transactions (id, account_id, date, amount, payee, note, created_by, import_id) ",
        )
        .push_values(part, |mut row, e| {
            row.push_bind(e.id)
                .push_bind(e.account)
                .push_bind(e.date.clone())
                .push_bind(e.amount)
                .push_bind(e.payee.clone())
                .push_bind(e.note.clone())
                .push_bind(user)
                .push_bind(import);
        })
        .build()
        .execute(&mut *conn)
        .await?;
    }
    for part in lines.chunks(BATCH) {
        QueryBuilder::new(
            "INSERT INTO transaction_lines
                 (id, transaction_id, position, kind, amount, category_id, transfer_id, note,
                  reason) ",
        )
        .push_values(part, |mut row, l| {
            row.push_bind(l.id)
                .push_bind(l.entry)
                .push_bind(l.position)
                .push_bind(l.kind)
                .push_bind(l.amount)
                .push_bind(l.category)
                .push_bind(l.transfer)
                .push_bind(l.note.clone())
                .push_bind(l.reason);
        })
        .build()
        .execute(&mut *conn)
        .await?;
    }
    for part in line_tags.chunks(BATCH) {
        QueryBuilder::new("INSERT INTO line_tags (line_id, tag_id) ")
            .push_values(part, |mut row, (line, tag)| {
                row.push_bind(*line).push_bind(*tag);
            })
            .build()
            .execute(&mut *conn)
            .await?;
    }

    let violations = ledger::check_on(conn).await?;
    if !violations.is_empty() {
        return Err(ApiError::Internal(anyhow::anyhow!(
            "the import would break the rules of the ledger: {violations:?}"
        )));
    }
    Ok(import)
}

/// Counts each transfer once, by the side that money leaves.
const COUNTED: &str = "NOT EXISTS (SELECT 1 FROM transaction_lines l
    WHERE l.transaction_id = t.id AND l.kind = 'transfer' AND l.amount > 0)";

/// Imports that were not undone, newest first.
#[utoipa::path(
    get, path = "/imports", tag = "imports",
    responses((status = 200, body = Vec<Import>), (status = "default", body = ErrorBody))
)]
pub async fn list_imports(State(db): State<Db>) -> ApiResult<axum::Json<Vec<Import>>> {
    let sql = format!(
        "SELECT i.id, i.file_name, u.name AS created_by,
             strftime('%Y-%m-%dT%H:%M:%SZ', i.created_at, 'unixepoch') AS created_at,
             (SELECT count(*) FROM transactions t WHERE t.import_id = i.id AND {COUNTED})
                 AS transactions,
             (SELECT count(*) FROM transactions t WHERE t.import_id = i.id AND {COUNTED}
                 AND (t.version > 1 OR EXISTS (
                     SELECT 1 FROM transaction_lines l JOIN transfers f ON f.id = l.transfer_id
                     WHERE l.transaction_id = t.id AND f.version > 1))) AS changed
         FROM imports i JOIN users u ON u.id = i.created_by
         ORDER BY i.id DESC"
    );
    let imports = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db.reader())
        .await?;
    Ok(axum::Json(imports))
}

/// Undo an import: delete its transactions, transfers and value updates, also when they were
/// changed later, and the categories and tags it created that nothing uses any more.
#[utoipa::path(
    delete, path = "/imports/{id}", tag = "imports", params(("id" = i64, Path)),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_import(State(db): State<Db>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM imports WHERE id = ?)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE TEMP TABLE IF NOT EXISTS undone (id INTEGER PRIMARY KEY);
         DELETE FROM temp.undone;
         INSERT OR IGNORE INTO temp.undone SELECT l.transfer_id FROM transaction_lines l
             JOIN transactions t ON t.id = l.transaction_id
             WHERE t.import_id = {id} AND l.transfer_id IS NOT NULL;
         DELETE FROM transactions WHERE import_id = {id};
         DELETE FROM transfers WHERE id IN (SELECT id FROM temp.undone);
         DELETE FROM temp.undone;
         DELETE FROM categories WHERE import_id = {id}
             AND id NOT IN (SELECT category_id FROM transaction_lines WHERE category_id IS NOT NULL)
             AND id NOT IN (SELECT category_id FROM transfers WHERE category_id IS NOT NULL)
             AND id NOT IN (SELECT category_id FROM budget_assignments)
             AND id NOT IN (SELECT category_id FROM planned_income);
         UPDATE categories SET import_id = NULL WHERE import_id = {id};
         DELETE FROM tags WHERE import_id = {id} AND id NOT IN (SELECT tag_id FROM line_tags);
         UPDATE tags SET import_id = NULL WHERE import_id = {id};
         DELETE FROM imports WHERE id = {id};"
    )))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::file::Column;

    #[test]
    fn column_names_are_those_of_the_format() {
        let names: Vec<&str> = Column::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names.join(","),
            "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group"
        );
    }
}
