//! The zero-based budget: money assigned to categories by month, separately for each currency.
//!
//! Only assignments are stored. Everything else is calculated from them and from the entries:
//!
//! - A category's available money is the sum of its assignments and of everything that its
//!   expenses, refunds and transfers did since the first budget month.
//! - Ready to Assign is what on-budget accounts hold beyond the available money of all categories.
//!   Plans for income and savings change it as `plans.rs` describes.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::categories::CategoryType;
use crate::date::Month;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Json, Query};
use crate::money::{Amount, Currency, Money};
use crate::plans::{self, CategoryAverage, Left, Months, Planned, Plans, Window};

/// Everything that changes the available money of a category: assignments, expenses and refunds,
/// and the on-budget sides of transfers that have a category.
macro_rules! changes {
    () => {
        "WITH changes AS (
             SELECT category_id, currency, month, amount AS assigned, 0 AS spending, 0 AS moved
             FROM budget_assignments
             UNION ALL
             SELECT l.category_id, a.currency, substr(t.date, 1, 7), 0, l.amount, 0
             FROM transaction_lines l
             JOIN transactions t ON t.id = l.transaction_id
             JOIN accounts a ON a.id = t.account_id
             WHERE l.kind IN ('expense', 'refund')
             UNION ALL
             SELECT f.category_id, a.currency, substr(t.date, 1, 7), 0, 0, l.amount
             FROM transfers f
             JOIN transaction_lines l ON l.transfer_id = f.id
             JOIN transactions t ON t.id = l.transaction_id
             JOIN accounts a ON a.id = t.account_id
             WHERE f.category_id IS NOT NULL AND a.type = 'onBudget'
         ) "
    };
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    /// When budgeting starts. Not set until a user chooses it.
    first_month: Option<Month>,
    /// Empty before the first month.
    currencies: Vec<CurrencyBudget>,
}

/// The budget of one month in one currency. Currencies are never added together.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyBudget {
    currency: Currency,
    /// Money in on-budget accounts without a job, the same in every month. Savings that are still
    /// to move are taken off. Negative when more is assigned than there is and planned income of
    /// this month will bring.
    ready_to_assign: Amount,
    /// What this month still has to assign when all plans come true. The same as
    /// `ready_to_assign` without plans.
    left_to_assign: Amount,
    /// Part of the assigned money that waits for planned income of the current month.
    waiting: Amount,
    /// Part of the money that is assigned in months after this one.
    assigned_later: Amount,
    /// Sum of what overspent categories lack in this month. Not negative.
    overspent: Amount,
    copyable: Copyable,
    /// Planned and received income, by category.
    income: Plans,
    /// Planned savings and what was moved, by tracking account.
    savings: Plans,
    /// Totals of the groups that have categories listed below.
    groups: Vec<GroupBudget>,
    /// Categories that were ever used in this currency. All others have zero everywhere.
    categories: Vec<CategoryBudget>,
    /// What expense categories usually take.
    averages: Vec<CategoryAverage>,
}

/// What copying the previous month would add.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Copyable {
    assigned: Amount,
    income: Amount,
    savings: Amount,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupBudget {
    /// Not set for categories without a group.
    group_id: Option<i64>,
    #[serde(flatten)]
    amounts: Amounts,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategoryBudget {
    category_id: i64,
    #[serde(flatten)]
    amounts: Amounts,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, sqlx::FromRow, ToSchema)]
pub struct Amounts {
    /// Available at the end of the previous month.
    before: Amount,
    assigned: Amount,
    /// Refunds minus expenses, so normally negative.
    spending: Amount,
    /// What transfers with this category brought in or took out.
    moved: Amount,
    /// `spending` and `moved` together.
    activity: Amount,
    /// `before`, `assigned` and `activity` together. Negative when overspent.
    available: Amount,
}

