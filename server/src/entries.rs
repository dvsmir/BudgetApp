//! Reading everything that happened in the accounts.

use std::collections::HashMap;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite, SqliteConnection};
use utoipa::{IntoParams, ToSchema};

use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Path, Query};
use crate::ledger::LineType;
use crate::money::{Amount, Currency};

const PAGE: i64 = 50;
const MAX_PAGE: i64 = 200;
const MAX_TEXT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    /// Income, expenses and refunds.
    Transaction,
    /// One side of a transfer.
    Transfer,
    /// The opening balance of an account.
    Opening,
    /// A change in the value of a tracking account.
    Revaluation,
}

/// Anything that changes the balance of one account.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    id: i64,
    kind: EntryKind,
    account_id: i64,
    currency: Currency,
    date: Day,
    /// Change of the account balance: negative when money leaves.
    amount: Amount,
    payee: Option<String>,
    note: Option<String>,
    /// Only for the kind `transaction`.
    lines: Vec<Line>,
    /// Only for the kind `transfer`.
    transfer: Option<TransferLink>,
    /// The pay details that explain its income.
    pay_details_id: Option<i64>,
    created_by: String,
    version: i64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    r#type: LineType,
    amount: Amount,
    category_id: i64,
    tag_ids: Vec<i64>,
    note: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferLink {
    id: i64,
    other_account_id: i64,
    category_id: Option<i64>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EntryPage {
    entries: Vec<Entry>,
    /// Send it as `cursor` to get the next part. None on the last part.
    next_cursor: Option<String>,
}

/// What a line can be filtered by. Opening balances and value updates have no type.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum FilterType {
    Expense,
    Income,
    Refund,
    Transfer,
}

/// Conditions for entries and totals. All of them must be met.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Filter {
    pub account: Option<i64>,
    pub currency: Option<Currency>,
    /// Entries with a line in this category, and the on-budget sides of transfers that moved its
    /// money.
    pub category: Option<i64>,
    /// Entries with a line that has this tag. Together with a category, the same line has both.
    pub tag: Option<i64>,
    /// First date to include.
    pub from: Option<Day>,
    /// Last date to include.
    pub to: Option<Day>,
    /// Entries with a line of this type. Together with a category or tag, the same line has all.
    pub r#type: Option<FilterType>,
    /// Entries with this text in the payee, in a note, or in the name of an account, category or
    /// tag, in upper or lower case.
    #[param(max_length = 100)]
    pub text: Option<String>,
}

impl Filter {
    /// Adds conditions on the transaction `t`.
    pub fn push_entry(&self, query: &mut QueryBuilder<Sqlite>) -> ApiResult<()> {
        if let Some(account) = self.account {
            query.push(" AND t.account_id = ").push_bind(account);
        }
        if let Some(currency) = self.currency {
            query
                .push(" AND t.account_id IN (SELECT id FROM accounts WHERE currency = ")
                .push_bind(currency)
                .push(")");
        }
        if let Some(from) = &self.from {
            query.push(" AND t.date >= ").push_bind(from.clone());
        }
        if let Some(to) = &self.to {
            query.push(" AND t.date <= ").push_bind(to.clone());
        }
        // Last, because it is the slowest condition.
        self.push_text(query)
    }

    fn push_text(&self, query: &mut QueryBuilder<Sqlite>) -> ApiResult<()> {
        let text = self.text.as_deref().unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(());
        }
        if text.chars().count() > MAX_TEXT {
            let message = format!("Search for at most {MAX_TEXT} characters.");
            return Err(ApiError::invalid("text", message));
        }
        // Every character is searched as it is.
        let pattern = format!("(?i){}", regex::escape(text));
        for (index, part) in TEXT_CONDITION.split('?').enumerate() {
            if index > 0 {
                query.push_bind(pattern.clone());
            }
            query.push(part);
        }
        Ok(())
    }

    /// Adds conditions on the line `l` of the transaction `t`. Tags are not joined, so that a line counts once.
    pub fn push_line(&self, query: &mut QueryBuilder<Sqlite>) {
        if let Some(category) = self.category {
            query
                .push(" AND (l.category_id = ")
                .push_bind(category)
                .push(" OR l.transfer_id IN (SELECT id FROM transfers WHERE category_id = ")
                .push_bind(category)
                .push(") AND t.account_id IN (SELECT id FROM accounts WHERE type = 'onBudget'))");
        }
        if let Some(r#type) = self.r#type {
            query.push(" AND l.kind = ").push_bind(r#type);
        }
        if let Some(tag) = self.tag {
            query
                .push(
                    " AND EXISTS (SELECT 1 FROM line_tags g WHERE g.line_id = l.id AND g.tag_id = ",
                )
                .push_bind(tag)
                .push(")");
        }
    }

    fn has_line_condition(&self) -> bool {
        self.category.is_some() || self.tag.is_some() || self.r#type.is_some()
    }
}

