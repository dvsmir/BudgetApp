//! Planned income and planned savings of the budget, and what they leave to assign.
//!
//! Only the planned amounts are stored. A plan is no money: it changes no balance, no income
//! and no costs. Until the end of its month, planned income that did not arrive can be assigned,
//! and planned savings that were not moved yet are set apart.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, SqliteConnection};
use utoipa::ToSchema;

use crate::accounts::AccountType;
use crate::budget::started;
use crate::categories::CategoryType;
use crate::dashboard::first_counted;
use crate::date::Month;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::money::{Amount, Currency};

/// Averages are taken over this many complete months, or fewer when the ledger is younger.
const AVERAGE_MONTHS: i32 = 12;

/// The planned amounts of a month: income by category, or savings by account.
#[derive(Default, Serialize, ToSchema)]
pub struct Plans {
    planned: Amount,
    /// Income that was received, or money that was moved to savings.
    actual: Amount,
    /// Income that is still expected, or savings that are still to move. Zero in a month before
    /// the current one.
    open: Amount,
    /// Those with an amount or an average.
    rows: Vec<PlanRow>,
}

#[derive(Serialize, ToSchema)]
pub struct PlanRow {
    /// The income category or the savings account.
    id: i64,
    planned: Amount,
    actual: Amount,
    open: Amount,
    /// Per month, over the last 12 complete months. Not set when it is not above zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    average: Option<Amount>,
}

/// What an expense category usually takes in a month.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategoryAverage {
    category_id: i64,
    /// Per month, over the last 12 complete months. Above zero.
    average: Amount,
}

/// The complete months before the current one that averages are taken over.
pub struct Window {
    from: Month,
    to: Month,
    count: i64,
}

impl Window {
    /// `None` when there is no complete month yet.
    pub async fn before(
        conn: &mut SqliteConnection,
        current: &Month,
    ) -> sqlx::Result<Option<Self>> {
        let first = first_counted(conn).await?;
        Ok(first.and_then(|first| Self::since(&first, current)))
    }

    fn since(first: &Month, current: &Month) -> Option<Self> {
        let to = current.previous()?;
        let mut from = first.clone();
        for _ in 0..first.until(current).saturating_sub(AVERAGE_MONTHS) {
            from = from.next()?;
        }
        let count = i64::from(from.until(current));
        (count > 0).then_some(Self { from, to, count })
    }

    pub fn from(&self) -> &Month {
        &self.from
    }

    pub fn to(&self) -> &Month {
        &self.to
    }

    fn has(&self, month: &Month) -> bool {
        self.from <= *month && *month <= self.to
    }

    /// The average of a total, when it is above zero.
    fn average(&self, total: Amount) -> Option<Amount> {
        Some(total.divided(self.count)).filter(|average| average.is_positive())
    }

    pub fn category(&self, category_id: i64, total: Amount) -> Option<CategoryAverage> {
        self.average(total).map(|average| CategoryAverage {
            category_id,
            average,
        })
    }
}

/// What was planned for a category or an account in a month, and what happened.
#[derive(Clone, sqlx::FromRow)]
pub struct MonthOf {
    id: i64,
    currency: Currency,
    month: Month,
    planned: Amount,
    actual: Amount,
    /// Whether its plan counts. That of something archived does not.
    active: bool,
}

/// Income by category, currency and month: the viewed month `?1` and everything from `?2` on.
const INCOME: &str = "SELECT p.id, p.currency, p.month, sum(p.planned) AS planned,
        sum(p.actual) AS actual, NOT c.archived AS active
    FROM (
        SELECT category_id AS id, currency, month, amount AS planned, 0 AS actual
        FROM planned_income
        UNION ALL
        SELECT l.category_id, a.currency, substr(t.date, 1, 7), 0, l.amount
        FROM transaction_lines l
        JOIN transactions t ON t.id = l.transaction_id
        JOIN accounts a ON a.id = t.account_id
        WHERE l.kind = 'income'
    ) p JOIN categories c ON c.id = p.id
    WHERE p.month = ?1 OR p.month >= ?2
    GROUP BY p.id, p.currency, p.month";

