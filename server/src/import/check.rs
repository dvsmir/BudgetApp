//! The part of a check that needs the database: names, duplicates, value updates and the
//! summary per account.

use std::collections::{HashMap, HashSet};

use sqlx::SqliteConnection;

use super::ImportFormat;
use super::connect::{Closing, Statements, TRANSFER_DAYS};
use super::file::{Column, Kind, Row, Unit};
use crate::accounts::AccountType;
use crate::categories::CategoryType;
use crate::date::Day;
use crate::interest::{self, Percentages};
use crate::ledger::transfer_allows_category;
use crate::money::{Amount, Currency};
use crate::text::Name;

#[derive(Debug, Clone)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub currency: Currency,
    pub r#type: AccountType,
    pub balance: Amount,
    /// Whether it has regular repayments, and the part of them that is interest.
    pub repayments: bool,
    pub interest: Percentages,
}

/// What the names of accounts are looked up in.
#[derive(sqlx::FromRow)]
struct AccountRow {
    id: i64,
    name: String,
    name_key: String,
    currency: Currency,
    r#type: AccountType,
    archived: bool,
    balance: Amount,
    repayments: bool,
    #[sqlx(try_from = "String")]
    interest: Percentages,
}

/// A category or tag of a row: one that exists, or one that the import creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Existing(i64),
    New(usize),
}

/// What a row refers to, once the names are known.
#[derive(Debug, Clone, Default)]
pub struct Resolved {
    pub account: Option<usize>,
    pub category: Option<Named>,
    pub tags: Vec<Named>,
}

/// A unit of rows and what happens to it.
#[derive(Debug, Clone)]
pub struct Planned {
    pub unit: Unit,
    pub duplicate: bool,
    pub included: bool,
    /// For a value row: the difference that is recorded.
    pub difference: Option<Amount>,
}

impl Planned {
    /// Whether the unit is saved, as far as duplicates and value updates go.
    pub fn saved(&self) -> bool {
        (!self.duplicate || self.included) && self.difference != Some(Amount::ZERO)
    }
}

pub struct Checked {
    pub rows: Vec<Row>,
    pub resolved: Vec<Resolved>,
    pub accounts: Vec<Account>,
    pub units: Vec<Planned>,
    /// Categories the import creates, by the type they get.
    pub new_categories: Vec<(CategoryType, Name)>,
    pub new_tags: Vec<Name>,
    /// Accounts that rows name but that do not exist, in the order they first appear.
    pub missing_accounts: Vec<MissingAccount>,
    /// The bank's closing balances of accounts with a statement in the file.
    pub banks: Vec<Bank>,
    pub format: ImportFormat,
}

/// The bank's balance of an account at the end of its latest statement, and the app's.
pub struct Bank {
    /// The account, by its place in `Checked::accounts`.
    pub account: usize,
    pub date: Day,
    pub balance: Amount,
    /// At the end of the date, with the units of the file that are saved.
    pub app_balance: Amount,
}

/// An account that the file names and that the user can create before importing.
pub struct MissingAccount {
    /// As first written in the file.
    pub name: String,
    pub rows: u32,
    pub first_date: Option<Day>,
    /// For a statement: its bank account number, currency and opening balance.
    pub number: Option<String>,
    pub currency: Option<Currency>,
    pub opening_balance: Option<Amount>,
}

impl Checked {
    pub fn has_errors(&self) -> bool {
        self.rows.iter().any(|row| !row.errors.is_empty())
    }

    pub fn account_of(&self, row: usize) -> Option<&Account> {
        self.resolved[row].account.map(|a| &self.accounts[a])
    }
}

struct Names {
    accounts: Vec<(Account, String, bool)>,
    categories: HashMap<(CategoryType, String), (i64, bool)>,
    tags: HashMap<String, (i64, bool)>,
}

