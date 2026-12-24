//! What is deducted from payments of a year before they reach an account.
//!
//! The page covers only income of which something is deducted. That is known from pay details:
//! income belongs here when it has the same payee, category and currency as income that is
//! connected to some. A category of which taxes were deducted is a salary, and all its income in the
//! currency belongs here, from any payee or none: history from a spreadsheet does not name the
//! employer. So a salary counts in every month, also without its payslip, and interest never does.
//! Each category is a source of its own, such as a salary and a side project. For each source,
//! currency and month:
//!
//! - `gross - deductions = net`, from the pay details that match their income
//! - `net + without details = arrived`, from the transactions

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::dashboard::entry_years;
use crate::date::{Day, Month};
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Query;
use crate::money::{Amount, Currency};
use crate::pay::{self, PayDetails, PayGroup, PayState};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DeductionsQuery {
    /// The year to show. The year of `month` when not set.
    #[param(minimum = 1, maximum = 9999)]
    year: Option<i32>,
    /// The current month of the device. The service does not decide what today is.
    month: Month,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeductionsYear {
    year: i32,
    /// The year of the first entry, or the current year when there is none.
    first_year: i32,
    /// The current year, or the year of the latest entry if that is later.
    last_year: i32,
    /// Pay details of any year that wait for their money or do not match it. Oldest first.
    open: Vec<PayDetails>,
    /// Where such payments of the year come from. Largest first in each currency.
    sources: Vec<SourceDeductions>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SourceDeductions {
    /// The category of its income.
    pub category_id: i64,
    pub currency: Currency,
    /// January to December.
    months: Vec<DeductionsMonth>,
    pub total: DeductionsColumns,
    /// What the amounts are for. The rows of a group together are its column. In the order of the
    /// groups, largest first.
    breakdown: Vec<DeductionsRow>,
    /// Payments that have no matching pay details. Oldest first.
    pub missing: Vec<MissingDetails>,
}

impl SourceDeductions {
    /// Whether any payment of the year has pay details.
    pub fn has_details(&self) -> bool {
        self.months.iter().any(|month| month.has_details)
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeductionsMonth {
    month: Month,
    /// Whether any payment of the month has pay details. Otherwise only `arrived` is known.
    has_details: bool,
    #[serde(flatten)]
    columns: DeductionsColumns,
}

/// One kind of pay or deduction in each month.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeductionsRow {
    group: PayGroup,
    /// The description of the lines, without a percentage at its end.
    name: String,
    /// January to December. A deduction is above zero when it lowers the net amount.
    months: Vec<Amount>,
    total: Amount,
}

/// A payment without its payslip or commission.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissingDetails {
    /// The transaction.
    id: i64,
    date: Day,
    payee: Option<String>,
    amount: Amount,
}

#[derive(Clone, Copy, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeductionsColumns {
    pay: Amount,
    allowance: Amount,
    /// Pay and allowances.
    pub gross: Amount,
    /// Deductions are above zero when they lower the net amount.
    pub tax: Amount,
    pension: Amount,
    commission: Amount,
    /// Other deductions.
    other: Amount,
    /// Gross without all deductions: what arrived with pay details.
    net: Amount,
    /// What arrived without pay details.
    without_details: Amount,
    /// All deductions together.
    pub deducted: Amount,
    /// All payments, from their transactions.
    pub arrived: Amount,
}

impl DeductionsColumns {
    fn add(&mut self, details: &PayDetails) {
        let add = |to: &mut Amount, amount: Amount| *to = to.plus(amount);
        add(&mut self.pay, details.group(PayGroup::Pay));
        add(&mut self.allowance, details.group(PayGroup::Allowance));
        add(&mut self.gross, details.gross);
        add(&mut self.deducted, details.deducted);
        add(&mut self.tax, details.group(PayGroup::Tax));
        add(&mut self.pension, details.group(PayGroup::Pension));
        add(&mut self.commission, details.group(PayGroup::Commission));
        add(&mut self.other, details.group(PayGroup::Other));
        add(&mut self.net, details.net);
    }

    fn with_arrived(mut self, arrived: Amount) -> Self {
        self.arrived = arrived;
        self.without_details = arrived.plus(self.net.negated());
        self
    }
}

/// What was deducted from the payments of a year before they arrived.
#[utoipa::path(
    get, path = "/deductions", tag = "deductions", params(DeductionsQuery),
    responses((status = 200, body = DeductionsYear), (status = "default", body = ErrorBody))
)]
pub async fn get_deductions(
    State(db): State<Db>,
    Query(query): Query<DeductionsQuery>,
) -> ApiResult<axum::Json<DeductionsYear>> {
    let year = query.year.unwrap_or(query.month.year());
    if !(1..=9999).contains(&year) {
        return Err(ApiError::invalid("year", "Choose a year from 1 to 9999."));
    }
    // One transaction, so that all parts fit together while someone adds entries.
    let mut tx = db.reader().begin().await?;
    Ok(axum::Json(
        deductions_year(&mut tx, year, query.month.year()).await?,
    ))
}