impl Amounts {
    fn add(&mut self, other: &Self) {
        self.before = self.before.plus(other.before);
        self.assigned = self.assigned.plus(other.assigned);
        self.spending = self.spending.plus(other.spending);
        self.moved = self.moved.plus(other.moved);
        self.activity = self.activity.plus(other.activity);
        self.available = self.available.plus(other.available);
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    category_id: i64,
    group_id: Option<i64>,
    archived: bool,
    currency: Currency,
    #[sqlx(flatten)]
    amounts: Amounts,
    assigned_later: Amount,
    /// Available with all recorded months included.
    total: Amount,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct MonthQuery {
    month: Month,
    /// The month that it is now for the user. Plans of earlier months no longer count.
    current_month: Month,
}

async fn first_month(conn: &mut SqliteConnection) -> sqlx::Result<Option<Month>> {
    sqlx::query_scalar("SELECT first_month FROM budget_settings")
        .fetch_optional(conn)
        .await
}

/// The first month, or an error when budgeting starts later than `month` or not at all.
pub async fn started(conn: &mut SqliteConnection, month: &Month) -> ApiResult<Month> {
    let problem = match first_month(conn).await? {
        Some(first) if *month >= first => return Ok(first),
        Some(first) => format!("Budgeting starts in {first}."),
        None => "Choose first when budgeting starts.".into(),
    };
    Err(ApiError::invalid("month", problem))
}

async fn rows(conn: &mut SqliteConnection, first: &Month, month: &Month) -> sqlx::Result<Vec<Row>> {
    sqlx::query_as(concat!(
        changes!(),
        "SELECT c.id AS category_id, c.group_id, c.archived, currency,
             coalesce(sum(assigned + spending + moved) FILTER (WHERE month < ?2), 0) AS before,
             coalesce(sum(assigned) FILTER (WHERE month = ?2), 0) AS assigned,
             coalesce(sum(spending) FILTER (WHERE month = ?2), 0) AS spending,
             coalesce(sum(moved) FILTER (WHERE month = ?2), 0) AS moved,
             coalesce(sum(spending + moved) FILTER (WHERE month = ?2), 0) AS activity,
             coalesce(sum(assigned + spending + moved) FILTER (WHERE month <= ?2), 0) AS available,
             coalesce(sum(assigned) FILTER (WHERE month > ?2), 0) AS assigned_later,
             sum(assigned + spending + moved) AS total
         FROM changes JOIN categories c ON c.id = changes.category_id
         WHERE month >= ?1
         GROUP BY c.id, currency"
    ))
    .bind(first)
    .bind(month)
    .fetch_all(conn)
    .await
}

/// Balances of on-budget accounts. Currencies without such an account are missing.
async fn balances(conn: &mut SqliteConnection) -> sqlx::Result<HashMap<Currency, Amount>> {
    let all: Vec<(Currency, Amount)> = sqlx::query_as(
        "SELECT a.currency, coalesce(sum(t.amount), 0)
         FROM accounts a LEFT JOIN transactions t ON t.account_id = a.id
         WHERE a.type = 'onBudget' GROUP BY a.currency",
    )
    .fetch_all(conn)
    .await?;
    Ok(all.into_iter().collect())
}

/// What on-budget accounts hold beyond the available money of all categories in a currency.
fn ready(balance: Option<&Amount>, rows: &[&Row]) -> Amount {
    let balance = balance.copied().unwrap_or_default();
    rows.iter()
        .fold(balance, |rest, row| rest.plus(row.total.negated()))
}

/// The budget of a month in every currency that has an on-budget account.
#[utoipa::path(
    get, path = "/budget", tag = "budget", params(MonthQuery),
    responses((status = 200, body = Budget), (status = "default", body = ErrorBody))
)]
pub async fn get_budget(
    State(db): State<Db>,
    Query(MonthQuery {
        month,
        current_month,
    }): Query<MonthQuery>,
) -> ApiResult<axum::Json<Budget>> {
    // One transaction, so that balances and categories fit together.
    let mut tx = db.reader().begin().await?;
    let first_month = first_month(&mut tx).await?;
    let mut currencies = vec![];
    if let Some(first) = first_month.as_ref().filter(|first| month >= **first) {
        let all = rows(&mut tx, first, &month).await?;
        let balances = balances(&mut tx).await?;
        let window = Window::before(&mut tx, &current_month).await?;
        let months = Months {
            viewed: &month,
            current: &current_month,
            window: window.as_ref(),
        };
        let planned = Planned::load(&mut tx, &month, &current_month, window.as_ref()).await?;
        let usual = usual(&mut tx, window.as_ref()).await?;
        for currency in Currency::ALL {
            let rows: Vec<&Row> = all.iter().filter(|r| r.currency == currency).collect();
            let balance = balances.get(&currency);
            if balance.is_none() && rows.is_empty() {
                continue;
            }
            let copyable = copyable(&mut tx, &month, currency).await?;
            let base = ready(balance, &rows);
            let mut budget = currency_budget(
                currency,
                planned.left(currency, base, &months),
                &rows,
                copyable,
            );
            budget.income = planned.income(currency, &months);
            budget.savings = planned.savings(currency, &months);
            let usual = usual.iter().filter(|(_, of, _)| *of == currency);
            budget.averages = usual
                .filter_map(|(id, _, total)| window.as_ref()?.category(*id, *total))
                .collect();
            currencies.push(budget);
        }
    }
    Ok(axum::Json(Budget {
        first_month,
        currencies,
    }))
}

