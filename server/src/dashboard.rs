//! The overview of a year: what there is now, and what came in and went out each month, separately
//! for each currency.
//!
//! Every amount of an on-budget account goes into exactly one column, so that for each currency
//! and month `funds = funds before + income - costs - repayments + transfers + opened`:
//!
//! | Line in an on-budget account                               | Column     |
//! |------------------------------------------------------------|------------|
//! | income                                                     | income     |
//! | expense, refund                                            | costs      |
//! | transfer that pays an account with regular repayments      | repayments |
//! | any other transfer                                         | transfers  |
//! | opening balance                                            | opened     |
//!
//! A transfer is never income or costs, whatever its other account is, as everywhere in the app.
//! Repayments have a column of their own because they lower what is left of a month, although
//! they do not make the household poorer.
//! Value updates exist only in tracking accounts.
//!
//! The other transfers of a month are listed one by one as its moves, which add up to its column
//! of transfers. The wealth of all accounts, which value updates change, is in [`crate::wealth`].

use std::collections::{BTreeMap, HashMap};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::date::Month;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Query;
use crate::money::{Amount, Currency};
use crate::wealth::{self, Accounts, Wealth};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DashboardQuery {
    /// The year to show. The year of `month` when not set.
    #[param(minimum = 1, maximum = 9999)]
    year: Option<i32>,
    /// The current month of the device. The service does not decide what today is.
    month: Month,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    year: i32,
    /// The year of the first entry, or the current year when there is none.
    first_year: i32,
    /// The current year, or the year of the latest entry if that is later.
    last_year: i32,
    /// The balances now, whatever year is shown. A currency is listed when it has an account
    /// that is not archived or a balance that is not zero.
    now: Vec<Now>,
    /// Currencies with entries in on-budget accounts in the year or funds at its start.
    currencies: Vec<CurrencyYear>,
    /// The wealth of all accounts, for each currency with an account that has entries in the year
    /// or a balance other than zero at its start.
    wealth: Vec<Wealth>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    currency: Currency,
    /// All on-budget accounts.
    funds: Amount,
    /// Tracking accounts below zero.
    debts: Amount,
    /// Tracking accounts above zero.
    assets: Amount,
    /// Funds, debts and assets together.
    wealth: Amount,
    /// What the wealth changed by in the current month.
    month_change: Amount,
    /// What the wealth changed by in the current year.
    year_change: Amount,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyYear {
    currency: Currency,
    /// Funds at the end of the previous year.
    start: Amount,
    /// January to December.
    months: Vec<MonthRow>,
    total: Columns,
    /// Largest first. Each sum per month equals the income of the table.
    income: Vec<Source>,
    /// Largest first. Each sum per month equals the costs of the table.
    costs: Vec<Source>,
    income_sum: Series,
    costs_sum: Series,
    /// Largest first. Each sum per month equals the repayments of the table.
    repayments: Vec<Repaid>,
    repayments_sum: Series,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MonthRow {
    month: Month,
    /// False for a month after the current one, unless it or a later month has an entry in any
    /// account. Such a month has no amounts.
    started: bool,
    /// Whether the month has entries in this currency or funds at its end.
    in_use: bool,
    /// The transfers of the month, which add up to its column.
    moves: Vec<Move>,
    /// How much of the repayments is calculated interest. Not set without interest, or when one
    /// of them went to an account in another currency.
    repaid_interest: Option<Amount>,
    /// The repayments without the interest. Set together with it.
    repaid_off: Option<Amount>,
    #[serde(flatten)]
    columns: Columns,
}

/// Transfers of a month that are not repayments, with one other account or of one kind.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Move {
    kind: MoveKind,
    /// The tracking account, for the first four kinds.
    account_id: Option<i64>,
    /// Below zero when it lowers the funds.
    amount: Amount,
}

/// An account is a debt when it is below zero at the start or the end of the month.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MoveKind {
    /// Money from a debt.
    Borrowed,
    /// Money to a debt.
    PaidBack,
    /// Money from another tracking account.
    From,
    /// Money to another tracking account.
    To,
    /// With on-budget accounts in another currency.
    Exchanged,
    /// Between on-budget accounts in one currency, when it arrives in another month.
    OnItsWay,
}

