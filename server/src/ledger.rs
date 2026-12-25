//! The only module that writes entries, their lines and transfers.
//!
//! It keeps the rules that the database cannot check itself: lines add up to the entry,
//! a transfer has exactly two sides, and categories and accounts fit the kind of entry.
//! Each public function runs in one database transaction, so a refused change saves nothing.

use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::accounts::AccountType;
use crate::categories::CategoryType;
use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use crate::money::{Amount, Currency, Money};
use crate::text;

const MAX_LINES: usize = 100;
pub const MAX_PAYEE: usize = 200;
pub const MAX_NOTE: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum LineType {
    Income,
    Expense,
    Refund,
}

impl LineType {
    /// Refunds reduce spending, so they use the categories of expenses.
    pub fn category_type(self) -> CategoryType {
        match self {
            Self::Income => CategoryType::Income,
            Self::Expense | Self::Refund => CategoryType::Expense,
        }
    }

    /// Turns the positive amount of a line into its effect on the balance, and back.
    pub fn signed(self, amount: Amount) -> Amount {
        match self {
            Self::Income | Self::Refund => amount,
            Self::Expense => amount.negated(),
        }
    }
}

/// Part of a transaction, with what the money was for.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineInput {
    pub r#type: LineType,
    /// Greater than zero. The type decides the direction.
    pub amount: Amount,
    /// Income category for income, expense category for expenses and refunds.
    pub category_id: i64,
    /// Only for expenses and refunds.
    #[serde(default)]
    #[schema(required = false)]
    pub tag_ids: Vec<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransactionInput {
    pub account_id: i64,
    pub date: Day,
    /// Change of the account balance: negative when money leaves. Must equal the sum of the
    /// lines, with expenses counted as negative.
    pub amount: Amount,
    pub payee: Option<String>,
    pub note: Option<String>,
    #[schema(min_items = 1, max_items = 100)]
    pub lines: Vec<LineInput>,
}

/// One side of a transfer.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransferSide {
    pub account_id: i64,
    /// Greater than zero, in the currency of the account.
    pub amount: Amount,
    pub date: Day,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransferInput {
    pub from: TransferSide,
    pub to: TransferSide,
    /// Expense category whose money is moved. Only for an exchange between on-budget accounts,
    /// or when exactly one account is on-budget.
    pub category_id: Option<i64>,
    pub note: Option<String>,
}

/// Tables whose records have a version.
#[derive(Debug, Clone, Copy)]
pub enum Table {
    Accounts,
    Categories,
    CategoryGroups,
    Tags,
    Transactions,
    Transfers,
    PayDetails,
}

/// Confirms that a change is based on the current version of a record, and counts the version up.
pub async fn claim(
    conn: &mut SqliteConnection,
    table: Table,
    id: i64,
    version: i64,
) -> ApiResult<()> {
    let (update, exists) = match table {
        Table::Accounts => (
            "UPDATE accounts SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?)",
        ),
        Table::Categories => (
            "UPDATE categories SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM categories WHERE id = ?)",
        ),
        Table::CategoryGroups => (
            "UPDATE category_groups SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM category_groups WHERE id = ?)",
        ),
        Table::Tags => (
            "UPDATE tags SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM tags WHERE id = ?)",
        ),
        Table::Transactions => (
            "UPDATE transactions SET version = version + 1, updated_at = unixepoch()
             WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM transactions WHERE id = ?)",
        ),
        Table::Transfers => (
            "UPDATE transfers SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM transfers WHERE id = ?)",
        ),
        Table::PayDetails => (
            "UPDATE pay_details SET version = version + 1 WHERE id = ? AND version = ?",
            "SELECT EXISTS (SELECT 1 FROM pay_details WHERE id = ?)",
        ),
    };
    let claimed = sqlx::query(update)
        .bind(id)
        .bind(version)
        .execute(&mut *conn)
        .await?;
    if claimed.rows_affected() == 1 {
        return Ok(());
    }
    let exists: bool = sqlx::query_scalar(exists).bind(id).fetch_one(conn).await?;
    Err(if exists {
        ApiError::VersionConflict
    } else {
        ApiError::NotFound
    })
}