/// Each question mark is the pattern. The lists of names are short and read once per query.
const TEXT_CONDITION: &str = " AND (
    t.payee REGEXP ?
    OR t.note REGEXP ?
    OR t.account_id IN (SELECT id FROM accounts WHERE name REGEXP ?)
    OR EXISTS (
        SELECT 1 FROM transaction_lines x LEFT JOIN transfers f ON f.id = x.transfer_id
        WHERE x.transaction_id = t.id AND (
            x.note REGEXP ?
            OR f.note REGEXP ?
            OR x.category_id IN (SELECT id FROM categories WHERE name REGEXP ?)
            OR f.category_id IN (SELECT id FROM categories WHERE name REGEXP ?)
            OR EXISTS (
                SELECT 1 FROM line_tags g WHERE g.line_id = x.id
                AND g.tag_id IN (SELECT id FROM tags WHERE name REGEXP ?)
            )
            OR EXISTS (
                SELECT 1 FROM transaction_lines o JOIN transactions s ON s.id = o.transaction_id
                WHERE o.transfer_id = x.transfer_id AND o.id <> x.id
                AND s.account_id IN (SELECT id FROM accounts WHERE name REGEXP ?)
            )
        )
    ))";

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Paging {
    /// `nextCursor` of the previous part.
    cursor: Option<String>,
    #[param(minimum = 1, maximum = 200, default = 50)]
    limit: Option<i64>,
}

/// Entries, newest first.
#[utoipa::path(
    get, path = "/transactions", tag = "transactions", params(Filter, Paging),
    responses((status = 200, body = EntryPage), (status = "default", body = ErrorBody))
)]
pub async fn list_entries(
    State(db): State<Db>,
    Query(filter): Query<Filter>,
    Query(paging): Query<Paging>,
) -> ApiResult<axum::Json<EntryPage>> {
    let limit = paging.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);

    let mut query = QueryBuilder::new("SELECT t.id, t.date FROM transactions t WHERE 1");
    filter.push_entry(&mut query)?;
    if filter.has_line_condition() {
        query.push(" AND EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id");
        filter.push_line(&mut query);
        query.push(")");
    }
    if let Some(cursor) = &paging.cursor {
        let (date, id) =
            parse_cursor(cursor).ok_or_else(|| ApiError::invalid("cursor", "Wrong cursor."))?;
        query.push(" AND (t.date, t.id) < (").push_bind(date);
        query.push(", ").push_bind(id).push(")");
    }
    query.push(" ORDER BY t.date DESC, t.id DESC LIMIT ");
    query.push_bind(limit + 1);

    let mut tx = db.reader().begin().await?;
    let mut page: Vec<(i64, Day)> = query.build_query_as().fetch_all(&mut *tx).await?;
    let more = page.len() as i64 > limit;
    page.truncate(limit as usize);
    let next_cursor = page
        .last()
        .filter(|_| more)
        .map(|(id, date)| format!("{}.{id}", date.as_str()));
    let ids: Vec<i64> = page.into_iter().map(|(id, _)| id).collect();
    Ok(axum::Json(EntryPage {
        entries: load(&mut tx, &ids).await?,
        next_cursor,
    }))
}

fn parse_cursor(cursor: &str) -> Option<(Day, i64)> {
    let (date, id) = cursor.split_once('.')?;
    Some((Day::parse(date)?, id.parse().ok()?))
}

#[utoipa::path(
    get, path = "/transactions/{id}", tag = "transactions", params(("id" = i64, Path)),
    responses((status = 200, body = Entry), (status = "default", body = ErrorBody))
)]
pub async fn get_entry(State(db): State<Db>, Path(id): Path<i64>) -> ApiResult<axum::Json<Entry>> {
    Ok(axum::Json(find(&db, id).await?))
}

pub async fn find(db: &Db, id: i64) -> ApiResult<Entry> {
    let mut tx = db.reader().begin().await?;
    load(&mut tx, &[id]).await?.pop().ok_or(ApiError::NotFound)
}

#[derive(sqlx::FromRow)]
struct EntryRow {
    id: i64,
    account_id: i64,
    currency: Currency,
    date: Day,
    amount: Amount,
    payee: Option<String>,
    note: Option<String>,
    pay_details_id: Option<i64>,
    created_by: String,
    version: i64,
}