/// A currency and a category of income.
pub type Source = (Currency, i64);

/// A line of income.
#[derive(sqlx::FromRow)]
struct IncomeLine {
    currency: Currency,
    date: Day,
    /// The transaction.
    id: i64,
    payee: Option<String>,
    category_id: i64,
    amount: Amount,
}

impl IncomeLine {
    /// The same for payments of the same kind.
    fn kind(&self) -> (Currency, i64, Option<String>) {
        (
            self.currency,
            self.category_id,
            self.payee.as_deref().map(pay::key),
        )
    }
}

async fn deductions_year(
    conn: &mut SqliteConnection,
    year: i32,
    this_year: i32,
) -> sqlx::Result<DeductionsYear> {
    let (first_year, last_year) = entry_years(conn, this_year).await?;
    let payments = Payments::read(conn).await?;
    Ok(DeductionsYear {
        year,
        first_year,
        last_year,
        sources: payments.sources(year),
        open: payments.open,
    })
}

/// The payments of which something is deducted, of all years.
pub struct Payments {
    /// By the year and the month in which the money arrived.
    years: BTreeMap<i32, BTreeMap<Source, Paid>>,
    /// The transactions that have matching pay details.
    explained: HashSet<i64>,
    /// Pay details that wait for their money or do not match it.
    open: Vec<PayDetails>,
}

/// The payments of a source in a year.
#[derive(Default)]
struct Paid {
    lines: Vec<(Month, IncomeLine)>,
    details: Vec<(Month, PayDetails)>,
}

impl Payments {
    /// Reads all years, so that a payslip of last year is enough to know the salary.
    pub async fn read(conn: &mut SqliteConnection) -> sqlx::Result<Self> {
        let details = pay::load(conn, None).await?;
        let lines: Vec<IncomeLine> = sqlx::query_as(
            "SELECT a.currency, t.date, t.id, t.payee, l.category_id, l.amount
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
             JOIN transaction_lines l ON l.transaction_id = t.id AND l.kind = 'income'
             ORDER BY t.date, t.id, l.position",
        )
        .fetch_all(&mut *conn)
        .await?;
        // Pay details stay whole, so all their income belongs to the category that comes first.
        let mut category_of: HashMap<i64, i64> = HashMap::new();
        for line in &lines {
            category_of.entry(line.id).or_insert(line.category_id);
        }
        let mut connected: HashMap<i64, i64> = HashMap::new();
        let mut salaries: HashSet<Source> = HashSet::new();
        for details in &details {
            let mut ids = details.transaction_ids();
            if let Some(category) = ids.find_map(|id| category_of.get(&id)) {
                connected.extend(details.transaction_ids().map(|id| (id, *category)));
                if details.lines.iter().any(|l| l.group == PayGroup::Tax) {
                    salaries.insert((details.currency, *category));
                }
            }
        }
        let known: HashSet<_> = lines
            .iter()
            .filter(|line| connected.contains_key(&line.id))
            .map(IncomeLine::kind)
            .collect();
        let mut years: BTreeMap<i32, BTreeMap<Source, Paid>> = BTreeMap::new();
        for line in lines {
            let category = match connected.get(&line.id) {
                Some(category) => *category,
                None if salaries.contains(&(line.currency, line.category_id))
                    || known.contains(&line.kind()) =>
                {
                    line.category_id
                }
                None => continue,
            };
            let month = pay::month_of(&line.date);
            let sources = years.entry(month.year()).or_default();
            let paid = sources.entry((line.currency, category)).or_default();
            paid.lines.push((month, line));
        }

        let (matching, open): (Vec<_>, Vec<_>) = details
            .into_iter()
            .partition(|details| details.state == PayState::Matching);
        let explained: HashSet<i64> = matching
            .iter()
            .flat_map(PayDetails::transaction_ids)
            .collect();
        for details in matching {
            let category = { details.transaction_ids() }.find_map(|id| connected.get(&id));
            if let (Some(month), Some(&category)) = (details.arrived(), category) {
                let sources = years.entry(month.year()).or_default();
                let paid = sources.entry((details.currency, category)).or_default();
                paid.details.push((month, details));
            }
        }
        Ok(Self {
            years,
            explained,
            open,
        })
    }