#[derive(Clone, Copy, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Columns {
    income: Amount,
    /// Expenses minus refunds.
    costs: Amount,
    /// Money paid to tracking accounts with regular repayments.
    repayments: Amount,
    /// Income minus costs and repayments: what is left of the income.
    balance: Amount,
    /// What the other transfers changed the funds by: money moved to or from debts, assets and
    /// other currencies. Transfers between on-budget accounts of one currency cancel out.
    transfers: Amount,
    /// Opening balances of on-budget accounts.
    opened: Amount,
    /// Funds at the end of the month, or of the year in the total.
    funds: Amount,
    /// What the funds changed by: balance, transfers and opened together.
    change: Amount,
}

/// Income or costs of a category.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    category_id: i64,
    #[serde(flatten)]
    series: Series,
}

/// Money paid to a tracking account with regular repayments.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Repaid {
    account_id: i64,
    #[serde(flatten)]
    series: Series,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    /// January to December.
    months: Vec<Amount>,
    total: Amount,
    /// The total divided by the months from the first month with income, costs or repayments
    /// in the ledger, or January, to the last month that has started, or December of a past year.
    average: Amount,
}

/// The sum of the lines of on-budget accounts in one currency, month, column and category
/// or repaid account.
#[derive(sqlx::FromRow)]
struct Part {
    currency: Currency,
    month: Month,
    part: String,
    /// Set for income and costs, and only for them.
    category_id: Option<i64>,
    /// The other account of a transfer when it is a tracking account.
    account_id: Option<i64>,
    /// Whether the other account of a transfer is an on-budget account in another currency.
    exchanged: bool,
    /// Whether a transfer leaves the on-budget account.
    leaves: bool,
    amount: Amount,
    /// Lines with an amount other than zero.
    lines: i64,
}

/// Decides the column of every line of an on-budget account. `?1` and `?2` limit the dates.
const PARTS: &str = "
    SELECT a.currency, substr(t.date, 1, 7) AS month,
        CASE
            WHEN l.kind = 'income' THEN 'income'
            WHEN l.kind IN ('expense', 'refund') THEN 'costs'
            WHEN l.kind = 'opening' THEN 'opened'
            WHEN l.amount < 0 AND b.repayments THEN 'repayments'
            ELSE 'transfers'
        END AS part,
        l.category_id,
        CASE WHEN b.type = 'tracking' THEN b.id END AS account_id,
        coalesce(b.type = 'onBudget' AND b.currency <> a.currency, 0) AS exchanged,
        l.kind = 'transfer' AND l.amount < 0 AS leaves,
        sum(l.amount) AS amount,
        count(*) FILTER (WHERE l.amount <> 0) AS lines
    FROM transactions t
    JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
    JOIN transaction_lines l ON l.transaction_id = t.id
    LEFT JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
    LEFT JOIN transactions ot ON ot.id = o.transaction_id
    LEFT JOIN accounts b ON b.id = ot.account_id
    WHERE t.date >= ?1 AND t.date < ?2
    GROUP BY 1, 2, 3, 4, 5, 6, 7";

/// The calculated interest of the repayments that left on-budget accounts in each month, and
/// whether one of them went to an account in another currency. The view `repayments` has the
/// entry that arrives. `CROSS JOIN` keeps the order, from the payments of the year to the view.
const REPAID_INTEREST: &str = "
    SELECT a.currency, substr(t.date, 1, 7) AS month, sum(r.interest) AS interest,
        max(b.currency <> a.currency) AS other
    FROM transactions t
    CROSS JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
    CROSS JOIN transaction_lines l ON l.transaction_id = t.id
        AND l.kind = 'transfer' AND l.amount < 0
    CROSS JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
    CROSS JOIN repayments r ON r.id = o.transaction_id
    CROSS JOIN accounts b ON b.id = r.account_id
    WHERE t.date >= ?1 AND t.date < ?2
    GROUP BY 1, 2";