#[derive(sqlx::FromRow)]
struct LineRow {
    id: i64,
    transaction_id: i64,
    kind: String,
    amount: Amount,
    category_id: Option<i64>,
    note: Option<String>,
}

#[derive(sqlx::FromRow)]
struct TransferRow {
    transaction_id: i64,
    transfer_id: i64,
    other_account_id: i64,
    category_id: Option<i64>,
    note: Option<String>,
}

/// Reads entries with their details, in the order of the list.
async fn load(conn: &mut SqliteConnection, ids: &[i64]) -> ApiResult<Vec<Entry>> {
    let list = serde_json::json!(ids).to_string();

    let entries: Vec<EntryRow> = sqlx::query_as(
        "SELECT t.id, t.account_id, a.currency, t.date, t.amount, t.payee, t.note,
                x.pay_id AS pay_details_id, u.name AS created_by, t.version
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         JOIN users u ON u.id = t.created_by
         LEFT JOIN pay_transactions x ON x.transaction_id = t.id
         WHERE t.id IN (SELECT value FROM json_each(?))
         ORDER BY t.date DESC, t.id DESC",
    )
    .bind(&list)
    .fetch_all(&mut *conn)
    .await?;

    let mut tags: HashMap<i64, Vec<i64>> = HashMap::new();
    let tag_rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT g.line_id, g.tag_id FROM line_tags g JOIN transaction_lines l ON l.id = g.line_id
         WHERE l.transaction_id IN (SELECT value FROM json_each(?)) ORDER BY g.tag_id",
    )
    .bind(&list)
    .fetch_all(&mut *conn)
    .await?;
    for (line, tag) in tag_rows {
        tags.entry(line).or_default().push(tag);
    }

    let mut kinds: HashMap<i64, EntryKind> = HashMap::new();
    let mut lines: HashMap<i64, Vec<Line>> = HashMap::new();
    let line_rows: Vec<LineRow> = sqlx::query_as(
        "SELECT id, transaction_id, kind, amount, category_id, note FROM transaction_lines
         WHERE transaction_id IN (SELECT value FROM json_each(?)) ORDER BY position",
    )
    .bind(&list)
    .fetch_all(&mut *conn)
    .await?;
    for row in line_rows {
        let r#type = match row.kind.as_str() {
            "income" => Ok(LineType::Income),
            "expense" => Ok(LineType::Expense),
            "refund" => Ok(LineType::Refund),
            "transfer" => Err(EntryKind::Transfer),
            "opening" => Err(EntryKind::Opening),
            _ => Err(EntryKind::Revaluation),
        };
        match (r#type, row.category_id) {
            (Ok(r#type), Some(category_id)) => {
                lines.entry(row.transaction_id).or_default().push(Line {
                    r#type,
                    amount: r#type.signed(row.amount),
                    category_id,
                    tag_ids: tags.remove(&row.id).unwrap_or_default(),
                    note: row.note,
                });
            }
            (Err(kind), _) => {
                kinds.insert(row.transaction_id, kind);
            }
            (Ok(_), None) => {
                let error = anyhow::anyhow!("line {} has no category", row.id);
                return Err(ApiError::Internal(error));
            }
        }
    }

    let transfer_rows: Vec<TransferRow> = sqlx::query_as(
        "SELECT l.transaction_id, l.transfer_id, t.account_id AS other_account_id,
                f.category_id, f.note
         FROM transaction_lines l
         JOIN transfers f ON f.id = l.transfer_id
         JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
         JOIN transactions t ON t.id = o.transaction_id
         WHERE l.transaction_id IN (SELECT value FROM json_each(?))",
    )
    .bind(&list)
    .fetch_all(&mut *conn)
    .await?;
    let mut transfers: HashMap<i64, TransferRow> = transfer_rows
        .into_iter()
        .map(|row| (row.transaction_id, row))
        .collect();

    Ok(entries
        .into_iter()
        .map(|row| {
            let transfer = transfers.remove(&row.id);
            Entry {
                id: row.id,
                kind: kinds.remove(&row.id).unwrap_or(EntryKind::Transaction),
                account_id: row.account_id,
                currency: row.currency,
                date: row.date,
                amount: row.amount,
                payee: row.payee,
                // The note of a transfer belongs to both sides.
                note: transfer
                    .as_ref()
                    .map_or(row.note, |transfer| transfer.note.clone()),
                lines: lines.remove(&row.id).unwrap_or_default(),
                transfer: transfer.map(|transfer| TransferLink {
                    id: transfer.transfer_id,
                    other_account_id: transfer.other_account_id,
                    category_id: transfer.category_id,
                }),
                pay_details_id: row.pay_details_id,
                created_by: row.created_by,
                version: row.version,
            }
        })
        .collect())
}