    /// The years in which any payment arrived.
    pub fn years(&self) -> impl Iterator<Item = i32> {
        self.years.keys().copied()
    }

    /// The matching pay details whose money arrived in a year, with the month.
    pub fn details(&self, year: i32) -> impl Iterator<Item = (Source, &(Month, PayDetails))> {
        let sources = self.years.get(&year).into_iter().flatten();
        sources.flat_map(|(source, paid)| paid.details.iter().map(|details| (*source, details)))
    }

    /// The sources of a year, largest first in each currency.
    pub fn sources(&self, year: i32) -> Vec<SourceDeductions> {
        let all = self.years.get(&year).into_iter().flatten();
        let mut sources: Vec<_> = all
            .map(|(source, paid)| self.source(year, *source, paid))
            .collect();
        sources.sort_by_key(|s| (place(s.currency), Reverse(s.total.arrived)));
        sources
    }

    fn source(&self, year: i32, source: Source, paid: &Paid) -> SourceDeductions {
        let (currency, category_id) = source;
        let arrived_in = |month: &Month| {
            let lines = paid.lines.iter().filter(|(m, _)| m == month);
            lines.fold(Amount::ZERO, |sum, (_, line)| sum.plus(line.amount))
        };
        let mut total = DeductionsColumns::default();
        let mut all = Amount::ZERO;
        let months = (1..=12)
            .map(|number| {
                let month = Month::of(year, number).expect("the year is checked");
                let mut columns = DeductionsColumns::default();
                for (_, details) in paid.details.iter().filter(|(m, _)| *m == month) {
                    columns.add(details);
                    total.add(details);
                }
                let arrived = arrived_in(&month);
                all = all.plus(arrived);
                DeductionsMonth {
                    has_details: paid.details.iter().any(|(m, _)| *m == month),
                    month,
                    columns: columns.with_arrived(arrived),
                }
            })
            .collect();
        let mut missing: Vec<MissingDetails> = vec![];
        for (_, line) in &paid.lines {
            if self.explained.contains(&line.id) {
                continue;
            }
            match missing.last_mut().filter(|last| last.id == line.id) {
                Some(last) => last.amount = last.amount.plus(line.amount),
                None => missing.push(MissingDetails {
                    id: line.id,
                    date: line.date.clone(),
                    payee: line.payee.clone(),
                    amount: line.amount,
                }),
            }
        }
        SourceDeductions {
            category_id,
            currency,
            breakdown: breakdown(&paid.details),
            missing,
            months,
            total: total.with_arrived(all),
        }
    }
}

/// The place of a currency in the usual order.
pub fn place(currency: Currency) -> Option<usize> {
    Currency::ALL.iter().position(|c| *c == currency)
}

/// Adds up the lines of pay details by what they are for.
fn breakdown(paid: &[(Month, PayDetails)]) -> Vec<DeductionsRow> {
    let mut rows: Vec<DeductionsRow> = vec![];
    let mut places: HashMap<(PayGroup, String), usize> = HashMap::new();
    for (month, details) in paid {
        for line in &details.lines {
            let key = (line.group, pay::kind_key(&line.description));
            let place = *places.entry(key).or_insert_with(|| {
                rows.push(DeductionsRow {
                    group: line.group,
                    name: pay::kind(&line.description),
                    months: vec![Amount::ZERO; 12],
                    total: Amount::ZERO,
                });
                rows.len() - 1
            });
            let row = &mut rows[place];
            let cell = &mut row.months[month.number() as usize - 1];
            *cell = cell.plus(line.amount);
            row.total = row.total.plus(line.amount);
        }
    }
    // Stable, so rows of the same size stay in the order in which they were found.
    rows.sort_by_key(|row| (row.group as u8, Reverse(row.total)));
    rows
}
