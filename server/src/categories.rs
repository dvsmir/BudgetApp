//! Income and expense categories.

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody, name_taken};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{Table, claim};
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum CategoryType {
    Income,
    Expense,
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct Category {
    id: i64,
    r#type: CategoryType,
    name: String,
    archived: bool,
    /// Whether entries use it. Then it can be archived but not deleted.
    used: bool,
    version: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCategory {
    r#type: CategoryType,
    name: String,
}

/// The fields to change. The type of a category is fixed.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoryChange {
    name: Option<String>,
    archived: Option<bool>,
}

const SELECT: &str = "SELECT id, type, name, archived, version,
    EXISTS (SELECT 1 FROM transaction_lines WHERE category_id = c.id)
        OR EXISTS (SELECT 1 FROM transfers WHERE category_id = c.id) AS used
    FROM categories c WHERE ?1 IS NULL OR id = ?1 ORDER BY type DESC, name_key";

async fn find(db: &Db, id: i64) -> ApiResult<Category> {
    Ok(sqlx::query_as(SELECT)
        .bind(id)
        .fetch_one(db.reader())
        .await?)
}

/// All categories, including archived ones.
#[utoipa::path(
    get, path = "/categories", tag = "categories",
    responses((status = 200, body = [Category]), (status = "default", body = ErrorBody))
)]
pub async fn list_categories(State(db): State<Db>) -> ApiResult<axum::Json<Vec<Category>>> {
    let all = sqlx::query_as(SELECT)
        .bind(None::<i64>)
        .fetch_all(db.reader())
        .await?;
    Ok(axum::Json(all))
}

#[utoipa::path(
    post, path = "/categories", tag = "categories", request_body = NewCategory,
    responses((status = 201, body = Category), (status = "default", body = ErrorBody))
)]
pub async fn add_category(
    State(db): State<Db>,
    Json(input): Json<NewCategory>,
) -> ApiResult<(StatusCode, axum::Json<Category>)> {
    let name = text::name(&input.name)?;
    let mut tx = db.write().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO categories (type, name, name_key) VALUES (?, ?, ?) RETURNING id",
    )
    .bind(input.r#type)
    .bind(name.shown)
    .bind(name.key)
    .fetch_one(&mut *tx)
    .await
    .map_err(name_taken)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

#[utoipa::path(
    patch, path = "/categories/{id}", tag = "categories",
    params(("id" = i64, Path), Version), request_body = CategoryChange,
    responses((status = 200, body = Category), (status = "default", body = ErrorBody))
)]
pub async fn change_category(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<CategoryChange>,
) -> ApiResult<axum::Json<Category>> {
    let name = input.name.as_deref().map(text::name).transpose()?;
    let (shown, key) = name.map(|n| (n.shown, n.key)).unzip();
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Categories, id, version).await?;
    sqlx::query(
        "UPDATE categories SET name = coalesce(?, name), name_key = coalesce(?, name_key),
             archived = coalesce(?, archived)
         WHERE id = ?",
    )
    .bind(shown)
    .bind(key)
    .bind(input.archived)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(name_taken)?;
    tx.commit().await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Delete a category that no entry uses.
#[utoipa::path(
    delete, path = "/categories/{id}", tag = "categories", params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_category(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Categories, id, version).await?;
    let category: Category = sqlx::query_as(SELECT).bind(id).fetch_one(&mut *tx).await?;
    if category.used {
        return Err(ApiError::InUse("category"));
    }
    sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