/// The dashboard of a year.
#[utoipa::path(
    get, path = "/dashboard", tag = "dashboard", params(DashboardQuery),
    responses((status = 200, body = Dashboard), (status = "default", body = ErrorBody))
)]
pub async fn get_dashboard(
    State(db): State<Db>,
    Query(query): Query<DashboardQuery>,
) -> ApiResult<axum::Json<Dashboard>> {
    let year = query.year.unwrap_or(query.month.year());
    if !(1..=9999).contains(&year) {
        return Err(ApiError::invalid("year", "Choose a year from 1 to 9999."));
    }
    // One transaction, so that all parts fit together while someone adds entries.
    let mut tx = db.reader().begin().await?;
    let dashboard = dashboard(&mut tx, year, &query.month).await?;
    Ok(axum::Json(dashboard))
}

async fn dashboard(
    conn: &mut SqliteConnection,
    year: i32,
    current: &Month,
) -> sqlx::Result<Dashboard> {
    let (first_year, last_year) = entry_years(conn, current.year()).await?;
    let last: Option<String> = sqlx::query_scalar("SELECT max(date) FROM transactions")
        .fetch_one(&mut *conn)
        .await?;

    let from = format!("{year:04}-01-01");
    let to = format!("{:04}-01-01", year + 1);
    let parts: Vec<Part> = sqlx::query_as(PARTS)
        .bind(&from)
        .bind(&to)
        .fetch_all(&mut *conn)
        .await?;
    let starts: HashMap<Currency, Amount> = sqlx::query_as(
        "SELECT a.currency, sum(t.amount) FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
         WHERE t.date < ?1 GROUP BY a.currency",
    )
    .bind(&from)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .collect();

    // The latest entry of any account says until when months have started.
    let started = months_until(year, current, last.as_deref());
    let months = AverageMonths::read(conn).await?.of_year(year, current);
    let interest: HashMap<(Currency, Month), Amount> =
        sqlx::query_as::<_, (Currency, Month, Amount, bool)>(REPAID_INTEREST)
            .bind(&from)
            .bind(&to)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .filter(|(_, _, interest, other)| !other && *interest != Amount::ZERO)
            .map(|(currency, month, interest, _)| ((currency, month), interest))
            .collect();
    let accounts = Accounts::read(conn, &from, &to).await?;
    let currencies = Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let parts: Vec<&Part> = parts.iter().filter(|p| p.currency == currency).collect();
            let start = starts.get(&currency).copied().unwrap_or_default();
            let mut found = currency_year(currency, year, start, &parts, &started, months)?;
            for (index, row) in found.months.iter_mut().enumerate() {
                row.moves = moves(&parts, &row.month, |account| {
                    accounts.is_debt(account, index)
                });
                if let Some(interest) = interest.get(&(currency, row.month.clone())) {
                    row.repaid_interest = Some(*interest);
                    row.repaid_off = Some(row.columns.repayments.plus(interest.negated()));
                }
            }
            Some(found)
        })
        .collect();

    Ok(Dashboard {
        year,
        first_year,
        last_year,
        now: now(conn, &accounts, current).await?,
        currencies,
        wealth: wealth::of_year(conn, &accounts, year, (&from, &to), &started).await?,
    })
}

/// The first and the last year that can be shown: those with entries, and the current one.
pub async fn entry_years(conn: &mut SqliteConnection, this_year: i32) -> sqlx::Result<(i32, i32)> {
    let (first, last): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT min(date), max(date) FROM transactions")
            .fetch_one(conn)
            .await?;
    let year_of = |date: Option<String>| date.and_then(|d| d[..4].parse::<i32>().ok());
    Ok((
        year_of(first).map_or(this_year, |y| y.min(this_year)),
        year_of(last).map_or(this_year, |y| y.max(this_year)),
    ))
}

/// For each month of a year whether it is not after the current one, or not after a later entry.
fn months_until(year: i32, current: &Month, latest: Option<&str>) -> Vec<bool> {
    (1..=12)
        .map(|number| {
            let month = Month::of(year, number).expect("the year is checked");
            month <= *current
                || latest
                    .and_then(|d| Month::parse(&d[..7]))
                    .is_some_and(|l| month <= l)
        })
        .collect()
}

