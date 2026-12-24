//! Pay details: what a payment was before taxes and other deductions.
//!
//! They stand beside the ledger and explain income that is in it. The ledger does not know about
//! them, so a connected transaction can be changed or deleted at any time. Whether the pay
//! details still fit is therefore calculated each time, in [`PayDetails::settle`]:
//!
//! | State       | Rule                                                                       |
//! |-------------|----------------------------------------------------------------------------|
//! | waiting     | No connected transaction                                                   |
//! | matching    | All have income in the currency, in one month, and together the net amount |
//! | notMatching | Anything else                                                              |
//!
//! Only matching pay details count on the Deductions page. See [`crate::deductions`].

use std::collections::{HashMap, HashSet};

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::auth::User;
use crate::date::{Day, Month};
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{Table, claim};
use crate::money::{Amount, Currency, Money};
use crate::text;

/// Marks a line with an amount that corrects an earlier month.
pub const RETROACTIVE: &str = " (retroactive)";
const MAX_LINES: usize = 100;
const MAX_TRANSACTIONS: usize = 200;
const MAX_PAYER: usize = 200;
const MAX_PERIOD: usize = 50;
const MAX_DESCRIPTION: usize = 200;
/// Income is suggested from this many days before the date of the pay details, until this many
/// days after it.
const EARLIEST: i64 = -10;
const LATEST: i64 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum PayGroup {
    Pay,
    Allowance,
    Tax,
    Pension,
    Commission,
    /// Other deductions.
    Other,
}

impl PayGroup {
    /// Whether it is part of the gross amount. The other groups are deductions.
    pub fn is_earned(self) -> bool {
        matches!(self, Self::Pay | Self::Allowance)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PayLine {
    pub description: String,
    pub group: PayGroup,
    /// Not zero. A deduction is above zero when it lowers the net amount.
    pub amount: Amount,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PayInput {
    /// Who paid, such as an employer or a payment service.
    payer: String,
    /// Such as "March 2026".
    period: Option<String>,
    date: Day,
    currency: Currency,
    #[schema(min_items = 1, max_items = 100)]
    lines: Vec<PayLine>,
    /// The income with which the net amount arrived. Empty while waiting for the money.
    transaction_ids: Vec<i64>,
    /// From reading a payslip, so that it is recognized the next time. Only when adding.
    reference: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum PayState {
    /// The money has not arrived, or is not connected yet.
    Waiting,
    /// Equals its income, and counts on the Deductions page.
    Matching,
    /// Its income was changed later. Does not count.
    NotMatching,
}

/// What a payment was before taxes and other deductions.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayDetails {
    pub id: i64,
    pub payer: String,
    period: Option<String>,
    pub date: Day,
    pub currency: Currency,
    pub lines: Vec<PayLine>,
    /// Pay and allowances.
    pub gross: Amount,
    /// All deductions together.
    pub deducted: Amount,
    /// Gross minus deducted.
    pub net: Amount,
    pub state: PayState,
    /// What arrived minus the net amount. Not set while waiting.
    difference: Option<Amount>,
    transactions: Vec<PayIncome>,
    /// Whether it was read from a payslip.
    from_payslip: bool,
    created_by: String,
    version: i64,
}

/// Income as pay details can be connected to it.
#[derive(Clone, Serialize, ToSchema, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PayIncome {
    /// The transaction.
    id: i64,
    account_id: i64,
    currency: Currency,
    pub date: Day,
    payee: Option<String>,
    /// Its income, without other lines of the transaction. Zero when it has none any more.
    amount: Amount,
}

/// The income of the transactions `t`, for a query that ends with `FROM ...`.
const INCOME: &str = "SELECT t.id, t.account_id, a.currency, t.date, t.payee,
    (SELECT coalesce(sum(l.amount), 0) FROM transaction_lines l
     WHERE l.transaction_id = t.id AND l.kind = 'income') AS amount";

impl PayDetails {
    /// The month in which the money arrived, when it matches.
    pub fn arrived(&self) -> Option<Month> {
        let first = self.transactions.first()?;
        (self.state == PayState::Matching).then(|| month_of(&first.date))
    }

    pub fn transaction_ids(&self) -> impl Iterator<Item = i64> {
        self.transactions.iter().map(|t| t.id)
    }

    pub fn group(&self, group: PayGroup) -> Amount {
        sum(self.lines.iter().filter(|l| l.group == group))
    }

    /// Calculates the amounts and the state.
    fn settle(&mut self) {
        self.gross = sum(self.lines.iter().filter(|l| l.group.is_earned()));
        self.deducted = sum(self.lines.iter().filter(|l| !l.group.is_earned()));
        self.net = self.gross.plus(self.deducted.negated());
        if self.transactions.is_empty() {
            self.state = PayState::Waiting;
            self.difference = None;
            return;
        }
        let own = |t: &&PayIncome| t.currency == self.currency;
        let arrived = total(self.transactions.iter().filter(own));
        self.difference = Some(arrived.plus(self.net.negated()));
        self.state = match fits(&self.transactions, self.currency, self.net) {
            Ok(()) => PayState::Matching,
            Err(_) => PayState::NotMatching,
        };
    }
}

pub fn month_of(date: &Day) -> Month {
    Month::parse(&date.as_str()[..7]).expect("a date has a month")
}

fn sum<'a>(lines: impl Iterator<Item = &'a PayLine>) -> Amount {
    lines.fold(Amount::ZERO, |sum, line| sum.plus(line.amount))
}

fn total<'a>(income: impl Iterator<Item = &'a PayIncome>) -> Amount {
    income.fold(Amount::ZERO, |sum, i| sum.plus(i.amount))
}

