//! Tags that attribute spending to projects.

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody, name_taken};
use crate::extract::{Json, Path, Query, Version};
use crate::ledger::{Table, claim};
use crate::text::{self, Name};

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct Tag {
    id: i64,
    name: String,
    archived: bool,
    /// Whether lines use it. Then it can be archived but not deleted.
    used: bool,
    version: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewTag {
    name: String,
}

/// The fields to change.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TagChange {
    name: Option<String>,
    archived: Option<bool>,
}

const SELECT: &str = "SELECT id, name, archived, version,
    EXISTS (SELECT 1 FROM line_tags WHERE tag_id = t.id) AS used
    FROM tags t WHERE ?1 IS NULL OR id = ?1 ORDER BY name_key";

async fn find(db: &Db, id: i64) -> ApiResult<Tag> {
    Ok(sqlx::query_as(SELECT)
        .bind(id)
        .fetch_one(db.reader())
        .await?)
}

/// All tags, including archived ones.
#[utoipa::path(
    get, path = "/tags", tag = "tags",
    responses((status = 200, body = [Tag]), (status = "default", body = ErrorBody))
)]
pub async fn list_tags(State(db): State<Db>) -> ApiResult<axum::Json<Vec<Tag>>> {
    let all = sqlx::query_as(SELECT)
        .bind(None::<i64>)
        .fetch_all(db.reader())
        .await?;
    Ok(axum::Json(all))
}

#[utoipa::path(
    post, path = "/tags", tag = "tags", request_body = NewTag,
    responses((status = 201, body = Tag), (status = "default", body = ErrorBody))
)]
pub async fn add_tag(
    State(db): State<Db>,
    Json(input): Json<NewTag>,
) -> ApiResult<(StatusCode, axum::Json<Tag>)> {
    let name = text::name(&input.name)?;
    let mut tx = db.write().await?;
    let id = insert(&mut tx, name, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Adds a tag within a larger change.
pub async fn insert(
    conn: &mut SqliteConnection,
    name: Name,
    import: Option<i64>,
) -> ApiResult<i64> {
    sqlx::query_scalar("INSERT INTO tags (name, name_key, import_id) VALUES (?, ?, ?) RETURNING id")
        .bind(name.shown)
        .bind(name.key)
        .bind(import)
        .fetch_one(conn)
        .await
        .map_err(name_taken)
}

#[utoipa::path(
    patch, path = "/tags/{id}", tag = "tags",
    params(("id" = i64, Path), Version), request_body = TagChange,
    responses((status = 200, body = Tag), (status = "default", body = ErrorBody))
)]
pub async fn change_tag(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<TagChange>,
) -> ApiResult<axum::Json<Tag>> {
    let name = input.name.as_deref().map(text::name).transpose()?;
    let (shown, key) = name.map(|n| (n.shown, n.key)).unzip();
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Tags, id, version).await?;
    sqlx::query(
        "UPDATE tags SET name = coalesce(?, name), name_key = coalesce(?, name_key),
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

/// Delete a tag that no line uses.
#[utoipa::path(
    delete, path = "/tags/{id}", tag = "tags", params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_tag(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Tags, id, version).await?;
    let tag: Tag = sqlx::query_as(SELECT).bind(id).fetch_one(&mut *tx).await?;
    if tag.used {
        return Err(ApiError::InUse("tag"));
    }
    sqlx::query("DELETE FROM tags WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