// --- Transactions ---

pub async fn add_transaction(db: &Db, user: i64, input: &TransactionInput) -> ApiResult<i64> {
    let mut tx = db.write().await?;
    check_transaction(&mut tx, input, None).await?;
    let entry = NewEntry {
        account: input.account_id,
        date: &input.date,
        amount: input.amount,
        payee: text::optional("payee", &input.payee, MAX_PAYEE)?,
        note: text::optional("note", &input.note, MAX_NOTE)?,
    };
    let id = insert_entry(&mut tx, user, entry).await?;
    insert_lines(&mut tx, id, &input.lines).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn change_transaction(
    db: &Db,
    id: i64,
    version: i64,
    input: &TransactionInput,
) -> ApiResult<()> {
    let mut tx = db.write().await?;
    only_transaction(&mut tx, id).await?;
    claim(&mut tx, Table::Transactions, id, version).await?;
    check_transaction(&mut tx, input, Some(id)).await?;
    sqlx::query(
        "UPDATE transactions SET account_id = ?, date = ?, amount = ?, payee = ?, note = ?
         WHERE id = ?",
    )
    .bind(input.account_id)
    .bind(&input.date)
    .bind(input.amount)
    .bind(text::optional("payee", &input.payee, MAX_PAYEE)?)
    .bind(text::optional("note", &input.note, MAX_NOTE)?)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM transaction_lines WHERE transaction_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    insert_lines(&mut tx, id, &input.lines).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn delete_transaction(db: &Db, id: i64, version: i64) -> ApiResult<()> {
    let mut tx = db.write().await?;
    only_transaction(&mut tx, id).await?;
    claim(&mut tx, Table::Transactions, id, version).await?;
    delete_entry(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

/// Refuses entries that belong to a transfer or to an account.
async fn only_transaction(conn: &mut SqliteConnection, id: i64) -> ApiResult<()> {
    let (kind, transfer): (String, Option<i64>) = sqlx::query_as(
        "SELECT kind, transfer_id FROM transaction_lines WHERE transaction_id = ? LIMIT 1",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)?;
    match (transfer, kind.as_str()) {
        (Some(transfer), _) => Err(ApiError::PartOfTransfer(transfer)),
        (None, "opening" | "revaluation") => Err(ApiError::PartOfAccount),
        _ => Ok(()),
    }
}

/// `current` is the entry that is being changed. It may keep what was archived since.
async fn check_transaction(
    conn: &mut SqliteConnection,
    input: &TransactionInput,
    current: Option<i64>,
) -> ApiResult<()> {
    let account = Account::load(conn, "accountId", input.account_id).await?;
    if account.r#type == AccountType::Tracking {
        return Err(ApiError::invalid(
            "accountId",
            "This is a tracking account. It has no income, expenses or refunds. \
             Record a transfer or update its value instead.",
        ));
    }
    if account.archived {
        let kept: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM transactions WHERE id = ? AND account_id = ?)",
        )
        .bind(current)
        .bind(input.account_id)
        .fetch_one(&mut *conn)
        .await?;
        if !kept {
            return Err(ApiError::invalid("accountId", "This account is archived."));
        }
    }

    if input.lines.is_empty() {
        return Err(ApiError::invalid("lines", "Add at least one line."));
    }
    if input.lines.len() > MAX_LINES {
        return Err(ApiError::invalid("lines", "There are too many lines."));
    }
    let mut sum = Money::new(Amount::ZERO, account.currency);
    for (index, line) in input.lines.iter().enumerate() {
        let field = |name: &str| format!("lines.{index}.{name}");
        if !line.amount.is_positive() {
            return Err(ApiError::invalid(
                field("amount"),
                "The amount must be greater than zero.",
            ));
        }
        let wanted = line.r#type.category_type();
        check_category(conn, &field("categoryId"), line.category_id, wanted, || {
            sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM transaction_lines
                 WHERE transaction_id = ? AND category_id = ?)",
            )
            .bind(current)
            .bind(line.category_id)
        })
        .await?;
        if line.r#type == LineType::Income && !line.tag_ids.is_empty() {
            return Err(ApiError::invalid(
                field("tagIds"),
                "Only expenses and refunds can have tags.",
            ));
        }
        for tag in &line.tag_ids {
            check_tag(conn, &field("tagIds"), *tag, current).await?;
        }
        text::optional(&field("note"), &line.note, MAX_NOTE)?;
        sum = sum
            .plus(Money::new(
                line.r#type.signed(line.amount),
                account.currency,
            ))
            .map_err(|_| ApiError::invalid("lines", "The amounts are too large."))?;
    }
    if sum.amount != input.amount {
        return Err(ApiError::invalid(
            "amount",
            format!(
                "The lines add up to {}, but the total is {}.",
                sum.amount, input.amount
            ),
        ));
    }
    Ok(())
}

