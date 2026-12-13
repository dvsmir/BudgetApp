//! Adding, changing and deleting income, expenses and refunds. Reading is in `entries`.

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;

use crate::auth::User;
use crate::db::Db;
use crate::entries::{self, Entry};
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{self, TransactionInput};

#[utoipa::path(
    post, path = "/transactions", tag = "transactions", request_body = TransactionInput,
    responses((status = 201, body = Entry), (status = "default", body = ErrorBody))
)]
pub async fn add_transaction(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<TransactionInput>,
) -> ApiResult<(StatusCode, axum::Json<Entry>)> {
    let id = ledger::add_transaction(&db, user.id, &input).await?;
    Ok((
        StatusCode::CREATED,
        axum::Json(entries::find(&db, id).await?),
    ))
}

/// Replace a transaction with all its lines.
#[utoipa::path(
    put, path = "/transactions/{id}", tag = "transactions",
    params(("id" = i64, Path), Version), request_body = TransactionInput,
    responses((status = 200, body = Entry), (status = "default", body = ErrorBody))
)]
pub async fn change_transaction(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<TransactionInput>,
) -> ApiResult<axum::Json<Entry>> {
    ledger::change_transaction(&db, id, version, &input).await?;
    Ok(axum::Json(entries::find(&db, id).await?))
}

#[utoipa::path(
    delete, path = "/transactions/{id}", tag = "transactions",
    params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_transaction(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    ledger::delete_transaction(&db, id, version).await?;
    Ok(StatusCode::NO_CONTENT)
}
