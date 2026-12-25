//! Income, costs and repayments of all years beside each other, separately for each currency.
//!
//! They are those of the dashboard: income, and expenses minus refunds, by category, and what was
//! paid to accounts with regular repayments. An average is the total of a year divided by
//! [`AverageMonths`], as there. The rows of a year add up to their groups and to the sum. The costs
//! of all years are what was spent in the totals of Trends.

use std::collections::BTreeMap;

use serde::Serialize;
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::dashboard::AverageMonths;
use crate::date::Month;
use crate::money::{Amount, Currency};

/// Income, costs or repayments in one currency.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyByYear {
    currency: Currency,
    /// From the first year with income, costs or repayments in this currency to the current one,
    /// or to that of the latest entry if it is later. Without gaps, and the same for all three.
    years: Vec<i32>,
    sum: AmountsByYear,
    /// Expense categories have the groups and the order of the user, and those without a group
    /// are last. Everything else is by name, in one group without an id.
    groups: Vec<GroupByYear>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupByYear {
    group_id: Option<i64>,
    sum: AmountsByYear,
    /// Those with an entry in any year.
    rows: Vec<RowByYear>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RowByYear {
    /// The category, or for repayments the account.
    id: i64,
    #[serde(flatten)]
    amounts: AmountsByYear,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AmountsByYear {
    /// One for each year of the currency.
    amounts: Vec<YearAmount>,
    /// Of all years.
    total: Amount,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YearAmount {
    total: Amount,
    /// Per month, as on the dashboard. Not set when no month of the year counts.
    average: Option<Amount>,
    /// The average minus that of the year before. Not set for the first year.
    change: Option<Amount>,
}

/// Each list has the currencies with entries of its kind.
pub struct ByYear {
    pub income: Vec<CurrencyByYear>,
    pub costs: Vec<CurrencyByYear>,
    pub repayments: Vec<CurrencyByYear>,
}

/// What a category or a repaid account has in a year.
#[derive(sqlx::FromRow)]
struct Found {
    kind: String,
    currency: Currency,
    year: i32,
    id: i64,
    group_id: Option<i64>,
    amount: Amount,
}

/// In the order in which the rows are shown.
const FOUND: &str = "
    SELECT f.kind, f.currency, f.year AS year, f.id, c.group_id, f.amount,
        g.position AS group_position, c.position AS position, c.name_key AS name_key
    FROM (
        SELECT CASE l.kind WHEN 'income' THEN 'income' ELSE 'costs' END AS kind, a.currency,
            CAST(substr(t.date, 1, 4) AS INTEGER) AS year, l.category_id AS id,
            sum(CASE l.kind WHEN 'income' THEN l.amount ELSE -l.amount END) AS amount
        FROM transaction_lines l
        JOIN transactions t ON t.id = l.transaction_id
        JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
        WHERE l.kind IN ('income', 'expense', 'refund')
        GROUP BY 1, 2, 3, 4
    ) f
    JOIN categories c ON c.id = f.id
    LEFT JOIN category_groups g ON g.id = c.group_id
    UNION ALL
    SELECT 'repayments', a.currency, CAST(substr(t.date, 1, 4) AS INTEGER), b.id, NULL,
        -sum(l.amount), NULL, NULL, b.name_key
    FROM transaction_lines l
    JOIN transactions t ON t.id = l.transaction_id
    JOIN accounts a ON a.id = t.account_id AND a.type = 'onBudget'
    JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
    JOIN transactions ot ON ot.id = o.transaction_id
    JOIN accounts b ON b.id = ot.account_id AND b.repayments
    WHERE l.kind = 'transfer' AND l.amount < 0
    GROUP BY a.currency, 3, b.id
    ORDER BY group_position NULLS LAST, position, name_key, year";

/// All years until the last one.
pub async fn by_year(
    conn: &mut SqliteConnection,
    current: &Month,
    last_year: i32,
) -> sqlx::Result<ByYear> {
    let months = AverageMonths::read(conn).await?;
    let found: Vec<Found> = sqlx::query_as(FOUND).fetch_all(conn).await?;
    let of = |kind: &str| {
        { Currency::ALL.into_iter() }
            .filter_map(|currency| {
                let all = || found.iter().filter(|f| f.currency == currency);
                let first = all().map(|f| f.year).min()?;
                let mine: Vec<&Found> = all().filter(|f| f.kind == kind).collect();
                let years: Vec<(i32, Option<i64>)> = (first..=last_year)
                    .map(|year| (year, months.of_year(year, current)))
                    .collect();
                (!mine.is_empty()).then(|| in_currency(currency, &years, &mine))
            })
            .collect()
    };
    Ok(ByYear {
        income: of("income"),
        costs: of("costs"),
        repayments: of("repayments"),
    })
}

/// `years` have the number of months of their averages.
fn in_currency(
    currency: Currency,
    years: &[(i32, Option<i64>)],
    found: &[&Found],
) -> CurrencyByYear {
    // Each group and each row is in one piece, because of the order.
    let groups = found
        .chunk_by(|a, b| a.group_id == b.group_id)
        .map(|group| GroupByYear {
            group_id: group[0].group_id,
            sum: amounts(years, group),
            rows: { group.chunk_by(|a, b| a.id == b.id) }
                .map(|row| RowByYear {
                    id: row[0].id,
                    amounts: amounts(years, row),
                })
                .collect(),
        })
        .collect();
    CurrencyByYear {
        currency,
        years: years.iter().map(|(year, _)| *year).collect(),
        sum: amounts(years, found),
        groups,
    }
}

/// The sum of what was found, by year.
fn amounts(years: &[(i32, Option<i64>)], found: &[&Found]) -> AmountsByYear {
    let mut sums = BTreeMap::<i32, Amount>::new();
    for part in found {
        let sum = sums.entry(part.year).or_default();
        *sum = sum.plus(part.amount);
    }
    let mut before: Option<Amount> = None;
    let amounts = years
        .iter()
        .map(|(year, months)| {
            let total = sums.get(year).copied().unwrap_or_default();
            let average = months.map(|count| total.divided(count));
            // Of the averages as they are shown, so that a reader finds the same difference.
            let change = average
                .zip(before)
                .map(|(now, before)| now.plus(before.negated()));
            before = average;
            YearAmount {
                total,
                average,
                change,
            }
        })
        .collect();
    AmountsByYear {
        amounts,
        total: sums.values().fold(Amount::ZERO, |sum, a| sum.plus(*a)),
    }
}