/// The moves of a month, those of a kind next to each other.
fn moves(parts: &[&Part], month: &Month, is_debt: impl Fn(i64) -> bool) -> Vec<Move> {
    let mut found = BTreeMap::<(MoveKind, Option<i64>), Amount>::new();
    let transfers = parts.iter().filter(|p| p.part == "transfers");
    for part in transfers.filter(|p| p.month == *month) {
        let kind = match part.account_id {
            Some(account) => match (is_debt(account), part.leaves) {
                (true, false) => MoveKind::Borrowed,
                (true, true) => MoveKind::PaidBack,
                (false, false) => MoveKind::From,
                (false, true) => MoveKind::To,
            },
            None if part.exchanged => MoveKind::Exchanged,
            None => MoveKind::OnItsWay,
        };
        let sum = found.entry((kind, part.account_id)).or_default();
        *sum = sum.plus(part.amount);
    }
    found
        .into_iter()
        .filter(|(_, amount)| *amount != Amount::ZERO)
        .map(|((kind, account_id), amount)| Move {
            kind,
            account_id,
            amount,
        })
        .collect()
}

/// The month of the first entry that counts as income, costs or repayments.
pub async fn first_counted(conn: &mut SqliteConnection) -> sqlx::Result<Option<Month>> {
    sqlx::query_scalar(
        "SELECT substr(t.date, 1, 7) FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
         JOIN transaction_lines l ON l.transaction_id = t.id
         WHERE l.kind IN ('income', 'expense', 'refund')
             OR (l.kind = 'transfer' AND l.amount < 0 AND EXISTS (
                 SELECT 1 FROM transaction_lines o
                 JOIN transactions ot ON ot.id = o.transaction_id
                 JOIN accounts b ON b.id = ot.account_id AND b.repayments
                 WHERE o.transfer_id = l.transfer_id AND o.id <> l.id))
         ORDER BY t.date LIMIT 1",
    )
    .fetch_optional(conn)
    .await
}

/// Which months count for an average per month: from the first one with income, costs or
/// repayments in any currency to the current one, or to the latest entry if that is later. Only
/// on-budget accounts count, so that a value stated ahead does not lower an average.
pub struct AverageMonths {
    first: Option<Month>,
    /// The date of the latest entry.
    latest: Option<String>,
}

impl AverageMonths {
    pub async fn read(conn: &mut SqliteConnection) -> sqlx::Result<Self> {
        let first = first_counted(conn).await?;
        let latest = sqlx::query_scalar(
            "SELECT t.date FROM transactions t
             JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
             ORDER BY t.date DESC LIMIT 1",
        )
        .fetch_optional(conn)
        .await?;
        Ok(Self { first, latest })
    }

    /// The number of months that count in a year from 1 to 9999, or `None` when none does.
    pub fn of_year(&self, year: i32, current: &Month) -> Option<i64> {
        let january = Month::of(year, 1).expect("the year is checked");
        let first = self.first.clone()?.max(january);
        let started = months_until(year, current, self.latest.as_deref());
        let last = started.iter().rposition(|s| *s)?;
        let last = Month::of(year, last as u32 + 1).expect("a month of the year");
        let count = first.until(&last) + 1;
        (count > 0).then_some(i64::from(count))
    }
}