/// Whether income is what a net amount became, or why not.
fn fits(income: &[PayIncome], currency: Currency, net: Amount) -> Result<(), String> {
    if income.iter().any(|i| i.currency != currency) {
        return Err(format!("Choose only income in {}.", currency.code()));
    }
    if income.iter().any(|i| !i.amount.is_positive()) {
        return Err("Choose only transactions with income.".into());
    }
    let months: HashSet<Month> = income.iter().map(|i| month_of(&i.date)).collect();
    if months.len() > 1 {
        return Err("Choose only income of one month.".into());
    }
    let more = net.plus(total(income.iter()).negated());
    if more == Amount::ZERO {
        return Ok(());
    }
    let difference = Money::new(more.abs(), currency);
    let word = if more.is_positive() { "more" } else { "less" };
    Err(format!(
        "The net amount is {difference} {word} than the chosen income."
    ))
}

#[derive(sqlx::FromRow)]
struct PayRow {
    id: i64,
    payer: String,
    period: Option<String>,
    date: Day,
    currency: Currency,
    from_payslip: bool,
    created_by: String,
    version: i64,
}

#[derive(sqlx::FromRow)]
struct LineRow {
    pay_id: i64,
    description: String,
    grp: PayGroup,
    amount: Amount,
}

#[derive(sqlx::FromRow)]
struct DeductionsRow {
    pay_id: i64,
    #[sqlx(flatten)]
    income: PayIncome,
}