type Exists<'q> = sqlx::query::QueryScalar<'q, sqlx::Sqlite, bool, sqlx::sqlite::SqliteArguments>;

/// `kept` finds out whether the changed record already uses this category.
async fn check_category<'q>(
    conn: &mut SqliteConnection,
    field: &str,
    id: i64,
    wanted: CategoryType,
    kept: impl FnOnce() -> Exists<'q>,
) -> ApiResult<()> {
    let found: Option<(CategoryType, bool)> =
        sqlx::query_as("SELECT type, archived FROM categories WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((r#type, archived)) = found else {
        return Err(ApiError::invalid(field, "This category does not exist."));
    };
    if r#type != wanted {
        return Err(ApiError::invalid(
            field,
            match wanted {
                CategoryType::Income => "Choose an income category.",
                CategoryType::Expense => "Choose an expense category.",
            },
        ));
    }
    if archived && !kept().fetch_one(conn).await? {
        return Err(ApiError::invalid(field, "This category is archived."));
    }
    Ok(())
}

async fn check_tag(
    conn: &mut SqliteConnection,
    field: &str,
    id: i64,
    current: Option<i64>,
) -> ApiResult<()> {
    let archived: Option<bool> = sqlx::query_scalar("SELECT archived FROM tags WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(archived) = archived else {
        return Err(ApiError::invalid(field, "This tag does not exist."));
    };
    if archived {
        let kept: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM line_tags g JOIN transaction_lines l ON l.id = g.line_id
             WHERE l.transaction_id = ? AND g.tag_id = ?)",
        )
        .bind(current)
        .bind(id)
        .fetch_one(conn)
        .await?;
        if !kept {
            return Err(ApiError::invalid(field, "This tag is archived."));
        }
    }
    Ok(())
}