async fn names(conn: &mut SqliteConnection) -> sqlx::Result<Names> {
    let accounts: Vec<AccountRow> = sqlx::query_as(concat!(
        "SELECT a.id, a.name, a.name_key, a.currency, a.type, a.archived, a.repayments,
             coalesce((SELECT sum(amount) FROM ledger_lines WHERE account_id = a.id), 0)
                 AS balance, ",
        interest::of_account!(),
        " AS interest FROM accounts a",
    ))
    .fetch_all(&mut *conn)
    .await?;
    let categories: Vec<(CategoryType, String, i64, bool)> =
        sqlx::query_as("SELECT type, name_key, id, archived FROM categories")
            .fetch_all(&mut *conn)
            .await?;
    let tags: Vec<(String, i64, bool)> = sqlx::query_as("SELECT name_key, id, archived FROM tags")
        .fetch_all(&mut *conn)
        .await?;
    Ok(Names {
        accounts: accounts
            .into_iter()
            .map(|row| {
                let account = Account {
                    id: row.id,
                    name: row.name,
                    currency: row.currency,
                    r#type: row.r#type,
                    balance: row.balance,
                    repayments: row.repayments,
                    interest: row.interest,
                };
                (account, row.name_key, row.archived)
            })
            .collect(),
        categories: categories
            .into_iter()
            .map(|(t, key, id, archived)| ((t, key), (id, archived)))
            .collect(),
        tags: tags
            .into_iter()
            .map(|(key, id, archived)| (key, (id, archived)))
            .collect(),
    })
}

