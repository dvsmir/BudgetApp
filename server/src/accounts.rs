//! Accounts with their opening balances, current balances and value updates.

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::auth::User;
use crate::bank_number;
use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody, name_taken};
use crate::extract::{Json, Path, Query, Version};
use crate::interest::{self, InterestFrom, Percentages, RepaymentYear};
use crate::keywords::{self, Keywords, Owner};
use crate::ledger::{self, Reason, Table, ValueAmount, ValueChange, ValueUpdateItem, claim};
use crate::money::{Amount, Currency};
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "camelCase")]
#[sqlx(rename_all = "camelCase")]
pub enum AccountType {
    /// Everyday money that is budgeted.
    OnBudget,
    /// An asset or a loan. It has no income or expenses, only transfers and value updates.
    Tracking,
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    id: i64,
    name: String,
    currency: Currency,
    r#type: AccountType,
    opening_balance: Amount,
    opening_date: Day,
    /// The IBAN or the bank's own number of the account, without spaces, in capitals.
    bank_number: Option<String>,
    /// The opening balance, all entries and the calculated interest of repayments together.
    balance: Amount,
    archived: bool,
    /// Whether money paid to it is a regular repayment, such as to a mortgage. Only for a
    /// tracking account.
    repayments: bool,
    /// The part of each repayment that is interest, by date. It counts only while the account has
    /// regular repayments.
    #[sqlx(try_from = "String")]
    #[schema(value_type = Vec<InterestFrom>)]
    interest: Percentages,
    /// Whether it has entries besides the opening balance, or planned savings. Then its currency
    /// and type are fixed, and it can be archived but not deleted.
    used: bool,
    /// Whether savings are planned for it.
    #[serde(skip)]
    planned: bool,
    /// Words that make a row of a bank statement a transfer with this account, when no IBAN
    /// shows it.
    #[sqlx(try_from = "String")]
    #[schema(value_type = Vec<String>)]
    keywords: Keywords,
    version: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewAccount {
    pub name: String,
    pub currency: Currency,
    pub r#type: AccountType,
    pub opening_balance: Amount,
    pub opening_date: Day,
    /// An IBAN or the bank's own number. Spaces and dots do not count.
    #[serde(default)]
    #[schema(required = false)]
    pub bank_number: Option<String>,
    /// Whether money paid to it is a regular repayment. Only for a tracking account.
    #[serde(default)]
    #[schema(required = false)]
    pub repayments: bool,
    /// The part of each repayment that is interest. Only with regular repayments.
    #[serde(default)]
    #[schema(required = false)]
    pub interest: Vec<InterestFrom>,
}

/// The fields to change.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountChange {
    name: Option<String>,
    currency: Option<Currency>,
    r#type: Option<AccountType>,
    opening_balance: Option<Amount>,
    opening_date: Option<Day>,
    archived: Option<bool>,
    /// An empty text removes the number.
    bank_number: Option<String>,
    /// An account that becomes on-budget loses it.
    repayments: Option<bool>,
    /// All its interest percentages, which replace the ones it has.
    interest: Option<Vec<InterestFrom>>,
    /// All its keywords, which replace the ones it has.
    keywords: Option<Vec<String>>,
}

/// A value update of a tracking account: either the value at the end of the date, whose
/// difference from the balance is recorded, or the change itself.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ValueUpdate {
    date: Day,
    /// What the account is worth at the end of the date.
    value: Option<Amount>,
    /// The change itself, such as interest of 12.34.
    change: Option<Amount>,
    /// Required with a change. A stated value is a market change unless another is given.
    reason: Option<Reason>,
    payee: Option<String>,
    note: Option<String>,
}

/// What can be changed of a value update. An empty payee or note removes it.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ValueUpdateChange {
    reason: Option<Reason>,
    payee: Option<String>,
    note: Option<String>,
}

const SELECT: &str = concat!(
    "SELECT a.id, a.name, a.currency, a.type, a.archived, a.version, a.bank_number,
         a.repayments, ",
    interest::of_account!(),
    " AS interest, ",
    keywords::of_account!(),
    " AS keywords,
        o.amount AS opening_balance, o.date AS opening_date,
        (SELECT sum(amount) FROM ledger_lines WHERE account_id = a.id) AS balance,
        (SELECT count(*) FROM transactions WHERE account_id = a.id) > 1
            OR EXISTS (SELECT 1 FROM planned_savings WHERE account_id = a.id) AS used,
        EXISTS (SELECT 1 FROM planned_savings WHERE account_id = a.id) AS planned
    FROM accounts a
    JOIN transactions o ON o.account_id = a.id
    JOIN transaction_lines l ON l.transaction_id = o.id AND l.kind = 'opening'
    WHERE ?1 IS NULL OR a.id = ?1
    ORDER BY a.name_key"
);

async fn find(db: &Db, id: i64) -> ApiResult<Account> {
    sqlx::query_as(SELECT)
        .bind(id)
        .fetch_optional(db.reader())
        .await?
        .ok_or(ApiError::NotFound)
}

