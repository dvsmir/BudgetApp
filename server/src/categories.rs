//! Income and expense categories.

use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::category_groups::place;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody, name_taken};
use crate::extract::{Json, Path, Query, Version};
use crate::keywords::{self, Keywords, Owner};
use crate::ledger::{Table, claim};
use crate::text::Name;
use crate::{budget, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum CategoryType {
    Income,
    Expense,
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    id: i64,
    r#type: CategoryType,
    name: String,
    archived: bool,
    /// Group of an expense category. Not set for none, and for income categories.
    group_id: Option<i64>,
    /// Whether entries or the budget use it. Then it can be archived but not deleted.
    used: bool,
    /// Words that sort rows of bank statements into it: money out for an expense category, and
    /// money in for an income category.
    #[sqlx(try_from = "String")]
    #[schema(value_type = Vec<String>)]
    keywords: Keywords,
    version: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewCategory {
    r#type: CategoryType,
    name: String,
    /// Only for expense categories.
    group_id: Option<i64>,
}

/// The fields to change. The type of a category is fixed.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CategoryChange {
    name: Option<String>,
    archived: Option<bool>,
    /// Group of an expense category, or `null` for none. Without a position, the category goes
    /// to the end of the group.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<i64>)]
    group_id: Option<Option<i64>>,
    /// New place of an expense category in its group, counted from 0. Archived ones count too.
    #[schema(minimum = 0)]
    position: Option<usize>,
    /// All its keywords, which replace the ones it has.
    keywords: Option<Vec<String>>,
}

/// Tells `null` from a missing field.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

/// Income categories by name, and expense categories in their groups and order. Those without a
/// group come last.
const SELECT: &str = concat!(
    "SELECT id, type, name, group_id, archived, version, ",
    keywords::of_category!(),
    " AS keywords,
    EXISTS (SELECT 1 FROM transaction_lines WHERE category_id = c.id)
        OR EXISTS (SELECT 1 FROM transfers WHERE category_id = c.id)
        OR EXISTS (SELECT 1 FROM budget_assignments WHERE category_id = c.id)
        OR EXISTS (SELECT 1 FROM planned_income WHERE category_id = c.id) AS used
    FROM categories c WHERE ?1 IS NULL OR id = ?1
    ORDER BY type DESC,
        (SELECT g.position FROM category_groups g WHERE g.id = c.group_id) NULLS LAST,
        position, name_key"
);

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
    let id = insert(&mut tx, input.r#type, name, input.group_id, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Adds a category at the end of its group, or of the categories without a group.
pub async fn insert(
    conn: &mut SqliteConnection,
    r#type: CategoryType,
    name: Name,
    group: Option<i64>,
    import: Option<i64>,
) -> ApiResult<i64> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO categories (type, name, name_key, import_id) VALUES (?, ?, ?, ?)
         RETURNING id",
    )
    .bind(r#type)
    .bind(name.shown)
    .bind(name.key)
    .bind(import)
    .fetch_one(&mut *conn)
    .await
    .map_err(name_taken)?;
    if r#type == CategoryType::Expense {
        existing_group(conn, group).await?;
        place(conn, id, group, None).await?;
    } else if group.is_some() {
        return Err(only_expenses("groupId"));
    }
    Ok(id)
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
    let words = input
        .keywords
        .as_deref()
        .map(|list| keywords::clean(list, "category"))
        .transpose()?;
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Categories, id, version).await?;
    if let Some(words) = &words {
        keywords::replace(&mut tx, Owner::Category(id), words).await?;
    }
    let current: Category = sqlx::query_as(SELECT).bind(id).fetch_one(&mut *tx).await?;
    if input.archived == Some(true) && !current.archived {
        let left = budget::left(&mut tx, id).await?;
        if !left.is_empty() {
            return Err(ApiError::HasMoney(left));
        }
    }
    if input.group_id.is_some() || input.position.is_some() {
        if current.r#type == CategoryType::Income {
            let field = match input.group_id {
                Some(_) => "groupId",
                None => "position",
            };
            return Err(only_expenses(field));
        }
        let group = input.group_id.unwrap_or(current.group_id);
        existing_group(&mut tx, group).await?;
        place(&mut tx, id, group, input.position).await?;
    }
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

fn only_expenses(field: &str) -> ApiError {
    ApiError::invalid(field, "Only expense categories have groups and an order.")
}

async fn existing_group(conn: &mut SqliteConnection, group: Option<i64>) -> ApiResult<()> {
    let exists: bool = sqlx::query_scalar(
        "SELECT ?1 IS NULL OR EXISTS (SELECT 1 FROM category_groups WHERE id = ?1)",
    )
    .bind(group)
    .fetch_one(conn)
    .await?;
    match exists {
        true => Ok(()),
        false => Err(ApiError::invalid("groupId", "This group does not exist.")),
    }
}

/// Delete a category that neither an entry nor the budget uses.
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