/// Checks rows that were read and grouped, against the data in the database.
/// `include` lists the lines of possible duplicates that the user wants anyway.
pub async fn check(
    conn: &mut SqliteConnection,
    mut rows: Vec<Row>,
    units: Vec<Unit>,
    include: &HashSet<u64>,
    statements: Statements,
) -> sqlx::Result<Checked> {
    let names = names(conn).await?;
    let mut accounts: Vec<Account> = Vec::new();
    let mut account_at: HashMap<i64, usize> = HashMap::new();
    let mut resolved = vec![Resolved::default(); rows.len()];
    // Names that do not exist yet, in the order they first appear.
    let mut missing_categories: Vec<(CategoryType, Name)> = Vec::new();
    let mut missing_tags: Vec<Name> = Vec::new();

    for (i, row) in rows.iter_mut().enumerate() {
        if let Some(number) = row.bank_number.clone() {
            row.error(
                Column::Account,
                format!("No account has the number {number}."),
            );
        }
        let Some(kind) = row.kind else { continue };
        if let Some(name) = row.account.as_ref().filter(|_| row.bank_number.is_none()) {
            match names.accounts.iter().find(|(_, key, _)| *key == name.key) {
                None => row.error(Column::Account, "There is no account with this name."),
                Some((_, _, true)) => row.error(Column::Account, "This account is archived."),
                Some((account, _, false)) => {
                    if kind.is_line() && account.r#type == AccountType::Tracking {
                        row.error(
                            Column::Account,
                            "This is a tracking account. It has no income, expenses or refunds.",
                        );
                    } else if account.r#type == AccountType::OnBudget {
                        let message = match kind {
                            Kind::Value => Some("Only a tracking account has value updates."),
                            Kind::Interest | Kind::Dividend => {
                                Some("Interest and dividends in an on-budget account are income.")
                            }
                            Kind::Costs => Some("Costs in an on-budget account are an expense."),
                            Kind::Change => Some("Only a tracking account has value changes."),
                            _ => None,
                        };
                        if let Some(message) = message {
                            row.error(Column::Account, message);
                        }
                    }
                    let at = *account_at.entry(account.id).or_insert_with(|| {
                        accounts.push(account.clone());
                        accounts.len() - 1
                    });
                    resolved[i].account = Some(at);
                }
            }
        }

        if let Some(name) = &row.category {
            let wanted = match kind {
                Kind::Income => CategoryType::Income,
                _ => CategoryType::Expense,
            };
            match names.categories.get(&(wanted, name.key.clone())) {
                Some((_, true)) => row.error(Column::Category, "This category is archived."),
                Some((id, false)) => resolved[i].category = Some(Named::Existing(*id)),
                None if kind == Kind::Value || kind.is_change() => {}
                None => {
                    let at = missing_categories
                        .iter()
                        .position(|(t, n)| *t == wanted && n.key == name.key)
                        .unwrap_or_else(|| {
                            missing_categories.push((wanted, name.clone()));
                            missing_categories.len() - 1
                        });
                    resolved[i].category = Some(Named::New(at));
                }
            }
        }

        for tag in row.tags.clone() {
            match names.tags.get(&tag.key) {
                Some((_, true)) => {
                    row.error(
                        Column::Tags,
                        format!("The tag \"{}\" is archived.", tag.shown),
                    );
                }
                Some((id, false)) => resolved[i].tags.push(Named::Existing(*id)),
                None => {
                    let at = missing_tags
                        .iter()
                        .position(|n| n.key == tag.key)
                        .unwrap_or_else(|| {
                            missing_tags.push(tag.clone());
                            missing_tags.len() - 1
                        });
                    resolved[i].tags.push(Named::New(at));
                }
            }
        }
    }

    for unit in &units {
        if let Unit::Transfer(pair) = unit {
            transfer_rules(&mut rows, &resolved, &accounts, *pair);
        }
    }

    // Also rows with other errors count, so that the number is that of the file.
    let mut missing_accounts: Vec<(String, MissingAccount)> = Vec::new();
    for row in rows.iter().filter(|r| r.bank_number.is_none()) {
        let Some(name) = &row.account else { continue };
        if names.accounts.iter().any(|(_, key, _)| *key == name.key) {
            continue;
        }
        let at = match missing_accounts
            .iter()
            .position(|(key, _)| *key == name.key)
        {
            Some(at) => at,
            None => {
                let missing = MissingAccount {
                    name: name.shown.clone(),
                    rows: 0,
                    first_date: None,
                    number: None,
                    currency: None,
                    opening_balance: None,
                };
                missing_accounts.push((name.key.clone(), missing));
                missing_accounts.len() - 1
            }
        };
        let missing = &mut missing_accounts[at].1;
        missing.rows += 1;
        if let Some(date) = &row.date
            && missing.first_date.as_ref().is_none_or(|first| date < first)
        {
            missing.first_date = Some(date.clone());
        }
    }

    let mut checked = Checked {
        rows,
        resolved,
        accounts,
        units: units
            .into_iter()
            .map(|unit| Planned {
                unit,
                duplicate: false,
                included: false,
                difference: None,
            })
            .collect(),
        new_categories: Vec::new(),
        new_tags: Vec::new(),
        missing_accounts: missing_accounts
            .into_iter()
            .map(|(_, m)| m)
            .chain(statements.missing)
            .collect(),
        banks: Vec::new(),
        format: ImportFormat::Csv,
    };
    duplicates(conn, &mut checked, include).await?;
    rows_to_sort(&mut checked);
    values(conn, &mut checked).await?;
    bank_balances(conn, &mut checked, &statements.closings).await?;
    keep_used_names(&mut checked, missing_categories, missing_tags);
    Ok(checked)
}

/// A row of a statement left to sort needs a category once it is known to be saved: a skipped
/// possible duplicate needs none.
fn rows_to_sort(checked: &mut Checked) {
    let saved: Vec<usize> = checked
        .units
        .iter()
        .filter(|u| u.saved())
        .flat_map(|u| match &u.unit {
            Unit::Transaction(rows) => rows.clone(),
            Unit::Transfer(pair) => pair.to_vec(),
            Unit::Value(row) | Unit::Change(row) => vec![*row],
        })
        .collect();
    for row in saved {
        let row = &mut checked.rows[row];
        if row.to_sort && row.category.is_none() {
            row.error(Column::Category, "Choose a category.");
        }
    }
}