/// All accounts, including archived ones.
#[utoipa::path(
    get, path = "/accounts", tag = "accounts",
    responses((status = 200, body = [Account]), (status = "default", body = ErrorBody))
)]
pub async fn list_accounts(State(db): State<Db>) -> ApiResult<axum::Json<Vec<Account>>> {
    let all = sqlx::query_as(SELECT)
        .bind(None::<i64>)
        .fetch_all(db.reader())
        .await?;
    Ok(axum::Json(all))
}

#[utoipa::path(
    post, path = "/accounts", tag = "accounts", request_body = NewAccount,
    responses((status = 201, body = Account), (status = "default", body = ErrorBody))
)]
pub async fn add_account(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Json(input): Json<NewAccount>,
) -> ApiResult<(StatusCode, axum::Json<Account>)> {
    let mut tx = db.write().await?;
    let id = insert(&mut tx, user.id, &input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, axum::Json(find(&db, id).await?)))
}

/// Whether an account of a type has regular repayments: as asked, or else as it has. An on-budget
/// account never has them.
fn repayments(r#type: AccountType, asked: Option<bool>, has: bool) -> ApiResult<bool> {
    match r#type {
        AccountType::Tracking => Ok(asked.unwrap_or(has)),
        AccountType::OnBudget if asked == Some(true) => Err(ApiError::invalid(
            "repayments",
            "Only a tracking account has regular repayments.",
        )),
        AccountType::OnBudget => Ok(false),
    }
}

