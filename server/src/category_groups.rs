//! Groups of expense categories, and the order of categories inside them.

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::db::Db;
use crate::error::{ApiResult, ErrorBody, name_taken};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{Table, claim};
use crate::text::{self, Name};

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct CategoryGroup {
    id: i64,
    name: String,
    version: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCategoryGroup {
    name: String,
}

/// The fields to change.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoryGroupChange {
    name: Option<String>,
    /// New place among the groups, counted from 0.
    #[schema(minimum = 0)]
    position: Option<usize>,
}

/// All groups in the order chosen by the user.
#[utoipa::path(
    get, path = "/category-groups", tag = "categories",
    responses((status = 200, body = [CategoryGroup]), (status = "default", body = ErrorBody))
)]
pub async fn list_groups(State(db): State<Db>) -> ApiResult<axum::Json<Vec<CategoryGroup>>> {
    let all = sqlx::query_as("SELECT id, name, version FROM category_groups ORDER BY position")
        .fetch_all(db.reader())
        .await?;
    Ok(axum::Json(all))
}

async fn find(db: &Db, id: i64) -> ApiResult<CategoryGroup> {
    Ok(
        sqlx::query_as("SELECT id, name, version FROM category_groups WHERE id = ?")
            .bind(id)
            .fetch_one(db.reader())
            .await?,
    )
}

/// Add a group after the others.
#[utoipa::path(
    post, path = "/category-groups", tag = "categories", request_body = NewCategoryGroup,
    responses((status = 201, body = CategoryGroup), (status = "default", body = ErrorBody))
)]
pub async fn add_group(
    State(db): State<Db>,
    Json(input): Json<NewCategoryGroup>,
) -> ApiResult<(StatusCode, axum::Json<CategoryGroup>)> {
    let name = text::name(&input.name)?;
    let mut tx = db.write().await?;
    let id = insert(&mut tx, name).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Adds a group after the others.
pub async fn insert(conn: &mut SqliteConnection, name: Name) -> ApiResult<i64> {
    sqlx::query_scalar(
        "INSERT INTO category_groups (name, name_key, position)
         VALUES (?, ?, (SELECT coalesce(max(position) + 1, 0) FROM category_groups)) RETURNING id",
    )
    .bind(name.shown)
    .bind(name.key)
    .fetch_one(conn)
    .await
    .map_err(name_taken)
}

#[utoipa::path(
    patch, path = "/category-groups/{id}", tag = "categories",
    params(("id" = i64, Path), Version), request_body = CategoryGroupChange,
    responses((status = 200, body = CategoryGroup), (status = "default", body = ErrorBody))
)]
pub async fn change_group(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<CategoryGroupChange>,
) -> ApiResult<axum::Json<CategoryGroup>> {
    let name = input.name.as_deref().map(text::name).transpose()?;
    let mut tx = db.write().await?;
    claim(&mut tx, Table::CategoryGroups, id, version).await?;
    if let Some(name) = name {
        sqlx::query("UPDATE category_groups SET name = ?, name_key = ? WHERE id = ?")
            .bind(name.shown)
            .bind(name.key)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(name_taken)?;
    }
    if let Some(position) = input.position {
        let others: Vec<i64> =
            sqlx::query_scalar("SELECT id FROM category_groups WHERE id <> ? ORDER BY position")
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
        for (position, id) in inserted(others, id, position).into_iter().enumerate() {
            sqlx::query("UPDATE category_groups SET position = ? WHERE id = ?")
                .bind(position as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Delete a group. Its categories are kept without a group, after those that have none already.
#[utoipa::path(
    delete, path = "/category-groups/{id}", tag = "categories",
    params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_group(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::CategoryGroups, id, version).await?;
    let members: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM categories WHERE group_id = ? ORDER BY position")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    for category in members {
        place(&mut tx, category, None, None).await?;
    }
    sqlx::query("DELETE FROM category_groups WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Puts an expense category in a group, or in none, at a position or at the end.
pub async fn place(
    conn: &mut SqliteConnection,
    category: i64,
    group: Option<i64>,
    position: Option<usize>,
) -> sqlx::Result<()> {
    let others: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM categories WHERE type = 'expense' AND group_id IS ? AND id <> ?
         ORDER BY position, id",
    )
    .bind(group)
    .bind(category)
    .fetch_all(&mut *conn)
    .await?;
    let position = position.unwrap_or(others.len());
    let order = inserted(others, category, position);
    for (position, id) in order.into_iter().enumerate() {
        sqlx::query("UPDATE categories SET group_id = ?, position = ? WHERE id = ?")
            .bind(group)
            .bind(position as i64)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

fn inserted(mut others: Vec<i64>, id: i64, position: usize) -> Vec<i64> {
    others.insert(position.min(others.len()), id);
    others
}