/// Reads one, or all when `id` is not set, oldest first.
pub async fn load(conn: &mut SqliteConnection, id: Option<i64>) -> sqlx::Result<Vec<PayDetails>> {
    let rows: Vec<PayRow> = sqlx::query_as(
        "SELECT p.id, p.payer, p.period, p.date, p.currency,
                p.reference IS NOT NULL AS from_payslip, u.name AS created_by, p.version
         FROM pay_details p JOIN users u ON u.id = p.created_by
         WHERE ?1 IS NULL OR p.id = ?1 ORDER BY p.date, p.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let mut lines: HashMap<i64, Vec<PayLine>> = HashMap::new();
    let line_rows: Vec<LineRow> = sqlx::query_as(
        "SELECT pay_id, description, grp, amount FROM pay_lines
         WHERE ?1 IS NULL OR pay_id = ?1 ORDER BY pay_id, position",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    for row in line_rows {
        lines.entry(row.pay_id).or_default().push(PayLine {
            description: row.description,
            group: row.grp,
            amount: row.amount,
        });
    }
    let mut income: HashMap<i64, Vec<PayIncome>> = HashMap::new();
    let query = format!(
        "{INCOME}, x.pay_id FROM pay_transactions x
         JOIN transactions t ON t.id = x.transaction_id
         JOIN accounts a ON a.id = t.account_id
         WHERE ?1 IS NULL OR x.pay_id = ?1 ORDER BY t.date, t.id"
    );
    let income_rows: Vec<DeductionsRow> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    for row in income_rows {
        income.entry(row.pay_id).or_default().push(row.income);
    }
    let details = rows.into_iter().map(|row| {
        let mut details = PayDetails {
            id: row.id,
            payer: row.payer,
            period: row.period,
            date: row.date,
            currency: row.currency,
            lines: lines.remove(&row.id).unwrap_or_default(),
            gross: Amount::ZERO,
            deducted: Amount::ZERO,
            net: Amount::ZERO,
            state: PayState::Waiting,
            difference: None,
            transactions: income.remove(&row.id).unwrap_or_default(),
            from_payslip: row.from_payslip,
            created_by: row.created_by,
            version: row.version,
        };
        details.settle();
        details
    });
    Ok(details.collect())
}

async fn find(db: &Db, id: i64) -> ApiResult<PayDetails> {
    let mut tx = db.reader().begin().await?;
    load(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    get, path = "/pay-details/{id}", tag = "income", params(("id" = i64, Path)),
    responses((status = 200, body = PayDetails), (status = "default", body = ErrorBody))
)]
pub async fn get_pay_details(
    State(db): State<Db>,
    Path(id): Path<i64>,
) -> ApiResult<axum::Json<PayDetails>> {
    Ok(axum::Json(find(&db, id).await?))
}

#[utoipa::path(
    post, path = "/pay-details", tag = "income", request_body = PayInput,
    responses((status = 201, body = PayDetails), (status = "default", body = ErrorBody))
)]
pub async fn add_pay_details(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<PayInput>,
) -> ApiResult<(StatusCode, axum::Json<PayDetails>)> {
    let checked = Checked::new(&input)?;
    // It is made by reading a payslip. Anything longer could be the payslip itself.
    let hash = |r: &String| r.len() == 64 && r.bytes().all(|b| b.is_ascii_hexdigit());
    if !input.reference.as_ref().is_none_or(hash) {
        return Err(ApiError::invalid("reference", "Wrong reference."));
    }
    let mut tx = db.write().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO pay_details (payer, payer_key, period, date, currency, reference, created_by)
         VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&checked.payer)
    .bind(key(&checked.payer))
    .bind(&checked.period)
    .bind(&input.date)
    .bind(input.currency)
    .bind(&input.reference)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(e) if e.is_unique_violation() => ApiError::AlreadySaved,
        _ => error.into(),
    })?;
    write_parts(&mut tx, id, &input, checked).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Replace pay details with all their lines and connections.