/// Adds an account with its number and its opening balance, which the user records.
pub async fn insert(conn: &mut SqliteConnection, user: i64, input: &NewAccount) -> ApiResult<i64> {
    let name = text::name(&input.name)?;
    let repayments = repayments(input.r#type, Some(input.repayments), false)?;
    let percentages = interest::check(&input.interest, repayments)?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO accounts (name, name_key, currency, type, repayments)
         VALUES (?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(name.shown)
    .bind(name.key)
    .bind(input.currency)
    .bind(input.r#type)
    .bind(repayments)
    .fetch_one(&mut *conn)
    .await
    .map_err(name_taken)?;
    if let Some(number) = &input.bank_number {
        set_bank_number(conn, id, number).await?;
    }
    interest::replace(conn, id, &percentages).await?;
    ledger::add_opening(conn, user, id, &input.opening_date, input.opening_balance).await?;
    Ok(id)
}

#[utoipa::path(
    patch, path = "/accounts/{id}", tag = "accounts",
    params(("id" = i64, Path), Version), request_body = AccountChange,
    responses((status = 200, body = Account), (status = "default", body = ErrorBody))
)]
pub async fn change_account(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<AccountChange>,
) -> ApiResult<axum::Json<Account>> {
    let name = input.name.as_deref().map(text::name).transpose()?;
    let (shown, key) = name.map(|n| (n.shown, n.key)).unzip();
    let words = input
        .keywords
        .as_deref()
        .map(|list| keywords::clean(list, "account"))
        .transpose()?;
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Accounts, id, version).await?;
    if let Some(words) = &words {
        keywords::replace(&mut tx, Owner::Account(id), words).await?;
    }
    let current: Account = sqlx::query_as(SELECT).bind(id).fetch_one(&mut *tx).await?;
    if current.used {
        for (field, changed) in [
            (
                "currency",
                input.currency.is_some_and(|c| c != current.currency),
            ),
            ("type", input.r#type.is_some_and(|t| t != current.r#type)),
        ] {
            if changed {
                let has = if current.planned {
                    "savings are planned for the account"
                } else {
                    "the account has entries"
                };
                return Err(ApiError::invalid(
                    field,
                    format!("The {field} cannot be changed because {has}."),
                ));
            }
        }
    }
    let r#type = input.r#type.unwrap_or(current.r#type);
    let repayments = repayments(r#type, input.repayments, current.repayments)?;
    // They stay when regular repayments are turned off, but an on-budget account has none.
    let percentages = match (&input.interest, r#type) {
        (Some(list), _) => Some(interest::check(list, repayments)?),
        (None, AccountType::OnBudget) => Some(Percentages::default()),
        (None, AccountType::Tracking) => None,
    };
    sqlx::query(
        "UPDATE accounts SET name = coalesce(?, name), name_key = coalesce(?, name_key),
             currency = coalesce(?, currency), type = ?,
             archived = coalesce(?, archived), repayments = ?
         WHERE id = ?",
    )
    .bind(shown)
    .bind(key)
    .bind(input.currency)
    .bind(r#type)
    .bind(input.archived)
    .bind(repayments)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(name_taken)?;
    if let Some(percentages) = &percentages {
        interest::replace(&mut tx, id, percentages).await?;
    }
    if let Some(number) = &input.bank_number {
        set_bank_number(&mut tx, id, number).await?;
    }
    if input.opening_balance.is_some() || input.opening_date.is_some() {
        let date = input.opening_date.as_ref();
        ledger::change_opening(&mut tx, id, date, input.opening_balance).await?;
    }
    tx.commit().await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Gives an account a bank account number, or removes it for an empty text. No two accounts
/// have the same number. Writes are one at a time, so the check cannot miss another write.
pub async fn set_bank_number(conn: &mut SqliteConnection, id: i64, input: &str) -> ApiResult<()> {
    let shown = bank_number::normalise(input).map_err(|m| ApiError::invalid("bankNumber", m))?;
    let key = shown.as_deref().map(bank_number::key);
    if let Some(key) = &key {
        let holder: Option<String> =
            sqlx::query_scalar("SELECT name FROM accounts WHERE bank_number_key = ? AND id <> ?")
                .bind(key)
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?;
        if let Some(holder) = holder {
            return Err(ApiError::invalid(
                "bankNumber",
                format!("The account \"{holder}\" has this number."),
            ));
        }
    }
    sqlx::query("UPDATE accounts SET bank_number = ?, bank_number_key = ? WHERE id = ?")
        .bind(shown)
        .bind(key)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Delete an account that has only an opening balance.
#[utoipa::path(
    delete, path = "/accounts/{id}", tag = "accounts", params(("id" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_account(
    State(db): State<Db>,
    Path(id): Path<i64>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Accounts, id, version).await?;
    let account: Account = sqlx::query_as(SELECT).bind(id).fetch_one(&mut *tx).await?;
    if account.planned {
        return Err(ApiError::InUse("account with planned savings"));
    }
    if account.used {
        return Err(ApiError::InUse("account"));
    }
    ledger::delete_opening(&mut tx, id).await?;
    sqlx::query("DELETE FROM accounts WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The value updates of an account, newest first.
#[utoipa::path(
    get, path = "/accounts/{id}/value-updates", tag = "accounts", params(("id" = i64, Path)),
    responses((status = 200, body = Vec<ValueUpdateItem>), (status = "default", body = ErrorBody))
)]
pub async fn list_value_updates(
    State(db): State<Db>,
    Path(id): Path<i64>,
) -> ApiResult<axum::Json<Vec<ValueUpdateItem>>> {
    Ok(axum::Json(ledger::value_updates(&db, id).await?))
}

/// The regular repayments to an account per year, newest first, with their calculated interest.
#[utoipa::path(
    get, path = "/accounts/{id}/repayments", tag = "accounts", params(("id" = i64, Path)),
    responses((status = 200, body = Vec<RepaymentYear>), (status = "default", body = ErrorBody))
)]
pub async fn list_repayments(
    State(db): State<Db>,
    Path(id): Path<i64>,
) -> ApiResult<axum::Json<Vec<RepaymentYear>>> {
    find(&db, id).await?;
    let mut conn = db.reader().acquire().await?;
    Ok(axum::Json(interest::repayments(&mut conn, id).await?))
}

/// Record a value update of a tracking account: state what it is worth, which records the
/// difference from its balance if there is one, or give the change itself.
#[utoipa::path(
    post, path = "/accounts/{id}/value-updates", tag = "accounts",
    params(("id" = i64, Path)), request_body = ValueUpdate,
    responses((status = 200, body = Account), (status = "default", body = ErrorBody))
)]
pub async fn add_value_update(
    State(db): State<Db>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
    Json(input): Json<ValueUpdate>,
) -> ApiResult<axum::Json<Account>> {
    let amount = match (input.value, input.change) {
        (Some(value), None) => ValueAmount::Stated(value),
        (None, Some(change)) => ValueAmount::Change(change),
        _ => {
            return Err(ApiError::invalid(
                "value",
                "Give either the new value or the change.",
            ));
        }
    };
    let reason = match (amount, input.reason) {
        (_, Some(reason)) => reason,
        (ValueAmount::Stated(_), None) => Reason::Market,
        (ValueAmount::Change(_), None) => {
            return Err(ApiError::invalid("reason", "Choose a reason."));
        }
    };
    let change = ValueChange {
        date: input.date,
        amount,
        reason,
        payee: input.payee,
        note: input.note,
    };
    ledger::add_value_update(&db, user.id, id, change).await?;
    Ok(axum::Json(find(&db, id).await?))
}

/// Change the reason, payee or note of a value update. Its amount and date stay.
#[utoipa::path(
    patch, path = "/accounts/{id}/value-updates/{entryId}", tag = "accounts",
    params(("id" = i64, Path), ("entryId" = i64, Path), Version),
    request_body = ValueUpdateChange,
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn change_value_update(
    State(db): State<Db>,
    Path((id, entry)): Path<(i64, i64)>,
    Query(Version { version }): Query<Version>,
    Json(input): Json<ValueUpdateChange>,
) -> ApiResult<StatusCode> {
    ledger::change_value_update(
        &db,
        id,
        entry,
        version,
        input.reason,
        input.payee,
        input.note,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete, path = "/accounts/{id}/value-updates/{entryId}", tag = "accounts",
    params(("id" = i64, Path), ("entryId" = i64, Path), Version),
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn delete_value_update(
    State(db): State<Db>,
    Path((id, entry)): Path<(i64, i64)>,
    Query(Version { version }): Query<Version>,
) -> ApiResult<StatusCode> {
    ledger::delete_value_update(&db, id, entry, version).await?;
    Ok(StatusCode::NO_CONTENT)
}
