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
//! The section Investments and interest has a row per tracking account. Its lines are only an
//! opening balance, transfers, value updates and the calculated interest of repayments, which
//! the view `ledger_lines` adds, so for each row
//! `end = start + transfers + interest + dividend + costs + market`.

use std::collections::{BTreeMap, HashMap};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::accounts::AccountType;
use crate::date::Month;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Query;
use crate::money::{Amount, Currency};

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
    /// Tracking accounts in the year, per currency. Empty when there are none.
    investments: Vec<Investments>,
}

/// The tracking accounts of one currency in the year, sorted by name.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Investments {
    currency: Currency,
    rows: Vec<Investment>,
    /// The sum of the rows in each column.
    total: InvestmentColumns,
}

/// A tracking account with entries in the year, or a balance other than zero at its start or end.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Investment {
    account_id: i64,
    name: String,
    archived: bool,
    #[serde(flatten)]
    columns: InvestmentColumns,
}

#[derive(Clone, Copy, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InvestmentColumns {
    /// The balance at the end of the previous year, with the opening balance when the account
    /// was opened in the year.
    start: Amount,
    /// The account's sides of transfers in the year.
    transfers: Amount,
    /// Value updates of the year by reason. Interest has the calculated interest of repayments too.
    interest: Amount,
    dividend: Amount,
    costs: Amount,
    market: Amount,
    /// The balance at the end of the year: start, transfers and result together.
    end: Amount,
    /// Interest, dividend, costs and market together.
    result: Amount,
}

impl InvestmentColumns {
    fn plus(self, other: Self) -> Self {
        Self {
            start: self.start.plus(other.start),
            transfers: self.transfers.plus(other.transfers),
            interest: self.interest.plus(other.interest),
            dividend: self.dividend.plus(other.dividend),
            costs: self.costs.plus(other.costs),
            market: self.market.plus(other.market),
            end: self.end.plus(other.end),
            result: self.result.plus(other.result),
        }
    }
}

#[derive(sqlx::FromRow)]
struct InvestmentRow {
    account_id: i64,
    name: String,
    currency: Currency,
    archived: bool,
    start: Amount,
    transfers: Amount,
    interest: Amount,
    dividend: Amount,
    costs: Amount,
    market: Amount,
    /// Lines dated in the year.
    lines: i64,
}

/// The columns of each tracking account for the year from `?1` to before `?2`.
const INVESTMENTS: &str = "
    SELECT a.id AS account_id, a.name, a.currency, a.archived,
        coalesce(sum(l.amount) FILTER (
            WHERE l.date < ?1 OR (l.kind = 'opening' AND l.date < ?2)), 0) AS start,
        coalesce(sum(l.amount) FILTER (
            WHERE l.kind = 'transfer' AND l.date >= ?1 AND l.date < ?2), 0) AS transfers,
        coalesce(sum(l.amount) FILTER (
            WHERE l.reason = 'interest' AND l.date >= ?1 AND l.date < ?2), 0) AS interest,
        coalesce(sum(l.amount) FILTER (
            WHERE l.reason = 'dividend' AND l.date >= ?1 AND l.date < ?2), 0) AS dividend,
        coalesce(sum(l.amount) FILTER (
            WHERE l.reason = 'costs' AND l.date >= ?1 AND l.date < ?2), 0) AS costs,
        coalesce(sum(l.amount) FILTER (
            WHERE l.reason = 'market' AND l.date >= ?1 AND l.date < ?2), 0) AS market,
        count(*) FILTER (WHERE l.date >= ?1 AND l.date < ?2) AS lines
    FROM accounts a
    JOIN ledger_lines l ON l.account_id = a.id
    WHERE a.type = 'tracking'
    GROUP BY a.id
    ORDER BY a.name_key, a.id";

