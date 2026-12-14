//! Income and spending totals.

use axum::extract::State;
use serde::Serialize;
use sqlx::QueryBuilder;
use utoipa::ToSchema;

use crate::db::Db;
use crate::entries::Filter;
use crate::error::{ApiResult, ErrorBody};
use crate::extract::Query;
use crate::money::{Amount, Currency};

/// Totals of one currency. Currencies are never added together.
#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct Total {
    currency: Currency,
    income: Amount,
    /// Expenses minus refunds.
    spending: Amount,
}

/// Income and spending per currency, for the same filter as the entries. Transfers, opening
/// balances and value updates are never included.
#[utoipa::path(
    get, path = "/summary", tag = "summary", params(Filter),
    responses((status = 200, body = [Total]), (status = "default", body = ErrorBody))
)]
pub async fn get_summary(
    State(db): State<Db>,
    Query(filter): Query<Filter>,
) -> ApiResult<axum::Json<Vec<Total>>> {
    // The kind decides what counts. The direction of the money does not matter.
    let mut query = QueryBuilder::new(
        "SELECT a.currency,
                coalesce(sum(CASE WHEN l.kind = 'income' THEN l.amount END), 0) AS income,
                coalesce(-sum(CASE WHEN l.kind IN ('expense', 'refund') THEN l.amount END), 0)
                    AS spending
         FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id
         JOIN accounts a ON a.id = t.account_id
         WHERE l.kind IN ('income', 'expense', 'refund')",
    );
    filter.push_entry(&mut query)?;
    filter.push_line(&mut query);
    query.push(" GROUP BY a.currency");
    let found: Vec<Total> = query.build_query_as().fetch_all(db.reader()).await?;

    // Currencies in use are listed even when nothing matches.
    let used: Vec<Currency> = sqlx::query_scalar(
        "SELECT DISTINCT currency FROM accounts
             WHERE (?1 IS NULL OR id = ?1) AND (?2 IS NULL OR currency = ?2)",
    )
    .bind(filter.account)
    .bind(filter.currency)
    .fetch_all(db.reader())
    .await?;
    let mut found: Vec<Option<Total>> = found.into_iter().map(Some).collect();
    let totals = Currency::ALL
        .into_iter()
        .filter(|currency| used.contains(currency))
        .map(|currency| {
            found
                .iter_mut()
                .find(|total| total.as_ref().is_some_and(|t| t.currency == currency))
                .and_then(Option::take)
                .unwrap_or(Total {
                    currency,
                    income: Amount::ZERO,
                    spending: Amount::ZERO,
                })
        })
        .collect();
    Ok(axum::Json(totals))
}