/// What the two rows of a transfer must agree on, once their accounts are known.
fn transfer_rules(rows: &mut [Row], resolved: &[Resolved], accounts: &[Account], pair: [usize; 2]) {
    let [a, b] = pair;
    let both = |rows: &mut [Row], column: Column, message: &str| {
        rows[a].error(column, message);
        rows[b].error(column, message);
    };
    let (Some(from), Some(to)) = (resolved[a].account, resolved[b].account) else {
        return;
    };
    let (from, to) = (&accounts[from], &accounts[to]);
    if from.id == to.id {
        both(
            rows,
            Column::Account,
            "The two rows of a transfer are in different accounts.",
        );
    }
    if let (Some(x), Some(y)) = (rows[a].amount, rows[b].amount) {
        if x.is_negative() == y.is_negative() {
            both(
                rows,
                Column::Amount,
                "One row of a transfer is below zero and the other above zero.",
            );
        } else if from.currency == to.currency && x.abs() != y.abs() {
            both(
                rows,
                Column::Amount,
                "In one currency, both rows of a transfer have the same amount. Add a fee as a separate expense.",
            );
        }
    }
    let differ =
        |x: &Option<String>, y: &Option<String>| matches!((x, y), (Some(x), Some(y)) if x != y);
    let categories = (
        rows[a].category.as_ref().map(|c| c.key.clone()),
        rows[b].category.as_ref().map(|c| c.key.clone()),
    );
    if differ(&categories.0, &categories.1) {
        both(
            rows,
            Column::Category,
            "Both rows of a transfer have the same category, or only one of them has one.",
        );
    } else if (categories.0.is_some() || categories.1.is_some())
        && !transfer_allows_category((from.r#type, from.currency), (to.r#type, to.currency))
    {
        for i in [a, b] {
            if rows[i].category.is_some() {
                rows[i].error(
                    Column::Category,
                    "This transfer does not change what the money is for, so it has no category.",
                );
            }
        }
    }
    if differ(&rows[a].note, &rows[b].note) {
        both(
            rows,
            Column::Note,
            "Both rows of a transfer have the same note, or only one of them has one.",
        );
    }
}

/// The account, date and amount of each row of a transaction or transfer, when all are known.
fn side(checked: &Checked, row: usize) -> Option<(i64, Day, Amount)> {
    let row_data = &checked.rows[row];
    Some((
        checked.account_of(row)?.id,
        row_data.date.clone()?,
        row_data.amount?,
    ))
}

/// The calculated interest of a transfer that is a repayment: the row that arrives, and the
/// change of its balance on its date, below zero. The view `repayments` does the same for saved
/// transfers.
pub fn repayment_interest(checked: &Checked, unit: &Unit) -> Option<(usize, Day, Amount)> {
    let Unit::Transfer([a, b]) = unit else {
        return None;
    };
    let arrives = |row: &usize| checked.rows[*row].amount.is_some_and(Amount::is_positive);
    let (to, from) = if arrives(a) { (*a, *b) } else { (*b, *a) };
    let (loan, payer) = (checked.account_of(to)?, checked.account_of(from)?);
    if !loan.repayments || payer.r#type != AccountType::OnBudget || !arrives(&to) {
        return None;
    }
    let (_, date, paid) = side(checked, to)?;
    let interest = loan.interest.of(paid, &date);
    (interest != Amount::ZERO).then(|| (to, date, interest.negated()))
}

/// The same, with the id of the account.
fn interest_side(checked: &Checked, unit: &Unit) -> Option<(i64, Day, Amount)> {
    let (row, date, amount) = repayment_interest(checked, unit)?;
    Some((checked.account_of(row)?.id, date, amount))
}

fn total(checked: &Checked, rows: &[usize]) -> Option<(i64, Day, Amount, String)> {
    let (account, date, _) = side(checked, rows[0])?;
    let mut sum = Amount::ZERO;
    for row in rows {
        sum = sum.plus(checked.rows[*row].amount?);
    }
    let payee = rows
        .iter()
        .find_map(|r| checked.rows[*r].payee.as_ref())
        .map(|p| p.to_lowercase())
        .unwrap_or_default();
    Some((account, date, sum, payee))
}

/// Orders the sides of a transfer from the account that money leaves.
fn transfer_key(checked: &Checked, pair: [usize; 2]) -> Option<TransferKey> {
    let (a, b) = (side(checked, pair[0])?, side(checked, pair[1])?);
    let (from, to) = if a.2.is_negative() { (a, b) } else { (b, a) };
    Some((from.0, from.1, from.2.abs(), to.0, to.1, to.2.abs()))
}

type TransferKey = (i64, Day, Amount, i64, Day, Amount);

async fn duplicates(
    conn: &mut SqliteConnection,
    checked: &mut Checked,
    include: &HashSet<u64>,
) -> sqlx::Result<()> {
    let dates: Vec<&Day> = checked
        .rows
        .iter()
        .filter_map(|r| r.date.as_ref())
        .collect();
    let (Some(first), Some(last)) = (dates.iter().min(), dates.iter().max()) else {
        return Ok(());
    };
    let ids: Vec<String> = checked.accounts.iter().map(|a| a.id.to_string()).collect();
    let ids = format!("[{}]", ids.join(","));

    let existing: Vec<(i64, Day, Amount, Option<String>)> = sqlx::query_as(
        "SELECT t.account_id, t.date, t.amount, t.payee FROM transactions t
         WHERE t.account_id IN (SELECT value FROM json_each(?1)) AND t.date BETWEEN ?2 AND ?3
           AND EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id
                       AND l.kind IN ('income', 'expense', 'refund'))",
    )
    .bind(&ids)
    .bind(*first)
    .bind(*last)
    .fetch_all(&mut *conn)
    .await?;
    let mut transactions: HashMap<(i64, Day, Amount, String), usize> = HashMap::new();
    for (account, date, amount, payee) in existing {
        let payee = payee.map(|p| p.to_lowercase()).unwrap_or_default();
        *transactions
            .entry((account, date, amount, payee))
            .or_default() += 1;
    }

    // Value updates, whatever their reason: a reason corrected since still matches.
    let existing: Vec<(i64, Day, Amount, Option<String>)> = sqlx::query_as(
        "SELECT t.account_id, t.date, t.amount, t.payee FROM transactions t
         WHERE t.account_id IN (SELECT value FROM json_each(?1)) AND t.date BETWEEN ?2 AND ?3
           AND EXISTS (SELECT 1 FROM transaction_lines l WHERE l.transaction_id = t.id
                       AND l.kind = 'revaluation')",
    )
    .bind(&ids)
    .bind(*first)
    .bind(*last)
    .fetch_all(&mut *conn)
    .await?;
    let mut changes: HashMap<(i64, Day, Amount, String), usize> = HashMap::new();
    for (account, date, amount, payee) in existing {
        let payee = payee.map(|p| p.trim().to_lowercase()).unwrap_or_default();
        *changes.entry((account, date, amount, payee)).or_default() += 1;
    }

    let existing: Vec<(i64, Day, Amount, i64, Day, Amount)> = sqlx::query_as(
        "SELECT f.account_id, f.date, -f.amount, t.account_id, t.date, t.amount
         FROM transaction_lines lf JOIN transactions f ON f.id = lf.transaction_id
         JOIN transaction_lines lt ON lt.transfer_id = lf.transfer_id AND lt.id <> lf.id
         JOIN transactions t ON t.id = lt.transaction_id
         WHERE lf.kind = 'transfer' AND lf.amount < 0
           AND (f.account_id IN (SELECT value FROM json_each(?1))
                OR t.account_id IN (SELECT value FROM json_each(?1)))
           AND (f.date BETWEEN date(?2, '-5 days') AND date(?3, '+5 days')
                OR t.date BETWEEN date(?2, '-5 days') AND date(?3, '+5 days'))
         ORDER BY f.date, f.id",
    )
    .bind(&ids)
    .bind(*first)
    .bind(*last)
    .fetch_all(&mut *conn)
    .await?;
    // Each existing transfer is used once: by its exact key for a transfer with both sides in
    // the file, or by its accounts and amount for one with an added side.
    let mut used = vec![false; existing.len()];
    let mut exact: HashMap<&TransferKey, Vec<usize>> = HashMap::new();
    let mut loose: HashMap<(i64, i64, Amount), Vec<usize>> = HashMap::new();
    for (at, key) in existing.iter().enumerate() {
        exact.entry(key).or_default().push(at);
        loose.entry((key.0, key.3, key.2)).or_default().push(at);
    }

    for at in 0..checked.units.len() {
        let (found, lines) = match &checked.units[at].unit {
            Unit::Transaction(rows) => {
                let found = total(checked, rows).and_then(|key| take(&mut transactions, key));
                (found, rows.clone())
            }
            Unit::Transfer(pair) => {
                let entry = pair.iter().copied().find(|r| !checked.rows[*r].added);
                let added = pair.iter().any(|r| checked.rows[*r].added);
                let found = transfer_key(checked, *pair).and_then(|key| {
                    let at = if added {
                        // The date of the entry's side, which the bank gave.
                        let own = checked.account_of(entry?)?.id;
                        let from_side = key.0 == own;
                        let date = if from_side { &key.1 } else { &key.4 };
                        loose
                            .get(&(key.0, key.3, key.2))?
                            .iter()
                            .copied()
                            .filter(|at| !used[*at])
                            .filter_map(|at| {
                                let theirs = &existing[at];
                                let theirs = if from_side { &theirs.1 } else { &theirs.4 };
                                let apart = date.days_until(theirs).abs();
                                (apart <= TRANSFER_DAYS).then_some((apart, at))
                            })
                            .min()?
                            .1
                    } else {
                        exact.get(&key)?.iter().copied().find(|at| !used[*at])?
                    };
                    used[at] = true;
                    Some(())
                });
                (found, pair.to_vec())
            }
            Unit::Value(_) => (None, Vec::new()),
            Unit::Change(row) => {
                let found = total(checked, &[*row]).and_then(|key| take(&mut changes, key));
                (found, vec![*row])
            }
        };
        if found.is_some() {
            let included = lines
                .iter()
                .any(|r| include.contains(&checked.rows[*r].line));
            checked.units[at].duplicate = true;
            checked.units[at].included = included;
        }
    }
    Ok(())
}