/// Savings by account, currency and month. Moved is what left on-budget accounts in transfers
/// without a category. Money that comes back does not lower it.
const SAVINGS: &str = "SELECT p.id, p.currency, p.month, sum(p.planned) AS planned,
        sum(p.actual) AS actual, NOT s.archived AS active
    FROM (
        SELECT account_id AS id, currency, month, amount AS planned, 0 AS actual
        FROM planned_savings
        UNION ALL
        SELECT ot.account_id, a.currency, substr(t.date, 1, 7), 0, -l.amount
        FROM transfers f
        JOIN transaction_lines l ON l.transfer_id = f.id AND l.amount < 0
        JOIN transactions t ON t.id = l.transaction_id
        JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
        JOIN transaction_lines o ON o.transfer_id = f.id AND o.id <> l.id
        JOIN transactions ot ON ot.id = o.transaction_id
        WHERE f.category_id IS NULL
    ) p JOIN accounts s ON s.id = p.id AND s.type = 'tracking' AND NOT s.repayments
    WHERE p.month = ?1 OR p.month >= ?2
    GROUP BY p.id, p.currency, p.month";

/// Everything about plans that the budget of a month needs, in all currencies.
pub struct Planned {
    income: Vec<MonthOf>,
    savings: Vec<MonthOf>,
    /// Positive assignments of the months after the current one.
    later: Vec<(Currency, Month, Amount)>,
}

impl Planned {
    pub async fn load(
        conn: &mut SqliteConnection,
        month: &Month,
        current: &Month,
        window: Option<&Window>,
    ) -> sqlx::Result<Self> {
        let since = window.map_or(current, Window::from);
        let mut both = vec![];
        for query in [INCOME, SAVINGS] {
            let rows: Vec<MonthOf> = sqlx::query_as(query)
                .bind(month)
                .bind(since)
                .fetch_all(&mut *conn)
                .await?;
            both.push(rows);
        }
        let savings = both.pop().unwrap_or_default();
        let income = both.pop().unwrap_or_default();
        let later = sqlx::query_as(
            "SELECT currency, month, sum(amount) FROM budget_assignments
             WHERE month > ? AND amount > 0 GROUP BY currency, month",
        )
        .bind(current)
        .fetch_all(conn)
        .await?;
        Ok(Self {
            income,
            savings,
            later,
        })
    }

    pub fn income(&self, currency: Currency, months: &Months) -> Plans {
        plans(&self.income, currency, months)
    }

    pub fn savings(&self, currency: Currency, months: &Months) -> Plans {
        plans(&self.savings, currency, months)
    }

    /// What is left to assign, from what would be ready to assign without any plans.
    pub fn left(&self, currency: Currency, base: Amount, months: &Months) -> Left {
        let mut flows = BTreeMap::<Month, Flow>::new();
        let of = |rows: &[MonthOf]| -> Vec<(Month, Amount)> {
            rows.iter()
                .filter(|row| row.currency == currency && *months.current <= row.month)
                .map(|row| (row.month.clone(), row.open(months.current)))
                .filter(|(_, open)| *open != Amount::ZERO)
                .collect()
        };
        for (month, open) in of(&self.income) {
            let flow = flows.entry(month).or_default();
            flow.expected = flow.expected.plus(open);
        }
        for (month, open) in of(&self.savings) {
            let flow = flows.entry(month).or_default();
            flow.to_move = flow.to_move.plus(open);
        }
        for (_, month, amount) in self.later.iter().filter(|later| later.0 == currency) {
            flows.entry(month.clone()).or_default().assigned = *amount;
        }
        left(base, &flows, months)
    }
}

/// The month that is viewed, the current one, and the months of averages.
pub struct Months<'a> {
    pub viewed: &'a Month,
    pub current: &'a Month,
    pub window: Option<&'a Window>,
}

impl MonthOf {
    /// What of the plan is still to come.
    fn open(&self, current: &Month) -> Amount {
        if !self.active || self.month < *current {
            return Amount::ZERO;
        }
        let rest = self.planned.plus(self.actual.negated());
        rest.max(Amount::ZERO).min(self.planned)
    }
}