async fn insert_lines(
    conn: &mut SqliteConnection,
    entry: i64,
    lines: &[LineInput],
) -> ApiResult<()> {
    for (position, line) in (0i64..).zip(lines) {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO transaction_lines
                 (transaction_id, position, kind, amount, category_id, note)
             VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(entry)
        .bind(position)
        .bind(line.r#type)
        .bind(line.r#type.signed(line.amount))
        .bind(line.category_id)
        .bind(text::optional("note", &line.note, MAX_NOTE)?)
        .fetch_one(&mut *conn)
        .await?;
        for tag in &line.tag_ids {
            sqlx::query(
                "INSERT INTO line_tags (line_id, tag_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            )
            .bind(id)
            .bind(tag)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

// --- Transfers ---

pub async fn add_transfer(db: &Db, user: i64, input: &TransferInput) -> ApiResult<i64> {
    let mut tx = db.write().await?;
    check_transfer(&mut tx, input, None).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO transfers (category_id, note, created_by) VALUES (?, ?, ?) RETURNING id",
    )
    .bind(input.category_id)
    .bind(text::optional("note", &input.note, MAX_NOTE)?)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    for (side, amount) in sides(input) {
        let entry = NewEntry {
            account: side.account_id,
            date: &side.date,
            amount,
            payee: None,
            note: None,
        };
        let entry = insert_entry(&mut tx, user, entry).await?;
        sqlx::query(
            "INSERT INTO transaction_lines (transaction_id, position, kind, amount, transfer_id)
             VALUES (?, 0, 'transfer', ?, ?)",
        )
        .bind(entry)
        .bind(amount)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn change_transfer(
    db: &Db,
    id: i64,
    version: i64,
    input: &TransferInput,
) -> ApiResult<()> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Transfers, id, version).await?;
    check_transfer(&mut tx, input, Some(id)).await?;
    sqlx::query("UPDATE transfers SET category_id = ?, note = ? WHERE id = ?")
        .bind(input.category_id)
        .bind(text::optional("note", &input.note, MAX_NOTE)?)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (side, amount) in sides(input) {
        let entry: i64 = sqlx::query_scalar(
            "UPDATE transaction_lines SET amount = ?1
             WHERE transfer_id = ?2 AND (amount < 0) = (?1 < 0) RETURNING transaction_id",
        )
        .bind(amount)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE transactions SET account_id = ?, date = ?, amount = ?,
                 version = version + 1, updated_at = unixepoch()
             WHERE id = ?",
        )
        .bind(side.account_id)
        .bind(&side.date)
        .bind(amount)
        .bind(entry)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete_transfer(db: &Db, id: i64, version: i64) -> ApiResult<()> {
    let mut tx = db.write().await?;
    claim(&mut tx, Table::Transfers, id, version).await?;
    sqlx::query(
        "DELETE FROM transactions
         WHERE id IN (SELECT transaction_id FROM transaction_lines WHERE transfer_id = ?)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM transfers WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// The sides with their effect on the balances.
fn sides(input: &TransferInput) -> [(&TransferSide, Amount); 2] {
    [
        (&input.from, input.from.amount.negated()),
        (&input.to, input.to.amount),
    ]
}

async fn check_transfer(
    conn: &mut SqliteConnection,
    input: &TransferInput,
    current: Option<i64>,
) -> ApiResult<()> {
    let from = Account::load(conn, "from.accountId", input.from.account_id).await?;
    let to = Account::load(conn, "to.accountId", input.to.account_id).await?;
    if input.from.account_id == input.to.account_id {
        return Err(ApiError::invalid(
            "to.accountId",
            "Choose two different accounts.",
        ));
    }
    for (name, side, account) in [("from", &input.from, &from), ("to", &input.to, &to)] {
        if !side.amount.is_positive() {
            return Err(ApiError::invalid(
                format!("{name}.amount"),
                "The amount must be greater than zero.",
            ));
        }
        if account.archived {
            let kept: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM transaction_lines l
                 JOIN transactions t ON t.id = l.transaction_id
                 WHERE l.transfer_id = ? AND t.account_id = ?)",
            )
            .bind(current)
            .bind(side.account_id)
            .fetch_one(&mut *conn)
            .await?;
            if !kept {
                return Err(ApiError::invalid(
                    format!("{name}.accountId"),
                    "This account is archived.",
                ));
            }
        }
    }
    if from.currency == to.currency && input.from.amount != input.to.amount {
        return Err(ApiError::invalid(
            "to.amount",
            "Both amounts must be equal in the same currency. Add a fee as a separate expense.",
        ));
    }
    if let Some(category) = input.category_id {
        if !allows_category(&from, &to) {
            return Err(ApiError::invalid(
                "categoryId",
                "This transfer does not change what the money is for, so it has no category.",
            ));
        }
        check_category(conn, "categoryId", category, CategoryType::Expense, || {
            sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM transfers WHERE id = ? AND category_id = ?)",
            )
            .bind(current)
            .bind(category)
        })
        .await?;
    }
    text::optional("note", &input.note, MAX_NOTE)?;
    Ok(())
}

fn allows_category(from: &Account, to: &Account) -> bool {
    transfer_allows_category((from.r#type, from.currency), (to.r#type, to.currency))
}

/// Only these transfers move money out of a category or between currencies.
pub fn transfer_allows_category(
    from: (AccountType, Currency),
    to: (AccountType, Currency),
) -> bool {
    match (from.0, to.0) {
        (AccountType::OnBudget, AccountType::OnBudget) => from.1 != to.1,
        (AccountType::Tracking, AccountType::Tracking) => false,
        _ => true,
    }
}

// --- Opening balances and value updates ---

/// Every account has exactly one opening entry, also when the balance is zero.
pub async fn add_opening(
    conn: &mut SqliteConnection,
    user: i64,
    account: i64,
    date: &Day,
    amount: Amount,
) -> ApiResult<()> {
    let entry = NewEntry {
        account,
        date,
        amount,
        payee: None,
        note: None,
    };
    let id = insert_entry(conn, user, entry).await?;
    insert_plain_line(conn, id, "opening", amount).await
}

pub async fn change_opening(
    conn: &mut SqliteConnection,
    account: i64,
    date: Option<&Day>,
    amount: Option<Amount>,
) -> ApiResult<()> {
    let id: i64 = sqlx::query_scalar(
        "UPDATE transactions
         SET date = coalesce(?, date), amount = coalesce(?, amount),
             version = version + 1, updated_at = unixepoch()
         WHERE account_id = ? AND id IN
             (SELECT transaction_id FROM transaction_lines WHERE kind = 'opening')
         RETURNING id",
    )
    .bind(date)
    .bind(amount)
    .bind(account)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE transaction_lines SET amount = coalesce(?, amount) WHERE transaction_id = ?",
    )
    .bind(amount)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Removes the opening entry of an account that has no other entries.
pub async fn delete_opening(conn: &mut SqliteConnection, account: i64) -> ApiResult<()> {
    sqlx::query("DELETE FROM transactions WHERE account_id = ?")
        .bind(account)
        .execute(conn)
        .await?;
    Ok(())
}

/// Why a value update changed a tracking account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Reason {
    Interest,
    Dividend,
    Costs,
    /// Market change: what the account is worth changed by itself.
    Market,
}

impl Reason {
    /// The rule of the reason for the amount of a value update, as a message.
    pub fn refuses(self, amount: Amount) -> Option<&'static str> {
        if amount == Amount::ZERO {
            Some("A value update is not zero.")
        } else if self == Self::Dividend && amount.is_negative() {
            Some("A dividend is above zero.")
        } else {
            None
        }
    }
}

/// How the amount of a value update is given.
#[derive(Debug, Clone, Copy)]
pub enum ValueAmount {
    /// What the account is worth at the end of the date. The difference is recorded.
    Stated(Amount),
    /// The change itself.
    Change(Amount),
}

pub struct ValueChange {
    pub date: Day,
    pub amount: ValueAmount,
    pub reason: Reason,
    pub payee: Option<String>,
    pub note: Option<String>,
}

/// Records a value update, from a stated value or a change. A stated value equal to the
/// balance at the end of the date records nothing.
pub async fn add_value_update(
    db: &Db,
    user: i64,
    account_id: i64,
    change: ValueChange,
) -> ApiResult<()> {
    let field = match change.amount {
        ValueAmount::Stated(_) => "value",
        ValueAmount::Change(_) => "change",
    };
    let payee = text::optional("payee", &change.payee, MAX_PAYEE)?;
    let note = text::optional("note", &change.note, MAX_NOTE)?;
    let mut tx = db.write().await?;
    let account = Account::find(&mut tx, account_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if account.r#type != AccountType::Tracking {
        return Err(ApiError::invalid(
            field,
            "Only a tracking account has value updates.",
        ));
    }
    if account.archived {
        return Err(ApiError::invalid(field, "This account is archived."));
    }
    let amount = match change.amount {
        ValueAmount::Change(amount) => {
            if amount == Amount::ZERO {
                return Err(ApiError::invalid(field, "A change is not zero."));
            }
            amount
        }
        ValueAmount::Stated(value) => {
            let balance: Amount = sqlx::query_scalar(
                "SELECT coalesce(sum(amount), 0) FROM ledger_lines
                 WHERE account_id = ? AND date <= ?",
            )
            .bind(account_id)
            .bind(&change.date)
            .fetch_one(&mut *tx)
            .await?;
            let difference = value
                .minus(balance)
                .ok_or_else(|| ApiError::invalid(field, "The value is too large."))?;
            if difference == Amount::ZERO {
                return Ok(());
            }
            difference
        }
    };
    if let Some(message) = change.reason.refuses(amount) {
        return Err(ApiError::invalid("reason", message));
    }
    let entry = NewEntry {
        account: account_id,
        date: &change.date,
        amount,
        payee,
        note,
    };
    let id = insert_entry(&mut tx, user, entry).await?;
    sqlx::query(
        "INSERT INTO transaction_lines (transaction_id, position, kind, amount, reason)
         VALUES (?, 0, 'revaluation', ?, ?)",
    )
    .bind(id)
    .bind(amount)
    .bind(change.reason)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// A value update as the page of its account lists it.
#[derive(Serialize, sqlx::FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ValueUpdateItem {
    pub id: i64,
    pub date: Day,
    pub amount: Amount,
    pub reason: Reason,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub version: i64,
}

/// The value updates of an account, newest first. An on-budget account has none.
pub async fn value_updates(db: &Db, account: i64) -> ApiResult<Vec<ValueUpdateItem>> {
    let mut conn = db.reader().acquire().await?;
    if Account::find(&mut conn, account).await?.is_none() {
        return Err(ApiError::NotFound);
    }
    Ok(sqlx::query_as(
        "SELECT t.id, t.date, t.amount, l.reason, t.payee, t.note, t.version
         FROM transactions t JOIN transaction_lines l ON l.transaction_id = t.id
         WHERE t.account_id = ? AND l.kind = 'revaluation'
         ORDER BY t.date DESC, t.id DESC",
    )
    .bind(account)
    .fetch_all(&mut *conn)
    .await?)
}

/// Changes the reason, payee and note of a value update. Its amount and date stay. A payee or
/// note that is given replaces the one there, and an empty one removes it.
pub async fn change_value_update(
    db: &Db,
    account: i64,
    entry: i64,
    version: i64,
    reason: Option<Reason>,
    payee: Option<String>,
    note: Option<String>,
) -> ApiResult<()> {
    let payee = payee
        .map(|p| text::optional("payee", &Some(p), MAX_PAYEE))
        .transpose()?;
    let note = note
        .map(|n| text::optional("note", &Some(n), MAX_NOTE))
        .transpose()?;
    let mut tx = db.write().await?;
    let amount: Option<Amount> = sqlx::query_scalar(
        "SELECT t.amount FROM transactions t
         JOIN transaction_lines l ON l.transaction_id = t.id
         WHERE t.id = ? AND t.account_id = ? AND l.kind = 'revaluation'",
    )
    .bind(entry)
    .bind(account)
    .fetch_optional(&mut *tx)
    .await?;
    let amount = amount.ok_or(ApiError::NotFound)?;
    claim(&mut tx, Table::Transactions, entry, version).await?;
    if let Some(reason) = reason {
        if let Some(message) = reason.refuses(amount) {
            return Err(ApiError::invalid("reason", message));
        }
        sqlx::query("UPDATE transaction_lines SET reason = ? WHERE transaction_id = ?")
            .bind(reason)
            .bind(entry)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(payee) = payee {
        sqlx::query("UPDATE transactions SET payee = ? WHERE id = ?")
            .bind(payee)
            .bind(entry)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(note) = note {
        sqlx::query("UPDATE transactions SET note = ? WHERE id = ?")
            .bind(note)
            .bind(entry)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete_value_update(db: &Db, account: i64, entry: i64, version: i64) -> ApiResult<()> {
    let mut tx = db.write().await?;
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM transactions t
         JOIN transaction_lines l ON l.transaction_id = t.id
         WHERE t.id = ? AND t.account_id = ? AND l.kind = 'revaluation')",
    )
    .bind(entry)
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    if !found {
        return Err(ApiError::NotFound);
    }
    claim(&mut tx, Table::Transactions, entry, version).await?;
    delete_entry(&mut tx, entry).await?;
    tx.commit().await?;
    Ok(())
}

// --- Shared parts ---

struct Account {
    currency: Currency,
    r#type: AccountType,
    archived: bool,
}

impl Account {
    async fn find(conn: &mut SqliteConnection, id: i64) -> ApiResult<Option<Self>> {
        let row: Option<(Currency, AccountType, bool)> =
            sqlx::query_as("SELECT currency, type, archived FROM accounts WHERE id = ?")
                .bind(id)
                .fetch_optional(conn)
                .await?;
        Ok(row.map(|(currency, r#type, archived)| Self {
            currency,
            r#type,
            archived,
        }))
    }

    async fn load(conn: &mut SqliteConnection, field: &str, id: i64) -> ApiResult<Self> {
        Self::find(conn, id)
            .await?
            .ok_or_else(|| ApiError::invalid(field, "This account does not exist."))
    }
}

struct NewEntry<'a> {
    account: i64,
    date: &'a Day,
    amount: Amount,
    payee: Option<String>,
    note: Option<String>,
}

async fn insert_entry(
    conn: &mut SqliteConnection,
    user: i64,
    entry: NewEntry<'_>,
) -> ApiResult<i64> {
    Ok(sqlx::query_scalar(
        "INSERT INTO transactions (account_id, date, amount, payee, note, created_by)
         VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(entry.account)
    .bind(entry.date)
    .bind(entry.amount)
    .bind(entry.payee)
    .bind(entry.note)
    .bind(user)
    .fetch_one(conn)
    .await?)
}

/// The single line of an opening balance or value update.
async fn insert_plain_line(
    conn: &mut SqliteConnection,
    entry: i64,
    kind: &str,
    amount: Amount,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO transaction_lines (transaction_id, position, kind, amount)
         VALUES (?, 0, ?, ?)",
    )
    .bind(entry)
    .bind(kind)
    .bind(amount)
    .execute(conn)
    .await?;
    Ok(())
}

async fn delete_entry(conn: &mut SqliteConnection, id: i64) -> ApiResult<()> {
    sqlx::query("DELETE FROM transactions WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Checks the rules over the whole database and describes every violation.
pub async fn check(db: &Db) -> sqlx::Result<Vec<String>> {
    let mut conn = db.reader().acquire().await?;
    check_on(&mut conn).await
}

/// The same check within a transaction, such as before an import is committed.
pub async fn check_on(conn: &mut SqliteConnection) -> sqlx::Result<Vec<String>> {
    const RULES: [(&str, &str); 17] = [
        (
            "the lines of an entry add up to its amount",
            "SELECT id FROM transactions t WHERE amount IS NOT
                 (SELECT sum(amount) FROM transaction_lines WHERE transaction_id = t.id)",
        ),
        (
            "income uses income categories, expenses and refunds use expense categories",
            "SELECT l.transaction_id FROM transaction_lines l JOIN categories c
                 ON c.id = l.category_id
             WHERE c.type <> CASE l.kind WHEN 'income' THEN 'income' ELSE 'expense' END",
        ),
        (
            "only on-budget accounts have income, expenses and refunds",
            "SELECT t.id FROM transactions t JOIN accounts a ON a.id = t.account_id
                 JOIN transaction_lines l ON l.transaction_id = t.id
             WHERE (a.type = 'tracking' AND l.kind IN ('income', 'expense', 'refund'))
                OR (a.type = 'onBudget' AND l.kind = 'revaluation')",
        ),
        (
            "transfers, opening balances and value updates have a single line",
            "SELECT transaction_id FROM transaction_lines GROUP BY transaction_id
             HAVING count(*) > 1 AND sum(kind IN ('transfer', 'opening', 'revaluation')) > 0",
        ),
        (
            "value updates, and only they, have a reason",
            "SELECT transaction_id FROM transaction_lines
             WHERE (kind = 'revaluation') <> (reason IS NOT NULL)",
        ),
        (
            "a dividend is above zero",
            "SELECT transaction_id FROM transaction_lines WHERE reason = 'dividend' AND amount <= 0",
        ),
        (
            "a transfer takes money from one account and adds it to another",
            "SELECT f.id FROM transfers f
                 LEFT JOIN transaction_lines l ON l.transfer_id = f.id
                 LEFT JOIN transactions t ON t.id = l.transaction_id
             GROUP BY f.id
             HAVING count(l.id) <> 2 OR sum(l.amount < 0) <> 1
                 OR count(DISTINCT t.account_id) <> 2",
        ),
        (
            "both sides of a transfer come from the same import, or neither does",
            "SELECT l.transfer_id FROM transaction_lines l
                 JOIN transactions t ON t.id = l.transaction_id
             WHERE l.transfer_id IS NOT NULL
             GROUP BY l.transfer_id
             HAVING count(DISTINCT coalesce(t.import_id, 0)) > 1",
        ),
        (
            "both sides of a transfer in one currency are equal",
            "SELECT l.transfer_id FROM transaction_lines l
                 JOIN transactions t ON t.id = l.transaction_id
                 JOIN accounts a ON a.id = t.account_id
             WHERE l.kind = 'transfer'
             GROUP BY l.transfer_id
             HAVING count(DISTINCT a.currency) = 1 AND sum(l.amount) <> 0",
        ),
        (
            "only expenses and refunds have tags",
            "SELECT l.transaction_id FROM line_tags g JOIN transaction_lines l ON l.id = g.line_id
             WHERE l.kind NOT IN ('expense', 'refund')",
        ),
        (
            "every account has one opening balance",
            "SELECT id FROM accounts a WHERE 1 <>
                 (SELECT count(*) FROM transactions t JOIN transaction_lines l
                      ON l.transaction_id = t.id AND l.kind = 'opening'
                  WHERE t.account_id = a.id)",
        ),
        (
            "only tracking accounts have interest percentages",
            "SELECT r.account_id FROM repayment_interest r JOIN accounts a ON a.id = r.account_id
             WHERE a.type <> 'tracking'",
        ),
        (
            "money is assigned only to expense categories",
            "SELECT category_id FROM budget_assignments b JOIN categories c ON c.id = b.category_id
             WHERE c.type <> 'expense'",
        ),
        (
            "no money is assigned before the first budget month",
            "SELECT category_id FROM budget_assignments WHERE month <
                 coalesce((SELECT first_month FROM budget_settings), '9999-99')",
        ),
        (
            "income is planned only for income categories",
            "SELECT category_id FROM planned_income p JOIN categories c ON c.id = p.category_id
             WHERE c.type <> 'income'",
        ),
        (
            "savings are planned only for tracking accounts",
            "SELECT account_id FROM planned_savings p JOIN accounts a ON a.id = p.account_id
             WHERE a.type <> 'tracking'",
        ),
        (
            "nothing is planned before the first budget month",
            "SELECT id FROM (SELECT category_id AS id, month FROM planned_income
                 UNION ALL SELECT account_id, month FROM planned_savings)
             WHERE month < coalesce((SELECT first_month FROM budget_settings), '9999-99')",
        ),
    ];
    let mut violations = vec![];
    for (rule, query) in RULES {
        let ids: Vec<i64> = sqlx::query_scalar(query).fetch_all(&mut *conn).await?;
        violations.extend(ids.iter().map(|id| format!("{rule}: violated by {id}")));
    }
    Ok(violations)
}