/// Uses one of the existing records with this key, if there is one left.
fn take<K: std::hash::Hash + Eq>(found: &mut HashMap<K, usize>, key: K) -> Option<()> {
    let count = found.get_mut(&key)?;
    if *count == 0 {
        return None;
    }
    *count -= 1;
    Some(())
}

/// The app's balance at the end of the date of each account's latest statement, as it would be
/// after the import.
async fn bank_balances(
    conn: &mut SqliteConnection,
    checked: &mut Checked,
    closings: &[Closing],
) -> sqlx::Result<()> {
    for closing in closings {
        let Some(at) = checked
            .accounts
            .iter()
            .position(|a| a.id == closing.account)
        else {
            continue;
        };
        let mut balance: Amount = sqlx::query_scalar(
            "SELECT coalesce(sum(amount), 0) FROM ledger_lines WHERE account_id = ? AND date <= ?",
        )
        .bind(closing.account)
        .bind(&closing.date)
        .fetch_one(&mut *conn)
        .await?;
        for unit in checked.units.iter().filter(|u| u.saved()) {
            let sides: Vec<(i64, Day, Amount)> = match &unit.unit {
                Unit::Transaction(rows) => rows.iter().filter_map(|r| side(checked, *r)).collect(),
                Unit::Transfer(pair) => {
                    let sides = pair.iter().filter_map(|r| side(checked, *r));
                    sides.chain(interest_side(checked, &unit.unit)).collect()
                }
                Unit::Change(row) => side(checked, *row).into_iter().collect(),
                Unit::Value(row) => side(checked, *row)
                    .zip(unit.difference)
                    .map(|((account, date, _), difference)| (account, date, difference))
                    .into_iter()
                    .collect(),
            };
            for (account, date, amount) in sides {
                if account == closing.account && date <= closing.date {
                    balance = balance.plus(amount);
                }
            }
        }
        checked.banks.push(Bank {
            account: at,
            date: closing.date.clone(),
            balance: closing.balance,
            app_balance: balance,
        });
    }
    Ok(())
}