fn plans(all: &[MonthOf], currency: Currency, months: &Months) -> Plans {
    // The viewed month, the total of the months of averages, and whether plans count, by id.
    let mut by_id = BTreeMap::<i64, (Option<&MonthOf>, Amount, bool)>::new();
    for row in all.iter().filter(|row| row.currency == currency) {
        let found = by_id
            .entry(row.id)
            .or_insert((None, Amount::ZERO, row.active));
        if row.month == *months.viewed {
            found.0 = Some(row);
        }
        if months.window.is_some_and(|window| window.has(&row.month)) {
            found.1 = found.1.plus(row.actual);
        }
    }
    let mut plans = Plans::default();
    for (id, (viewed, total, active)) in by_id {
        let average = months
            .window
            .and_then(|window| window.average(total))
            .filter(|_| active);
        let (planned, actual, open) = viewed.map_or_else(Default::default, |row| {
            (row.planned, row.actual, row.open(months.current))
        });
        if average.is_none() && planned == Amount::ZERO && actual == Amount::ZERO {
            continue;
        }
        plans.planned = plans.planned.plus(planned);
        plans.actual = plans.actual.plus(actual);
        plans.open = plans.open.plus(open);
        plans.rows.push(PlanRow {
            id,
            planned,
            actual,
            open,
            average,
        });
    }
    plans
}

/// What the plans and assignments of a month from the current one on do.
#[derive(Clone, Copy, Default)]
struct Flow {
    expected: Amount,
    to_move: Amount,
    /// Positive assignments, only of months after the current one.
    assigned: Amount,
}

#[derive(Debug, PartialEq)]
pub struct Left {
    /// Money that is there and has no job. Negative when more is assigned than there is and
    /// will be.
    pub ready: Amount,
    /// What the viewed month still has to assign when all plans come true.
    pub to_assign: Amount,
    /// Assigned money that planned income of the current month has yet to bring.
    pub waiting: Amount,
}

fn left(base: Amount, flows: &BTreeMap<Month, Flow>, months: &Months) -> Left {
    let to_assign = left_in(base, flows, months.viewed.max(months.current));
    let now = left_in(base, flows, months.current);
    let expected = flows
        .get(months.current)
        .map(|flow| flow.expected)
        .unwrap_or_default();
    let own = now.plus(expected.negated());
    let (ready, waiting) = if !own.is_negative() {
        (own, Amount::ZERO)
    } else if now.is_negative() {
        (now, Amount::ZERO)
    } else {
        (Amount::ZERO, own.abs())
    };
    Left {
        ready,
        to_assign,
        waiting,
    }
}

