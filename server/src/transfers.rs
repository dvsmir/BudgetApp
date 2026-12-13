//! Transfers between accounts, including currency exchange.

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use utoipa::ToSchema;

use crate::auth::User;
use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{self, TransferInput, TransferSide};
use crate::money::{Amount, Currency, Money, Rate};

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    id: i64,
    from: TransferSide,
    to: TransferSide,
    category_id: Option<i64>,
    note: Option<String>,
    /// Calculated from the amounts of an exchange.
    rate: Option<Rate>,
    created_by: String,
    version: i64,
}

async fn find(db: &Db, id: i64) -> ApiResult<Transfer> {
    let mut tx = db.reader().begin().await?;
    let (category_id, note, version, created_by): (Option<i64>, Option<String>, i64, String) =
        sqlx::query_as(
            "SELECT f.category_id, f.note, f.version, u.name
             FROM transfers f JOIN users u ON u.id = f.created_by WHERE f.id = ?",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
    // The side that takes money comes first.
    let sides: Vec<(i64, Amount, Day, Currency)> = sqlx::query_as(
        "SELECT t.account_id, t.amount, t.date, a.currency FROM transaction_lines l
         JOIN transactions t ON t.id = l.transaction_id
         JOIN accounts a ON a.id = t.account_id
         WHERE l.transfer_id = ? ORDER BY t.amount",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let Ok([from, to]) = <[_; 2]>::try_from(sides) else {
        let error = anyhow::anyhow!("transfer {id} does not have two sides");
        return Err(ApiError::Internal(error));
    };
    let side = |(account_id, amount, date, _): (i64, Amount, Day, Currency)| TransferSide {
        account_id,
        amount: amount.abs(),
        date,
    };
    Ok(Transfer {
        id,
        rate: Rate::between(
            Money::new(from.1.abs(), from.3),
            Money::new(to.1.abs(), to.3),
        ),
        from: side(from),
        to: side(to),
        category_id,
        note,
        created_by,
        version,
    })
}

#[utoipa::path(
    get, path = "/transfers/{id}", tag = "transfers", params(("id" = i64, Path)),
    responses((status = 200, body = Transfer), (status = "default", body = ErrorBody))
)]
pub async fn get_transfer(
    State(db): State<Db>,
    Path(id): Path<i64>,
) -> ApiResult<axum::Json<Transfer>> {
    Ok(axum::Json(find(&db, id).await?))
}

/// Move money between two accounts. It never counts as income or spending.
#[utoipa::path(
    post, path = "/transfers", tag = "transfers", request_body = TransferInput,
    responses((status = 201, body = Transfer), (status = "default", body = ErrorBody))
)]
pub async fn add_transfer(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<TransferInput>,
) -> ApiResult<(StatusCode, axum::Json<Transfer>)> {
    let id = ledger::add_transfer(&db, user.id, &input).await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Replace both sides of a transfer.
#[utoipa::path(
    put, path = "/transfers/{id}", tag = "transfers",
    params(("id" = i64, Path), Version), request_body = TransferInput,
    responses((status = 200, body = Transfer), (status = "default", body = ErrorBody))
)]
pub async fn change_transfer(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<TransferInput>,
) -> ApiResult<axum::Json<Transfer>> {
    ledger::change_transfer(&db, id, version, &input).await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Delete both sides of a transfer.
#[utoipa::path(
    delete, path = "/transfers/{id}", tag = "transfers", params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_transfer(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    ledger::delete_transfer(&db, id, version).await?;
    Ok(StatusCode::NO_CONTENT)
}