/// Turns value rows into the difference from the balance at the end of their date, counting
/// what the file adds before.
async fn values(conn: &mut SqliteConnection, checked: &mut Checked) -> sqlx::Result<()> {
    let mut order: Vec<usize> = (0..checked.units.len())
        .filter(|u| matches!(checked.units[*u].unit, Unit::Value(_)))
        .collect();
    if order.is_empty() {
        return Ok(());
    }
    let row_of = |unit: &Planned| match unit.unit {
        Unit::Value(row) => row,
        _ => unreachable!("only value rows are in the order"),
    };
    order.sort_by_key(|u| {
        let row = &checked.rows[row_of(&checked.units[*u])];
        (row.date.clone(), row.line)
    });

    // What the file adds, per account and date.
    let mut added: Vec<(i64, Day, Amount)> = Vec::new();
    for unit in checked.units.iter().filter(|u| u.saved()) {
        let rows: Vec<usize> = match &unit.unit {
            Unit::Transaction(rows) => rows.clone(),
            Unit::Transfer(pair) => pair.to_vec(),
            Unit::Change(row) => vec![*row],
            Unit::Value(_) => continue,
        };
        added.extend(rows.iter().filter_map(|r| side(checked, *r)));
        added.extend(interest_side(checked, &unit.unit));
    }

    for at in order {
        let row = row_of(&checked.units[at]);
        let Some((account, date, value)) = side(checked, row) else {
            continue;
        };
        if !checked.rows[row].errors.is_empty() {
            continue;
        }
        let stored: Amount = sqlx::query_scalar(
            "SELECT coalesce(sum(amount), 0) FROM ledger_lines WHERE account_id = ? AND date <= ?",
        )
        .bind(account)
        .bind(&date)
        .fetch_one(&mut *conn)
        .await?;
        let balance = added
            .iter()
            .filter(|(a, d, _)| *a == account && *d <= date)
            .fold(stored, |sum, (_, _, amount)| sum.plus(*amount));
        match value.minus(balance).filter(|d| d.within_limit()) {
            Some(difference) => {
                checked.units[at].difference = Some(difference);
                added.push((account, date, difference));
            }
            None => checked.rows[row].error(Column::Amount, "The value is too large."),
        }
    }
    Ok(())
}