/// What is left in a month: the smallest amount that is free at the end of it or of any later
/// month, so that a later month which needs more than it gets has its money reserved.
///
/// What is assigned later is still free before. Only positive assignments are: a negative one
/// gives back money that is there already.
fn left_in(base: Amount, flows: &BTreeMap<Month, Flow>, month: &Month) -> Amount {
    let mut free = flows
        .values()
        .fold(base, |free, flow| free.plus(flow.assigned));
    let mut left = None::<Amount>;
    for (at, flow) in flows {
        if at > month {
            // The end of the month before, which has nothing new since the last one.
            left = Some(left.map_or(free, |left| left.min(free)));
        }
        free = free
            .plus(flow.expected)
            .plus(flow.to_move.negated())
            .plus(flow.assigned.negated());
    }
    left.map_or(free, |left| left.min(free))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlannedIncomeInput {
    category_id: i64,
    currency: Currency,
    month: Month,
    /// New amount, not negative. Zero removes the plan.
    amount: Amount,
    /// The amount that the user saw.
    expected: Amount,
}

/// Set the income that is planned for a category in a month.
#[utoipa::path(
    put, path = "/budget/planned-income", tag = "budget", request_body = PlannedIncomeInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn set_planned_income(
    State(db): State<Db>,
    Json(input): Json<PlannedIncomeInput>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    started(&mut tx, &input.month).await?;
    let found: Option<(String, CategoryType, bool)> =
        sqlx::query_as("SELECT name, type, archived FROM categories WHERE id = ?")
            .bind(input.category_id)
            .fetch_optional(&mut *tx)
            .await?;
    let problem = match found {
        Some((_, CategoryType::Income, false)) => None,
        Some((name, CategoryType::Income, true)) => {
            Some(format!("{name} is archived. Restore it first."))
        }
        Some((name, CategoryType::Expense, _)) => Some(format!(
            "{name} is an expense category. Income is planned for income categories."
        )),
        None => Some("This category does not exist.".into()),
    };
    if let Some(problem) = problem {
        return Err(ApiError::invalid("categoryId", problem));
    }
    let place = (input.category_id, input.currency, &input.month);
    set(&mut tx, INCOME_TABLE, place, input.amount, input.expected).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlannedSavingsInput {
    account_id: i64,
    /// Currency of the money that leaves the on-budget account.
    currency: Currency,
    month: Month,
    /// New amount, not negative. Zero removes the plan.
    amount: Amount,
    /// The amount that the user saw.
    expected: Amount,
}

/// Set how much is planned to be moved to a savings account in a month.
#[utoipa::path(
    put, path = "/budget/planned-savings", tag = "budget", request_body = PlannedSavingsInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn set_planned_savings(
    State(db): State<Db>,
    Json(input): Json<PlannedSavingsInput>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    started(&mut tx, &input.month).await?;
    let found: Option<(String, AccountType, bool, bool)> =
        sqlx::query_as("SELECT name, type, repayments, archived FROM accounts WHERE id = ?")
            .bind(input.account_id)
            .fetch_optional(&mut *tx)
            .await?;
    let problem = match found {
        Some((_, AccountType::Tracking, false, false)) => None,
        Some((name, AccountType::OnBudget, ..)) => Some(format!(
            "{name} is an on-budget account. Savings are planned for tracking accounts."
        )),
        Some((name, _, true, _)) => Some(format!(
            "{name} has regular repayments. Assign their money to a category."
        )),
        Some((name, ..)) => Some(format!("{name} is archived. Restore it first.")),
        None => Some("This account does not exist.".into()),
    };
    if let Some(problem) = problem {
        return Err(ApiError::invalid("accountId", problem));
    }
    let place = (input.account_id, input.currency, &input.month);
    set(&mut tx, SAVINGS_TABLE, place, input.amount, input.expected).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A table of planned amounts, and its column that says what they are for.
type Table = (&'static str, &'static str);
const INCOME_TABLE: Table = ("planned_income", "category_id");
const SAVINGS_TABLE: Table = ("planned_savings", "account_id");

/// Replaces a planned amount, unless it is no longer the one that the user saw. Zero is stored
/// as no plan.
async fn set(
    conn: &mut SqliteConnection,
    (table, column): Table,
    (id, currency, month): (i64, Currency, &Month),
    amount: Amount,
    expected: Amount,
) -> ApiResult<()> {
    if amount.is_negative() {
        let message = "The amount must not be negative.";
        return Err(ApiError::invalid("amount", message));
    }
    if !amount.within_limit() {
        return Err(ApiError::invalid("amount", "The amount is too large."));
    }
    let of = format!("FROM {table} WHERE {column} = ? AND currency = ? AND month = ?");
    let current: Option<Amount> = sqlx::query_scalar(AssertSqlSafe(format!("SELECT amount {of}")))
        .bind(id)
        .bind(currency)
        .bind(month)
        .fetch_optional(&mut *conn)
        .await?;
    if current.unwrap_or_default() != expected {
        return Err(ApiError::VersionConflict);
    }
    sqlx::query(AssertSqlSafe(format!("DELETE {of}")))
        .bind(id)
        .bind(currency)
        .bind(month)
        .execute(&mut *conn)
        .await?;
    if amount != Amount::ZERO {
        let insert =
            format!("INSERT INTO {table} ({column}, currency, month, amount) VALUES (?, ?, ?, ?)");
        sqlx::query(AssertSqlSafe(insert))
            .bind(id)
            .bind(currency)
            .bind(month)
            .bind(amount)
            .execute(conn)
            .await?;
    }
    Ok(())
}

/// The first month that has a plan.
pub async fn earliest(conn: &mut SqliteConnection) -> sqlx::Result<Option<Month>> {
    sqlx::query_scalar(
        "SELECT min(month) FROM
             (SELECT month FROM planned_income UNION ALL SELECT month FROM planned_savings)",
    )
    .fetch_one(conn)
    .await
}

/// Planned income that can be copied into a month: of the previous month, for categories that
/// are not archived and have no plan in the month yet.
macro_rules! copyable_income {
    () => {
        "FROM planned_income p JOIN categories c ON c.id = p.category_id
         WHERE p.month = ?1 AND p.currency = ?2 AND NOT c.archived
             AND NOT EXISTS (SELECT 1 FROM planned_income b
                 WHERE (b.category_id, b.currency, b.month) = (p.category_id, p.currency, ?3))"
    };
}

/// The same for planned savings, whose accounts must also have no regular repayments.
macro_rules! copyable_savings {
    () => {
        "FROM planned_savings p JOIN accounts a ON a.id = p.account_id
         WHERE p.month = ?1 AND p.currency = ?2 AND NOT a.archived AND NOT a.repayments
             AND NOT EXISTS (SELECT 1 FROM planned_savings b
                 WHERE (b.account_id, b.currency, b.month) = (p.account_id, p.currency, ?3))"
    };
}

/// The planned income and savings that copying the previous month would add.
pub async fn copyable(
    conn: &mut SqliteConnection,
    month: &Month,
    currency: Currency,
) -> sqlx::Result<(Amount, Amount)> {
    let mut sums = [Amount::ZERO; 2];
    for (sum, query) in sums.iter_mut().zip([
        concat!("SELECT coalesce(sum(p.amount), 0) ", copyable_income!()),
        concat!("SELECT coalesce(sum(p.amount), 0) ", copyable_savings!()),
    ]) {
        *sum = sqlx::query_scalar(query)
            .bind(month.previous())
            .bind(currency)
            .bind(month)
            .fetch_one(&mut *conn)
            .await?;
    }
    Ok(sums.into())
}

/// Copies the plans of the previous month. Existing plans are kept.
pub async fn copy(
    conn: &mut SqliteConnection,
    month: &Month,
    currency: Currency,
) -> sqlx::Result<()> {
    for query in [
        concat!(
            "INSERT INTO planned_income (category_id, currency, month, amount)
             SELECT p.category_id, p.currency, ?3, p.amount ",
            copyable_income!()
        ),
        concat!(
            "INSERT INTO planned_savings (account_id, currency, month, amount)
             SELECT p.account_id, p.currency, ?3, p.amount ",
            copyable_savings!()
        ),
    ] {
        sqlx::query(query)
            .bind(month.previous())
            .bind(currency)
            .bind(month)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(text: &str) -> Month {
        Month::parse(text).unwrap()
    }

    fn euros(amount: i64) -> Amount {
        Amount::from_minor(amount * 100)
    }

    /// Ready to assign, what is left in the viewed month, and what waits, in whole euros. It is
    /// December 2026. Flows are the expected income, savings to move and later assignments.
    fn result(base: i64, flows: &[(&str, [i64; 3])], viewed: &str) -> [i64; 3] {
        let flows = flows
            .iter()
            .map(|(at, [expected, to_move, assigned])| {
                let flow = Flow {
                    expected: euros(*expected),
                    to_move: euros(*to_move),
                    assigned: euros(*assigned),
                };
                (month(at), flow)
            })
            .collect();
        let months = Months {
            viewed: &month(viewed),
            current: &month("2026-12"),
            window: None,
        };
        let left = left(euros(base), &flows, &months);
        [left.ready, left.to_assign, left.waiting].map(|amount| amount.minor() / 100)
    }

    #[test]
    fn without_plans_nothing_changes() {
        for base in [1000, 0, -100] {
            for viewed in ["2026-10", "2026-12", "2027-01", "2027-05"] {
                assert_eq!(result(base, &[], viewed), [base, base, 0]);
                // 60 are assigned in January, and 40 in April.
                let later = [("2027-01", [0, 0, 60]), ("2027-04", [0, 0, 40])];
                assert_eq!(result(base, &later, viewed), [base, base, 0]);
            }
        }
    }

    #[test]
    fn a_coming_month_uses_its_own_income_first() {
        // 1000 are ready, March gets 3000, and 2800 of them are assigned.
        let flows = [("2027-03", [3000, 0, 2800])];
        for viewed in ["2026-11", "2026-12", "2027-01", "2027-02"] {
            assert_eq!(result(-1800, &flows, viewed), [1000, 1000, 0], "{viewed}");
        }
        for viewed in ["2027-03", "2027-04", "2028-01"] {
            assert_eq!(result(-1800, &flows, viewed), [1000, 1200, 0], "{viewed}");
        }
    }

    #[test]
    fn a_month_that_needs_more_reserves_money_before() {
        let flows = [("2027-03", [3000, 0, 3500])];
        for viewed in ["2026-12", "2027-01", "2027-02", "2027-03", "2027-06"] {
            assert_eq!(result(-2500, &flows, viewed), [500, 500, 0], "{viewed}");
        }
        // April would have money, but it comes too late for March.
        let flows = [("2027-03", [3000, 0, 3500]), ("2027-04", [900, 0, 0])];
        assert_eq!(result(-2500, &flows, "2027-03"), [500, 500, 0]);
        assert_eq!(result(-2500, &flows, "2027-04"), [500, 1400, 0]);
    }

    #[test]
    fn income_of_this_month_can_be_assigned_but_is_no_money_yet() {
        // 1000 are there, and 3000 are planned.
        let flows = [("2026-12", [3000, 0, 0])];
        assert_eq!(result(1000, &flows, "2026-12"), [1000, 4000, 0]);
        // 2500 are assigned, and then 4100, which is 100 too much.
        assert_eq!(result(-1500, &flows, "2026-12"), [0, 1500, 1500]);
        assert_eq!(result(-3100, &flows, "2026-12"), [-100, -100, 0]);
        // The income arrives.
        assert_eq!(result(1500, &[], "2026-12"), [1500, 1500, 0]);
    }

    #[test]
    fn savings_are_set_apart() {
        let flows = [("2026-12", [0, 300, 0])];
        assert_eq!(result(1000, &flows, "2026-12"), [700, 700, 0]);
        // Those of January come out of its income, as far as it is enough.
        let enough = [("2027-01", [3000, 300, 0])];
        assert_eq!(result(1000, &enough, "2026-12"), [1000, 1000, 0]);
        assert_eq!(result(1000, &enough, "2027-01"), [1000, 3700, 0]);
        let short = [("2027-01", [200, 300, 0])];
        assert_eq!(result(1000, &short, "2026-12"), [900, 900, 0]);
    }

    #[test]
    fn what_is_open_of_a_plan() {
        let open = |planned, actual, at: &str, active| {
            let row = MonthOf {
                id: 1,
                currency: Currency::Eur,
                month: month(at),
                planned: euros(planned),
                actual: euros(actual),
                active,
            };
            row.open(&month("2026-12")).minor() / 100
        };
        assert_eq!(open(3000, 0, "2026-12", true), 3000);
        assert_eq!(open(3000, 2900, "2026-12", true), 100);
        assert_eq!(open(3000, 3200, "2026-12", true), 0);
        assert_eq!(open(3000, -50, "2027-01", true), 3000);
        assert_eq!(open(500, 0, "2026-11", true), 0);
        assert_eq!(open(500, 0, "2026-12", false), 0);
    }

    #[test]
    fn averages_are_over_complete_months() {
        let window = |first: &str, current: &str| {
            Window::since(&month(first), &month(current)).map(|w| (w.from, w.to, w.count))
        };
        assert_eq!(
            window("2020-01", "2026-12"),
            Some((month("2025-12"), month("2026-11"), 12))
        );
        assert_eq!(
            window("2026-10", "2026-12"),
            Some((month("2026-10"), month("2026-11"), 2))
        );
        assert_eq!(window("2026-12", "2026-12"), None);
        assert_eq!(window("2027-02", "2026-12"), None);
    }
}