fn currency_year(
    currency: Currency,
    year: i32,
    start: Amount,
    parts: &[&Part],
    started: &[bool],
    average_months: Option<i64>,
) -> Option<CurrencyYear> {
    let mut columns = [Columns::default(); 12];
    let mut lines = [0; 12];
    let mut income = BTreeMap::<i64, [Amount; 12]>::new();
    let mut costs = BTreeMap::<i64, [Amount; 12]>::new();
    let mut repaid = BTreeMap::<i64, [Amount; 12]>::new();
    for part in parts {
        let index = part.month.number() as usize - 1;
        let month = &mut columns[index];
        lines[index] += part.lines;
        let category = || part.category_id.expect("income and costs have a category");
        match part.part.as_str() {
            "income" => {
                month.income = month.income.plus(part.amount);
                let source = income.entry(category()).or_default();
                source[index] = source[index].plus(part.amount);
            }
            "costs" => {
                month.costs = month.costs.plus(part.amount.negated());
                let source = costs.entry(category()).or_default();
                source[index] = source[index].plus(part.amount.negated());
            }
            "repayments" => {
                let account = part.account_id.expect("repayments have an account");
                month.repayments = month.repayments.plus(part.amount.negated());
                let source = repaid.entry(account).or_default();
                source[index] = source[index].plus(part.amount.negated());
            }
            "transfers" => month.transfers = month.transfers.plus(part.amount),
            _ => month.opened = month.opened.plus(part.amount),
        }
    }
    if start == Amount::ZERO && lines.iter().all(|count| *count == 0) {
        return None;
    }

    let mut funds = start;
    let mut total = Columns::default();
    let months = columns
        .into_iter()
        .enumerate()
        .map(|(index, mut columns)| {
            columns.balance = columns
                .income
                .plus(columns.costs.negated())
                .plus(columns.repayments.negated());
            columns.change = columns.balance.plus(columns.transfers).plus(columns.opened);
            funds = funds.plus(columns.change);
            columns.funds = funds;
            total.change = total.change.plus(columns.change);
            total.income = total.income.plus(columns.income);
            total.costs = total.costs.plus(columns.costs);
            total.repayments = total.repayments.plus(columns.repayments);
            total.balance = total.balance.plus(columns.balance);
            total.transfers = total.transfers.plus(columns.transfers);
            total.opened = total.opened.plus(columns.opened);
            total.funds = funds;
            let started = started[index];
            MonthRow {
                month: Month::of(year, index as u32 + 1).expect("a month of the year"),
                started,
                in_use: started && (lines[index] > 0 || funds != Amount::ZERO),
                moves: vec![],
                repaid_interest: None,
                repaid_off: None,
                columns,
            }
        })
        .collect();

    let sources = |all: BTreeMap<i64, [Amount; 12]>| {
        let mut list: Vec<(i64, Series)> = all
            .into_iter()
            .map(|(id, months)| (id, series(months, average_months)))
            .collect();
        list.sort_by_key(|(_, series)| std::cmp::Reverse(series.total));
        list
    };
    let categories = |all| {
        let list = sources(all).into_iter();
        list.map(|(category_id, series)| Source {
            category_id,
            series,
        })
        .collect()
    };
    let sum = |pick: fn(&Columns) -> Amount| {
        series(
            std::array::from_fn(|index| pick(&columns[index])),
            average_months,
        )
    };
    Some(CurrencyYear {
        currency,
        start,
        months,
        total,
        income_sum: sum(|c| c.income),
        costs_sum: sum(|c| c.costs),
        repayments_sum: sum(|c| c.repayments),
        income: categories(income),
        costs: categories(costs),
        repayments: sources(repaid)
            .into_iter()
            .map(|(account_id, series)| Repaid { account_id, series })
            .collect(),
    })
}

fn series(months: [Amount; 12], average_months: Option<i64>) -> Series {
    let total = months.iter().fold(Amount::ZERO, |sum, m| sum.plus(*m));
    Series {
        months: months.to_vec(),
        total,
        average: average_months.map_or(Amount::ZERO, |count| total.divided(count)),
    }
}

async fn now(
    conn: &mut SqliteConnection,
    accounts: &Accounts,
    current: &Month,
) -> sqlx::Result<Vec<Now>> {
    let changes = wealth::changes(conn, current).await?;
    Ok(Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let balances = accounts.balances(currency)?;
            let (month_change, year_change) = changes.get(&currency).copied().unwrap_or_default();
            Some(Now {
                currency,
                funds: balances.funds,
                debts: balances.debts,
                assets: balances.assets,
                wealth: balances.funds.plus(balances.debts).plus(balances.assets),
                month_change,
                year_change,
            })
        })
        .collect())
}