#[utoipa::path(
    put, path = "/pay-details/{id}", tag = "income",
    params(("id" = i64, Path), Version), request_body = PayInput,
    responses((status = 200, body = PayDetails), (status = "default", body = ErrorBody))
)]
pub async fn change_pay_details(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<PayInput>,
) -> ApiResult<axum::Json<PayDetails>> {
    let checked = Checked::new(&input)?;
    if input.reference.is_some() {
        let message = "The reference of a payslip cannot be changed.";
        return Err(ApiError::invalid("reference", message));
    }
    let mut tx = db.write().await?;
    claim(&mut tx, Table::PayDetails, id, version).await?;
    sqlx::query(
        "UPDATE pay_details SET payer = ?, payer_key = ?, period = ?, date = ?, currency = ?
         WHERE id = ?",
    )
    .bind(&checked.payer)
    .bind(key(&checked.payer))
    .bind(&checked.period)
    .bind(&input.date)
    .bind(input.currency)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    for query in [
        "DELETE FROM pay_lines WHERE pay_id = ?",
        "DELETE FROM pay_transactions WHERE pay_id = ?",
    ] {
        sqlx::query(query).bind(id).execute(&mut *tx).await?;
    }
    write_parts(&mut tx, id, &input, checked).await?;
    tx.commit().await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Delete pay details. The connected transactions stay.
#[utoipa::path(
    delete, path = "/pay-details/{id}", tag = "income", params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_pay_details(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::PayDetails, id, version).await?;
    sqlx::query("DELETE FROM pay_details WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The parts of the input that are cleaned or checked without the database.
struct Checked {
    payer: String,
    period: Option<String>,
    descriptions: Vec<String>,
    net: Amount,
}

impl Checked {
    fn new(input: &PayInput) -> ApiResult<Self> {
        let payer = clean(&input.payer);
        if payer.is_empty() {
            return Err(ApiError::invalid("payer", "Enter who paid."));
        }
        if payer.chars().count() > MAX_PAYER {
            return Err(ApiError::invalid("payer", "The text is too long."));
        }
        if input.lines.is_empty() {
            return Err(ApiError::invalid("lines", "Add at least one line."));
        }
        if input.lines.len() > MAX_LINES {
            let message = format!("Add at most {MAX_LINES} lines.");
            return Err(ApiError::invalid("lines", message));
        }
        let mut descriptions = vec![];
        for (index, line) in input.lines.iter().enumerate() {
            let refuse = |field: &str, message: &str| {
                Err(ApiError::invalid(format!("lines.{index}.{field}"), message))
            };
            let description = clean(&line.description);
            if description.is_empty() {
                return refuse("description", "Enter a description.");
            }
            if description.chars().count() > MAX_DESCRIPTION {
                return refuse("description", "The text is too long.");
            }
            if line.amount == Amount::ZERO {
                return refuse("amount", "The amount must not be zero.");
            }
            if !line.amount.within_limit() {
                return refuse("amount", "The amount is too large.");
            }
            descriptions.push(description);
        }
        let of = |earned: bool| sum(input.lines.iter().filter(|l| l.group.is_earned() == earned));
        let net = of(true).plus(of(false).negated());
        if !net.is_positive() {
            let message = "The deductions must be less than the gross amount.";
            return Err(ApiError::invalid("lines", message));
        }
        if !net.within_limit() {
            return Err(ApiError::invalid("lines", "The amount is too large."));
        }
        Ok(Self {
            payer,
            period: text::optional("period", &input.period, MAX_PERIOD)?,
            descriptions,
            net,
        })
    }
}

/// Text on one line, without spaces at its ends.
fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a line is about, without what changes from month to month: a percentage at its end, and
/// the mark of an amount for earlier months.
pub fn kind(description: &str) -> String {
    let text = clean(description);
    let text = text.strip_suffix(RETROACTIVE).unwrap_or(&text).trim_end();
    let Some(number) = text.strip_suffix('%') else {
        return text.to_owned();
    };
    let is_number = |c: char| c.is_ascii_digit() || matches!(c, ',' | '.' | ' ');
    let without = number.trim_end_matches(is_number);
    // A description can be only a percentage.
    if without.is_empty() { text } else { without }.to_owned()
}

/// Decides whether two lines are about the same.
pub fn kind_key(description: &str) -> String {
    kind(description).to_lowercase()
}

/// Decides whether two payers are the same.
pub fn key(payer: &str) -> String {
    clean(payer).to_lowercase()
}

async fn write_parts(
    conn: &mut SqliteConnection,
    id: i64,
    input: &PayInput,
    checked: Checked,
) -> ApiResult<()> {
    for (position, (line, description)) in input.lines.iter().zip(&checked.descriptions).enumerate()
    {
        sqlx::query(
            "INSERT INTO pay_lines (pay_id, position, description, grp, amount)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(position as i64)
        .bind(description)
        .bind(line.group)
        .bind(line.amount)
        .execute(&mut *conn)
        .await?;
    }
    if input.transaction_ids.is_empty() {
        return Ok(());
    }
    let refuse = |message: String| Err(ApiError::invalid("transactionIds", message));
    let ids: HashSet<i64> = input.transaction_ids.iter().copied().collect();
    if ids.len() != input.transaction_ids.len() {
        return refuse("A transaction is chosen twice.".into());
    }
    if ids.len() > MAX_TRANSACTIONS {
        return refuse(format!("Choose at most {MAX_TRANSACTIONS} transactions."));
    }
    let query = format!(
        "{INCOME} FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.id IN (SELECT value FROM json_each(?))"
    );
    let list = serde_json::json!(input.transaction_ids).to_string();
    let income: Vec<PayIncome> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(&list)
        .fetch_all(&mut *conn)
        .await?;
    if income.len() != ids.len() {
        return refuse("A chosen transaction does not exist any more.".into());
    }
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pay_transactions
             WHERE transaction_id IN (SELECT value FROM json_each(?)))",
    )
    .bind(&list)
    .fetch_one(&mut *conn)
    .await?;
    if taken {
        return refuse("A chosen transaction already belongs to other pay details.".into());
    }
    if let Err(message) = fits(&income, input.currency, checked.net) {
        return refuse(message);
    }
    for transaction in ids {
        sqlx::query("INSERT INTO pay_transactions (transaction_id, pay_id) VALUES (?, ?)")
            .bind(transaction)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

// --- What the form offers ---

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CandidateQuery {
    currency: Currency,
    /// The date of the pay details.
    date: Day,
    /// The net amount, to find the income that equals it.
    net: Option<Amount>,
    /// The pay details that are changed. Their own transactions are listed too.
    pay: Option<i64>,
    /// A transaction to list whatever its date is.
    transaction: Option<i64>,
}

/// Income that pay details can be connected to.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    #[serde(flatten)]
    income: PayIncome,
    /// Whether it equals the net amount and is dated near the pay details.
    fits: bool,
}

/// Income that belongs to no other pay details, near a date and in its month. Oldest first.
#[utoipa::path(
    get, path = "/pay-details/candidates", tag = "income", params(CandidateQuery),
    responses((status = 200, body = [Candidate]), (status = "default", body = ErrorBody))
)]
pub async fn list_candidates(
    State(db): State<Db>,
    Query(query): Query<CandidateQuery>,
) -> ApiResult<axum::Json<Vec<Candidate>>> {
    let sql = format!(
        "{INCOME} FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE a.currency = ?1
             AND EXISTS (SELECT 1 FROM transaction_lines l
                 WHERE l.transaction_id = t.id AND l.kind = 'income')
             AND NOT EXISTS (SELECT 1 FROM pay_transactions x
                 WHERE x.transaction_id = t.id AND x.pay_id IS NOT ?3)
             AND (t.date BETWEEN date(?2, ?4) AND date(?2, ?5)
                 OR substr(t.date, 1, 7) = substr(?2, 1, 7)
                 OR t.id = ?6
                 OR t.id IN (SELECT transaction_id FROM pay_transactions WHERE pay_id = ?3))
         ORDER BY t.date, t.id"
    );
    let income: Vec<PayIncome> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(query.currency)
        .bind(&query.date)
        .bind(query.pay)
        .bind(format!("{EARLIEST} days"))
        .bind(format!("{LATEST} days"))
        .bind(query.transaction)
        .fetch_all(db.reader())
        .await?;
    let candidates = income.into_iter().map(|income| Candidate {
        fits: Some(income.amount) == query.net
            && (EARLIEST..=LATEST).contains(&query.date.days_until(&income.date)),
        income,
    });
    Ok(axum::Json(candidates.collect()))
}