async fn investments(
    conn: &mut SqliteConnection,
    from: &str,
    to: &str,
) -> sqlx::Result<Vec<Investments>> {
    let found: Vec<InvestmentRow> = sqlx::query_as(INVESTMENTS)
        .bind(from)
        .bind(to)
        .fetch_all(conn)
        .await?;
    let rows: Vec<(Currency, Investment)> = found
        .into_iter()
        .filter_map(|r| {
            let result = [r.interest, r.dividend, r.costs]
                .into_iter()
                .fold(r.market, Amount::plus);
            let end = r.start.plus(r.transfers).plus(result);
            let listed = r.lines > 0 || r.start != Amount::ZERO || end != Amount::ZERO;
            let columns = InvestmentColumns {
                start: r.start,
                transfers: r.transfers,
                interest: r.interest,
                dividend: r.dividend,
                costs: r.costs,
                market: r.market,
                end,
                result,
            };
            listed.then_some((
                r.currency,
                Investment {
                    account_id: r.account_id,
                    name: r.name,
                    archived: r.archived,
                    columns,
                },
            ))
        })
        .collect();
    let mut sections = vec![];
    let mut rows = rows;
    for currency in Currency::ALL {
        let (mine, rest): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(c, _)| *c == currency);
        rows = rest;
        if mine.is_empty() {
            continue;
        }
        let rows: Vec<Investment> = mine.into_iter().map(|(_, row)| row).collect();
        let total = rows.iter().fold(InvestmentColumns::default(), |sum, row| {
            sum.plus(row.columns)
        });
        sections.push(Investments {
            currency,
            rows,
            total,
        });
    }
    Ok(sections)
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
    /// False for a month after the current one, unless it or a later month has an entry in an
    /// on-budget account. Such a month has no amounts.
    started: bool,
    /// Whether the month has entries in this currency or funds at its end.
    in_use: bool,
    #[serde(flatten)]
    columns: Columns,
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
    /// Set for repayments, and only for them.
    account_id: Option<i64>,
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
        CASE WHEN l.amount < 0 AND b.repayments THEN b.id END AS account_id,
        sum(l.amount) AS amount,
        count(*) FILTER (WHERE l.amount <> 0) AS lines
    FROM transactions t
    JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
    JOIN transaction_lines l ON l.transaction_id = t.id
    LEFT JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
    LEFT JOIN transactions ot ON ot.id = o.transaction_id
    LEFT JOIN accounts b ON b.id = ot.account_id
    WHERE t.date >= ?1 AND t.date < ?2
    GROUP BY 1, 2, 3, 4, 5";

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
    let (first, last): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT min(date), max(date) FROM transactions")
            .fetch_one(&mut *conn)
            .await?;
    let year_of = |date: Option<String>| date.and_then(|d| d[..4].parse::<i32>().ok());
    let this_year = current.year();
    let first_year = year_of(first).map_or(this_year, |y| y.min(this_year));
    let last_year = year_of(last).map_or(this_year, |y| y.max(this_year));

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

    // The latest entry of an on-budget account says until when months have started.
    let latest: Option<Month> = sqlx::query_scalar(
        "SELECT substr(t.date, 1, 7) FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
         ORDER BY t.date DESC LIMIT 1",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let started: Vec<bool> = (1..=12)
        .map(|number| {
            let month = Month::of(year, number).expect("the year is checked");
            month <= *current || latest.as_ref().is_some_and(|latest| month <= *latest)
        })
        .collect();

    let months = average_months(conn, year, &started).await?;
    let currencies = Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let parts: Vec<&Part> = parts.iter().filter(|p| p.currency == currency).collect();
            let start = starts.get(&currency).copied().unwrap_or_default();
            currency_year(currency, year, start, &parts, &started, months)
        })
        .collect();

    Ok(Dashboard {
        year,
        first_year,
        last_year,
        now: now(conn).await?,
        currencies,
        investments: investments(conn, &from, &to).await?,
    })
}

/// The number of months that averages are taken over, or `None` when the year has no income,
/// costs or repayments in any currency.
async fn average_months(
    conn: &mut SqliteConnection,
    year: i32,
    started: &[bool],
) -> sqlx::Result<Option<i64>> {
    // The first entry that counts as income, costs or repayments on the dashboard.
    let first: Option<Month> = sqlx::query_scalar(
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
    .await?;
    let january = Month::of(year, 1).expect("the year is checked");
    let Some(first) = first.map(|first| first.max(january)) else {
        return Ok(None);
    };
    let Some(last) = started.iter().rposition(|s| *s) else {
        return Ok(None);
    };
    let last = Month::of(year, last as u32 + 1).expect("a month of the year");
    let count = first.until(&last) + 1;
    Ok((count > 0).then_some(i64::from(count)))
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

async fn now(conn: &mut SqliteConnection) -> sqlx::Result<Vec<Now>> {
    let accounts: Vec<(Currency, AccountType, bool, Amount)> = sqlx::query_as(
        "SELECT a.currency, a.type, a.archived, coalesce(sum(l.amount), 0)
         FROM accounts a LEFT JOIN ledger_lines l ON l.account_id = a.id
         GROUP BY a.id",
    )
    .fetch_all(conn)
    .await?;
    let now = Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let mine = || accounts.iter().filter(move |a| a.0 == currency);
            if !mine().any(|a| !a.2 || a.3 != Amount::ZERO) {
                return None;
            }
            let sum = |wanted: fn(&AccountType, Amount) -> bool| {
                mine()
                    .filter(|a| wanted(&a.1, a.3))
                    .fold(Amount::ZERO, |sum, a| sum.plus(a.3))
            };
            Some(Now {
                currency,
                funds: sum(|t, _| *t == AccountType::OnBudget),
                debts: sum(|t, b| *t == AccountType::Tracking && b.is_negative()),
                assets: sum(|t, b| *t == AccountType::Tracking && b.is_positive()),
            })
        })
        .collect();
    Ok(now)
}