/// Keeps only the new categories and tags of rows that are saved.
fn keep_used_names(checked: &mut Checked, categories: Vec<(CategoryType, Name)>, tags: Vec<Name>) {
    let mut used_categories = vec![false; categories.len()];
    let mut used_tags = vec![false; tags.len()];
    for unit in checked.units.iter().filter(|u| u.saved()) {
        let rows: Vec<usize> = match &unit.unit {
            Unit::Transaction(rows) => rows.clone(),
            Unit::Transfer(pair) => pair.to_vec(),
            Unit::Value(row) | Unit::Change(row) => vec![*row],
        };
        for row in rows {
            if let Some(Named::New(at)) = checked.resolved[row].category {
                used_categories[at] = true;
            }
            for tag in &checked.resolved[row].tags {
                if let Named::New(at) = tag {
                    used_tags[*at] = true;
                }
            }
        }
    }
    let renumber = |used: &[bool]| -> Vec<Option<usize>> {
        let mut next = 0;
        used.iter()
            .map(|u| {
                u.then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect()
    };
    let (category_at, tag_at) = (renumber(&used_categories), renumber(&used_tags));
    for resolved in &mut checked.resolved {
        if let Some(Named::New(at)) = resolved.category {
            // A skipped row keeps no reference to a category that is not created.
            resolved.category = category_at[at].map(Named::New);
        }
        resolved.tags = resolved
            .tags
            .iter()
            .filter_map(|tag| match tag {
                Named::New(at) => tag_at[*at].map(Named::New),
                existing => Some(*existing),
            })
            .collect();
    }
    checked.new_categories = categories
        .into_iter()
        .zip(used_categories)
        .filter_map(|(c, used)| used.then_some(c))
        .collect();
    checked.new_tags = tags
        .into_iter()
        .zip(used_tags)
        .filter_map(|(t, used)| used.then_some(t))
        .collect();
}