/// What each expense category took in the months of averages, by currency. Months before the
/// first budget month count too.
async fn usual(
    conn: &mut SqliteConnection,
    window: Option<&Window>,
) -> sqlx::Result<Vec<(i64, Currency, Amount)>> {
    let Some(window) = window else {
        return Ok(vec![]);
    };
    sqlx::query_as(concat!(
        changes!(),
        "SELECT category_id, currency, -sum(spending + moved) FROM changes
         JOIN categories c ON c.id = category_id AND NOT c.archived
         WHERE month BETWEEN ? AND ? GROUP BY category_id, currency"
    ))
    .bind(window.from())
    .bind(window.to())
    .fetch_all(conn)
    .await
}

fn currency_budget(
    currency: Currency,
    left: Left,
    rows: &[&Row],
    copyable: Copyable,
) -> CurrencyBudget {
    let mut budget = CurrencyBudget {
        currency,
        ready_to_assign: left.ready,
        left_to_assign: left.to_assign,
        waiting: left.waiting,
        assigned_later: Amount::ZERO,
        overspent: Amount::ZERO,
        copyable,
        income: Plans::default(),
        savings: Plans::default(),
        groups: vec![],
        categories: vec![],
        averages: vec![],
    };
    for row in rows {
        budget.assigned_later = budget.assigned_later.plus(row.assigned_later);
        if row.amounts.available.is_negative() {
            budget.overspent = budget.overspent.plus(row.amounts.available.abs());
        }
        if row.archived && row.amounts == Amounts::default() {
            continue;
        }
        let mut groups = budget.groups.iter_mut();
        match groups.find(|group| group.group_id == row.group_id) {
            Some(group) => group.amounts.add(&row.amounts),
            None => budget.groups.push(GroupBudget {
                group_id: row.group_id,
                amounts: row.amounts,
            }),
        }
        budget.categories.push(CategoryBudget {
            category_id: row.category_id,
            amounts: row.amounts,
        });
    }
    budget
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FirstMonthInput {
    month: Month,
    /// The first month that the user saw. Not set when there was none.
    expected: Option<Month>,
}

/// Choose when budgeting starts. Entries before that month count only in the balances.
#[utoipa::path(
    put, path = "/budget/first-month", tag = "budget", request_body = FirstMonthInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn set_first_month(
    State(db): State<Db>,
    Json(input): Json<FirstMonthInput>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    if first_month(&mut tx).await? != input.expected {
        return Err(ApiError::VersionConflict);
    }
    let earliest: Option<Month> = sqlx::query_scalar("SELECT min(month) FROM budget_assignments")
        .fetch_one(&mut *tx)
        .await?;
    if let Some(earliest) = earliest.filter(|earliest| *earliest < input.month) {
        return Err(ApiError::invalid(
            "month",
            format!("{earliest} has assignments, so budgeting cannot start later."),
        ));
    }
    let planned = plans::earliest(&mut tx).await?;
    if let Some(earliest) = planned.filter(|earliest| *earliest < input.month) {
        return Err(ApiError::invalid(
            "month",
            format!("{earliest} has plans, so budgeting cannot start later."),
        ));
    }
    sqlx::query(
        "INSERT INTO budget_settings (id, first_month) VALUES (1, ?1)
         ON CONFLICT DO UPDATE SET first_month = ?1",
    )
    .bind(&input.month)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssignmentInput {
    category_id: i64,
    currency: Currency,
    month: Month,
    /// New amount. Negative to take back money from earlier months.
    amount: Amount,
    /// The amount that the user saw.
    expected: Amount,
}

/// Set how much money a category gets in a month.
#[utoipa::path(
    put, path = "/budget/assignments", tag = "budget", request_body = AssignmentInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn set_assignment(
    State(db): State<Db>,
    Json(input): Json<AssignmentInput>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    started(&mut tx, &input.month).await?;
    budgeted(&mut tx, input.category_id, "categoryId").await?;
    let place = (input.category_id, input.currency, &input.month);
    if assigned(&mut tx, place).await? != input.expected {
        return Err(ApiError::VersionConflict);
    }
    assign(&mut tx, place, input.amount).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveInput {
    month: Month,
    /// The month that it is now for the user.
    current_month: Month,
    currency: Currency,
    /// Category that gives the money. Not set for Ready to Assign.
    from: Option<i64>,
    /// Category that gets the money. Not set for Ready to Assign.
    to: Option<i64>,
    /// Greater than zero, and not more than the source has.
    amount: Amount,
}

/// Move money between two categories, or between a category and Ready to Assign.
#[utoipa::path(
    post, path = "/budget/moves", tag = "budget", request_body = MoveInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn move_money(
    State(db): State<Db>,
    Json(input): Json<MoveInput>,
) -> ApiResult<StatusCode> {
    let (month, currency) = (&input.month, input.currency);
    if input.from == input.to {
        return Err(ApiError::invalid("to", "Choose two different places."));
    }
    if !input.amount.is_positive() {
        let message = "The amount must be greater than zero.";
        return Err(ApiError::invalid("amount", message));
    }
    let mut tx = db.write().await?;
    let first = started(&mut tx, month).await?;

    let all = rows(&mut tx, &first, month).await?;
    let rows: Vec<&Row> = all.iter().filter(|r| r.currency == currency).collect();
    let (source, has) = if let Some(id) = input.from {
        let name = budgeted(&mut tx, id, "from").await?;
        let row = rows.iter().find(|row| row.category_id == id);
        (name, row.map(|r| r.amounts.available).unwrap_or_default())
    } else {
        let balances = balances(&mut tx).await?;
        let months = Months {
            viewed: month,
            current: &input.current_month,
            window: None,
        };
        let planned = Planned::load(&mut tx, month, &input.current_month, None).await?;
        let base = ready(balances.get(&currency), &rows);
        // Planned income of the month can be given a job too.
        let has = planned.left(currency, base, &months).to_assign;
        ("Ready to Assign".into(), has)
    };
    if input.amount > has {
        let has = Money::new(has, currency);
        let message = format!("{source} has {has} available.");
        return Err(ApiError::invalid("amount", message));
    }
    if let Some(id) = input.to {
        budgeted(&mut tx, id, "to").await?;
    }
    for (category, change) in [
        (input.from, input.amount.negated()),
        (input.to, input.amount),
    ] {
        if let Some(category) = category {
            let place = (category, currency, month);
            let before = assigned(&mut tx, place).await?;
            assign(&mut tx, place, before.plus(change)).await?;
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CopyInput {
    /// The month that gets the assignments of the month before it.
    month: Month,
    currency: Currency,
    /// The totals that the user saw.
    expected: Copyable,
}

/// Assignments that can be copied into a month: positive ones of the previous month, for
/// categories that are not archived and have no assignment in the month yet.
macro_rules! copyable {
    () => {
        "FROM budget_assignments p JOIN categories c ON c.id = p.category_id
         WHERE p.month = ?1 AND p.currency = ?2 AND p.amount > 0 AND NOT c.archived
             AND NOT EXISTS (SELECT 1 FROM budget_assignments b
                 WHERE (b.category_id, b.currency, b.month) = (p.category_id, p.currency, ?3))"
    };
}

async fn copyable(
    conn: &mut SqliteConnection,
    month: &Month,
    currency: Currency,
) -> sqlx::Result<Copyable> {
    let assigned = sqlx::query_scalar(concat!("SELECT coalesce(sum(p.amount), 0) ", copyable!()))
        .bind(month.previous())
        .bind(currency)
        .bind(month)
        .fetch_one(&mut *conn)
        .await?;
    let (income, savings) = plans::copyable(conn, month, currency).await?;
    Ok(Copyable {
        assigned,
        income,
        savings,
    })
}

/// Copy the assignments and plans of the previous month. Existing amounts are kept.
#[utoipa::path(
    post, path = "/budget/copies", tag = "budget", request_body = CopyInput,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn copy_previous_month(
    State(db): State<Db>,
    Json(input): Json<CopyInput>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    started(&mut tx, &input.month).await?;
    if copyable(&mut tx, &input.month, input.currency).await? != input.expected {
        return Err(ApiError::VersionConflict);
    }
    sqlx::query(concat!(
        "INSERT INTO budget_assignments (category_id, currency, month, amount)
         SELECT p.category_id, p.currency, ?3, p.amount ",
        copyable!()
    ))
    .bind(input.month.previous())
    .bind(input.currency)
    .bind(&input.month)
    .execute(&mut *tx)
    .await?;
    plans::copy(&mut tx, &input.month, input.currency).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a category has left in each currency, with all recorded months included.
pub async fn left(conn: &mut SqliteConnection, category: i64) -> sqlx::Result<Vec<Money>> {
    let all: Vec<(Currency, Amount)> = sqlx::query_as(concat!(
        changes!(),
        "SELECT currency, sum(assigned + spending + moved) AS total FROM changes
         WHERE category_id = ? AND month >= (SELECT first_month FROM budget_settings)
         GROUP BY currency HAVING total <> 0 ORDER BY currency"
    ))
    .bind(category)
    .fetch_all(conn)
    .await?;
    Ok(all.into_iter().map(|(c, a)| Money::new(a, c)).collect())
}

/// Confirms that money can be assigned to a category, and returns its name.
async fn budgeted(conn: &mut SqliteConnection, id: i64, field: &str) -> ApiResult<String> {
    let found: Option<(String, CategoryType, bool)> =
        sqlx::query_as("SELECT name, type, archived FROM categories WHERE id = ?")
            .bind(id)
            .fetch_optional(conn)
            .await?;
    let problem = match found {
        Some((name, CategoryType::Expense, false)) => return Ok(name),
        Some((name, CategoryType::Expense, true)) => {
            format!("{name} is archived. Restore it first.")
        }
        Some((name, CategoryType::Income, _)) => {
            format!("{name} is an income category. Money is assigned to expense categories.")
        }
        None => "This category does not exist.".into(),
    };
    Err(ApiError::invalid(field, problem))
}

type Place<'a> = (i64, Currency, &'a Month);

async fn assigned(
    conn: &mut SqliteConnection,
    (category, currency, month): Place<'_>,
) -> sqlx::Result<Amount> {
    let amount: Option<Amount> = sqlx::query_scalar(
        "SELECT amount FROM budget_assignments
         WHERE category_id = ? AND currency = ? AND month = ?",
    )
    .bind(category)
    .bind(currency)
    .bind(month)
    .fetch_optional(conn)
    .await?;
    Ok(amount.unwrap_or_default())
}

/// Replaces an assignment. Zero is stored as no assignment.
async fn assign(
    conn: &mut SqliteConnection,
    (category, currency, month): Place<'_>,
    amount: Amount,
) -> ApiResult<()> {
    if !amount.within_limit() {
        return Err(ApiError::invalid("amount", "The amount is too large."));
    }
    sqlx::query(
        "DELETE FROM budget_assignments WHERE category_id = ? AND currency = ? AND month = ?",
    )
    .bind(category)
    .bind(currency)
    .bind(month)
    .execute(&mut *conn)
    .await?;
    if amount != Amount::ZERO {
        sqlx::query(
            "INSERT INTO budget_assignments (category_id, currency, month, amount)
             VALUES (?, ?, ?, ?)",
        )
        .bind(category)
        .bind(currency)
        .bind(month)
        .bind(amount)
        .execute(conn)
        .await?;
    }
    Ok(())
}