/// Who paid before, with the lines of the latest pay details.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Payer {
    payer: String,
    currency: Currency,
    lines: Vec<UsualLine>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UsualLine {
    description: String,
    group: PayGroup,
}

/// Everyone who paid before, by name.
#[utoipa::path(
    get, path = "/pay-details/payers", tag = "income",
    responses((status = 200, body = [Payer]), (status = "default", body = ErrorBody))
)]
pub async fn list_payers(State(db): State<Db>) -> ApiResult<axum::Json<Vec<Payer>>> {
    let mut tx = db.reader().begin().await?;
    let mut latest: HashMap<String, PayDetails> = HashMap::new();
    for details in load(&mut tx, None).await? {
        latest.insert(key(&details.payer), details);
    }
    let mut latest: Vec<(String, PayDetails)> = latest.into_iter().collect();
    latest.sort_by(|a, b| a.0.cmp(&b.0));
    let payers = latest.into_iter().map(|(_, details)| Payer {
        payer: details.payer,
        currency: details.currency,
        lines: details
            .lines
            .into_iter()
            .map(|line| UsualLine {
                description: line.description,
                group: line.group,
            })
            .collect(),
    });
    Ok(axum::Json(payers.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_and_marks_are_no_part_of_a_description() {
        for (description, key) in [
            ("Spec tax rate 50,00%", "spec tax rate"),
            ("Spec tax rate  49,50% (retroactive)", "spec tax rate"),
            ("Correction 30%", "correction"),
            ("Correct. 30% spec.", "correct. 30% spec."),
            ("50%", "50%"),
            ("Pension 2026", "pension 2026"),
        ] {
            assert_eq!(kind_key(description), key);
        }
    }
}
