//! Turns the statements of an MT940 file into rows of the app's CSV format, so that the CSV
//! check runs on them unchanged. This needs the database: accounts by their bank account
//! number, past transactions to learn categories from, and past transfers.

use std::collections::{HashMap, HashSet};

use sqlx::SqliteConnection;

use super::check::MissingAccount;
use super::file::{self, Column, Kind, Row};
use super::mt940::{Entry, Statement};
use crate::accounts::AccountType;
use crate::bank_number;
use crate::categories::CategoryType;
use crate::date::Day;
use crate::keywords::{Gives, Matchers};
use crate::ledger::{Reason, transfer_allows_category};
use crate::money::{Amount, Currency};

/// The category into which earlier versions put rows that history did not explain. Learning
/// skips it, so that those rows do not teach the next import.
pub const TO_SORT: &str = "To sort";
/// The two sides of a transfer are at most this many days apart.
pub const TRANSFER_DAYS: i64 = 5;

/// The bank's balance at the end of an account's latest statement in the file.
#[derive(Debug, Clone)]
pub struct Closing {
    pub account: i64,
    pub date: Day,
    pub balance: Amount,
}

/// What the check needs to know about the statements besides their rows.
#[derive(Default)]
pub struct Statements {
    /// Numbers that no account has, in the order they first appear.
    pub missing: Vec<MissingAccount>,
    pub closings: Vec<Closing>,
}

struct Account {
    id: i64,
    name: String,
    currency: Currency,
    r#type: AccountType,
}

/// An entry on its way to a row.
struct Draft {
    line: u64,
    date: String,
    day: Option<Day>,
    amount: String,
    parsed: Option<Amount>,
    payee: Option<String>,
    note: Option<String>,
    /// The account of the statement, by its place in the list of accounts.
    account: Option<usize>,
    /// The account of the other party's IBAN, when it is another account of the app.
    other: Option<usize>,
    /// The number written in the Account column when no account has it.
    number: Option<String>,
    errors: Vec<String>,
    /// Set for both sides of a transfer.
    group: Option<String>,
    /// The other side was not in the file and is added after this row.
    add_side: bool,
    /// The keyword that decided the row, and the category it gives, if not a transfer.
    keyword: Option<(String, Option<(&'static str, String)>)>,
}

/// The shown form of a statement's number and the key it is compared by. Some banks write the
/// currency after the IBAN.
fn number(written: &str, currency: &str) -> (String, String) {
    let shown = match bank_number::normalise(written) {
        Ok(Some(shown)) => shown,
        _ => written.trim().to_uppercase(),
    };
    let shown = match shown.strip_suffix(currency) {
        Some(rest) if !rest.is_empty() => rest.to_owned(),
        _ => shown,
    };
    let key = bank_number::key(&shown);
    (shown, key)
}

/// Turns the statements into rows, in the order of the file. An added side of a transfer
/// follows its entry and has the same line.
pub async fn connect(
    conn: &mut SqliteConnection,
    statements: &[Statement],
) -> sqlx::Result<(Vec<Row>, Statements)> {
    let found: Vec<(i64, String, Currency, AccountType, Option<String>)> = sqlx::query_as(
        "SELECT id, name, currency, type, bank_number_key FROM accounts ORDER BY id",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut accounts = Vec::new();
    for (at, (id, name, currency, r#type, key)) in found.into_iter().enumerate() {
        if let Some(key) = key {
            by_key.insert(key, at);
        }
        accounts.push(Account {
            id,
            name,
            currency,
            r#type,
        });
    }

    let mut drafts: Vec<Draft> = Vec::new();
    let mut info = Statements::default();
    // Missing numbers by key, with the opening date of the statement that gave the balance.
    let mut missing: Vec<(String, Day)> = Vec::new();
    let mut closings: HashMap<i64, (Day, usize, Amount)> = HashMap::new();
    for (position, statement) in statements.iter().enumerate() {
        let code = statement.currency();
        let currency = Currency::from_code(code);
        let (shown, key) = number(&statement.number, code);
        let account = by_key.get(&key).copied();
        let mut errors = Vec::new();
        match (account, currency) {
            (Some(at), _) if Some(accounts[at].currency) != currency => errors.push(format!(
                "The statement is in {code}, but \"{}\" is in {}.",
                accounts[at].name,
                accounts[at].currency.code()
            )),
            (None, None) => errors.push(format!(
                "The statement is in {code}. Accounts are in EUR, USD or RUB."
            )),
            _ => {}
        }
        if let Some(at) = account {
            let closing = &statement.closing;
            let later = closings
                .get(&accounts[at].id)
                .is_none_or(|(date, _, _)| closing.date >= *date);
            if later {
                closings.insert(
                    accounts[at].id,
                    (closing.date.clone(), position, closing.amount),
                );
            }
        } else if let Some(currency) = currency {
            let opening = &statement.opening;
            match missing.iter().position(|(k, _)| *k == key) {
                Some(at) => {
                    if opening.date < missing[at].1 {
                        missing[at].1 = opening.date.clone();
                        info.missing[at].opening_balance = Some(opening.amount);
                    }
                }
                None => {
                    missing.push((key.clone(), opening.date.clone()));
                    info.missing.push(MissingAccount {
                        name: shown.clone(),
                        rows: 0,
                        first_date: None,
                        number: Some(shown.clone()),
                        currency: Some(currency),
                        opening_balance: Some(opening.amount),
                    });
                }
            }
            let at = missing
                .iter()
                .position(|(k, _)| *k == key)
                .expect("added above");
            let listed = &mut info.missing[at];
            for entry in &statement.entries {
                listed.rows += 1;
                if let Some(day) = Day::parse(&entry.date)
                    && listed.first_date.as_ref().is_none_or(|first| day < *first)
                {
                    listed.first_date = Some(day);
                }
            }
        }
        for entry in &statement.entries {
            drafts.push(draft(entry, account, &shown, &errors, &by_key));
        }
    }
    info.missing.retain(|m| m.rows > 0);
    let matchers = Matchers::load(conn).await?;
    for draft in &mut drafts {
        sort_by_keyword(draft, &accounts, &matchers);
    }
    let mut closings: Vec<(i64, (Day, usize, Amount))> = closings.into_iter().collect();
    closings.sort_by_key(|(_, (_, position, _))| *position);
    info.closings = closings
        .into_iter()
        .map(|(account, (date, _, balance))| Closing {
            account,
            date,
            balance,
        })
        .collect();

    pair_transfers(&mut drafts, &accounts);
    let learned = learn(conn, &drafts).await?;
    let reasons = learn_reasons(conn).await?;
    let transfer_categories = transfer_categories(conn).await?;

    let mut rows = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let account = draft.account.map(|at| &accounts[at]);
        let account_text = match (account, &draft.number) {
            (Some(account), _) => account.name.clone(),
            (None, Some(number)) => number.clone(),
            (None, None) => String::new(),
        };
        let money_in = draft.parsed.is_some_and(Amount::is_positive);
        let mut sort_later = false;
        let (kind, category) = if draft.group.is_some() {
            let (own, other) = (
                draft.account.expect("a transfer side has an account"),
                draft.other.expect("a transfer side has another account"),
            );
            let category =
                transfer_category(&transfer_categories, &accounts[own], &accounts[other]);
            ("transfer", category.unwrap_or_default())
        } else if let Some(account) = account.filter(|a| a.r#type == AccountType::Tracking) {
            // A value change: interest for money in and costs for money out, unless the same
            // account had a value update with this payee whose reason fits.
            let stem = draft.payee.as_deref().map(stem).unwrap_or_default();
            let fits = |reason: &&Reason| **reason != Reason::Dividend || money_in;
            let learned = reasons
                .get(&(account.id, stem))
                .and_then(|found| found.iter().find(fits));
            let reason = match learned {
                Some(reason) => *reason,
                None if money_in => Reason::Interest,
                None => Reason::Costs,
            };
            (Kind::of_reason(reason).name(), String::new())
        } else {
            let stem = draft.payee.as_deref().map(stem).unwrap_or_default();
            let by_keyword = draft.keyword.as_ref().and_then(|(_, gives)| gives.as_ref());
            match by_keyword.or_else(|| learned.get(&(stem, money_in))) {
                Some((kind, category)) => (*kind, category.clone()),
                None => {
                    sort_later = true;
                    (if money_in { "income" } else { "expense" }, String::new())
                }
            }
        };
        let group = draft.group.clone().unwrap_or_default();
        // A transfer has no payee.
        let payee = match &draft.group {
            Some(_) => String::new(),
            None => draft.payee.clone().unwrap_or_default(),
        };
        let values = [
            draft.date.clone(),
            account_text,
            draft.amount.clone(),
            kind.to_owned(),
            category,
            payee,
            draft.note.clone().unwrap_or_default(),
            String::new(),
            group.clone(),
        ];
        let mut row = file::parse(draft.line, values);
        if sort_later {
            row.sort_later();
        }
        row.keyword = draft.keyword.as_ref().map(|(keyword, _)| keyword.clone());
        row.bank_number = draft.number.clone();
        for error in &draft.errors {
            row.error(Column::Account, error.clone());
        }
        rows.push(row);

        if draft.add_side {
            let other = &accounts[draft.other.expect("an added side has an account")];
            let amount = draft.parsed.expect("an added side has an amount").negated();
            let values = [
                draft.date.clone(),
                other.name.clone(),
                amount.to_string(),
                "transfer".to_owned(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                group,
            ];
            let mut row = file::parse(draft.line, values);
            row.added = true;
            rows.push(row);
        }
    }
    Ok((rows, info))
}

fn draft(
    entry: &Entry,
    account: Option<usize>,
    shown: &str,
    errors: &[String],
    by_key: &HashMap<String, usize>,
) -> Draft {
    let description = &entry.description;
    let other = description
        .iban
        .as_deref()
        .and_then(|iban| bank_number::normalise(iban).ok().flatten())
        .and_then(|iban| by_key.get(&bank_number::key(&iban)).copied())
        .filter(|other| Some(*other) != account);
    let parsed = Amount::parse(&entry.amount).ok();
    Draft {
        line: entry.line,
        date: entry.date.clone(),
        day: Day::parse(&entry.date),
        // As the app writes amounts, unless the check has to say what is wrong with it.
        amount: parsed.map_or_else(|| entry.amount.clone(), |a| a.to_string()),
        parsed,
        payee: description.payee.clone(),
        note: description.note.clone(),
        account,
        other,
        number: account.is_none().then(|| shown.to_owned()),
        errors: errors.to_vec(),
        group: None,
        add_side: false,
        keyword: None,
    }
}

/// Lets the keywords decide a row of an on-budget account that no IBAN made a transfer: the
/// longest keyword gives a category, or makes it a transfer with another account.
fn sort_by_keyword(draft: &mut Draft, accounts: &[Account], matchers: &Matchers) {
    let Some(own) = draft.account.map(|at| &accounts[at]) else {
        return;
    };
    if draft.other.is_some() || own.r#type != AccountType::OnBudget {
        return;
    }
    let money_in = draft.parsed.is_some_and(Amount::is_positive);
    let Some(found) = matchers.find(
        money_in,
        own.id,
        draft.payee.as_deref(),
        draft.note.as_deref(),
    ) else {
        return;
    };
    let gives = match &found.gives {
        Gives::Category { r#type, name } => {
            let kind = match r#type {
                CategoryType::Income => "income",
                CategoryType::Expense => "expense",
            };
            Some((kind, name.clone()))
        }
        Gives::Account(id) => {
            let Some(other) = accounts.iter().position(|a| a.id == *id) else {
                return;
            };
            draft.other = Some(other);
            None
        }
    };
    draft.keyword = Some((found.keyword.clone(), gives));
}

/// Pairs the sides of transfers between own accounts, in line order: each side takes the
/// unpaired side in the other account with the opposite amount and the nearest date, at most
/// five days apart. A side without a partner gets an added side, when both accounts have the
/// same currency.
fn pair_transfers(drafts: &mut [Draft], accounts: &[Account]) {
    let side = |d: &Draft| match (d.account, d.other, d.parsed, &d.day, d.errors.is_empty()) {
        (Some(own), Some(other), Some(amount), Some(_), true) if amount != Amount::ZERO => {
            Some((own, other, amount))
        }
        _ => None,
    };
    let mut waiting: HashMap<(usize, usize, Amount), Vec<usize>> = HashMap::new();
    for (at, draft) in drafts.iter().enumerate() {
        if let Some(key) = side(draft) {
            waiting.entry(key).or_default().push(at);
        }
    }
    let mut paired: HashSet<usize> = HashSet::new();
    for at in 0..drafts.len() {
        let Some((own, other, amount)) = side(&drafts[at]) else {
            continue;
        };
        if paired.contains(&at) {
            continue;
        }
        let day = drafts[at].day.clone().expect("a side has a date");
        let partner = waiting
            .get(&(other, own, amount.negated()))
            .into_iter()
            .flatten()
            .copied()
            .filter(|j| !paired.contains(j))
            .filter_map(|j| {
                let apart = day.days_until(drafts[j].day.as_ref()?).abs();
                (apart <= TRANSFER_DAYS).then_some((apart, drafts[j].line, j))
            })
            .min();
        let group = Some(format!("T{}", drafts[at].line));
        paired.insert(at);
        if let Some((_, _, j)) = partner {
            paired.insert(j);
            drafts[j].group = group.clone();
            drafts[at].group = group;
        } else if accounts[own].currency == accounts[other].currency {
            drafts[at].group = group;
            drafts[at].add_side = true;
        } else {
            drafts[at].errors.push(format!(
                "This is a transfer with \"{}\", which is in {}. Add it by hand.",
                accounts[other].name,
                accounts[other].currency.code()
            ));
        }
    }
}

/// The part of a payee that learning compares: letters only, in lower case.
pub fn stem(payee: &str) -> String {
    let letters: String = payee
        .chars()
        .map(|c| if c.is_alphabetic() { c } else { ' ' })
        .collect::<String>()
        .to_lowercase();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line of a past transaction, as the query gives it.
#[derive(sqlx::FromRow)]
struct PastLine {
    id: i64,
    payee: String,
    kind: String,
    amount: Amount,
    category: String,
    key: String,
    archived: bool,
}

/// One line of a past transaction.
struct Line {
    kind: String,
    amount: Amount,
    category: String,
    usable: bool,
}

/// Type and category of rows by the stem of their payee and whether money comes in.
async fn learn(
    conn: &mut SqliteConnection,
    drafts: &[Draft],
) -> sqlx::Result<HashMap<(String, bool), (&'static str, String)>> {
    let wanted: HashSet<String> = drafts
        .iter()
        .filter(|d| d.group.is_none())
        .filter_map(|d| d.payee.as_deref().map(stem))
        .filter(|s| !s.is_empty())
        .collect();
    if wanted.is_empty() {
        return Ok(HashMap::new());
    }
    let found: Vec<PastLine> = sqlx::query_as(
        "SELECT t.id, t.payee, l.kind, l.amount, c.name AS category, c.name_key AS key, c.archived
         FROM transactions t
         JOIN transaction_lines l ON l.transaction_id = t.id
         JOIN categories c ON c.id = l.category_id
         WHERE t.payee IS NOT NULL AND l.kind IN ('income', 'expense', 'refund')
         ORDER BY t.date DESC, t.id DESC, l.position",
    )
    .fetch_all(&mut *conn)
    .await?;
    // Transactions by stem, newest first, each with its lines.
    let mut history: HashMap<String, Vec<(i64, Vec<Line>)>> = HashMap::new();
    let to_sort = TO_SORT.to_lowercase();
    for PastLine {
        id,
        payee,
        kind,
        amount,
        category,
        key,
        archived,
    } in found
    {
        let stem = stem(&payee);
        if !wanted.contains(&stem) {
            continue;
        }
        let transactions = history.entry(stem).or_default();
        if transactions.last().is_none_or(|(last, _)| *last != id) {
            transactions.push((id, Vec::new()));
        }
        let usable = !archived && key != to_sort;
        let line = Line {
            kind,
            amount,
            category,
            usable,
        };
        transactions.last_mut().expect("pushed above").1.push(line);
    }

    // The largest line of these kinds, the first one of equal ones.
    fn largest<'a>(lines: &'a [Line], kinds: &[&str]) -> Option<&'a Line> {
        lines
            .iter()
            .filter(|l| kinds.contains(&l.kind.as_str()))
            .rev()
            .max_by_key(|l| l.amount.abs())
    }
    let mut learned = HashMap::new();
    for (stem, transactions) in history {
        let out = transactions.iter().find_map(|(_, lines)| {
            largest(lines, &["expense"])
                .filter(|l| l.usable)
                .map(|l| ("expense", l.category.clone()))
        });
        let back = transactions
            .iter()
            .find_map(|(_, lines)| match largest(lines, &["income"]) {
                Some(line) if line.usable => Some(("income", line.category.clone())),
                _ => largest(lines, &["expense", "refund"])
                    .filter(|l| l.usable)
                    .map(|l| ("refund", l.category.clone())),
            });
        if let Some(out) = out {
            learned.insert((stem.clone(), false), out);
        }
        if let Some(back) = back {
            learned.insert((stem, true), back);
        }
    }
    Ok(learned)
}

/// The reasons of value updates by account and the stem of their payee, newest first. Market
/// changes are left out: a bank does not write them.
async fn learn_reasons(
    conn: &mut SqliteConnection,
) -> sqlx::Result<HashMap<(i64, String), Vec<Reason>>> {
    let found: Vec<(i64, String, Reason)> = sqlx::query_as(
        "SELECT t.account_id, t.payee, l.reason FROM transactions t
         JOIN transaction_lines l ON l.transaction_id = t.id
         WHERE l.kind = 'revaluation' AND l.reason <> 'market' AND t.payee IS NOT NULL
         ORDER BY t.date DESC, t.id DESC",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut reasons: HashMap<(i64, String), Vec<Reason>> = HashMap::new();
    for (account, payee, reason) in found {
        let stem = stem(&payee);
        if !stem.is_empty() {
            reasons.entry((account, stem)).or_default().push(reason);
        }
    }
    Ok(reasons)
}

/// The category of the latest transfer between each two accounts, keyed by their ids in order,
/// or none when that transfer has none or its category is archived.
async fn transfer_categories(
    conn: &mut SqliteConnection,
) -> sqlx::Result<HashMap<(i64, i64), Option<String>>> {
    let found: Vec<(i64, i64, Option<String>, Option<bool>)> = sqlx::query_as(
        "SELECT a.account_id, b.account_id, c.name, c.archived
         FROM transfers x
         JOIN transaction_lines la ON la.transfer_id = x.id AND la.amount < 0
         JOIN transactions a ON a.id = la.transaction_id
         JOIN transaction_lines lb ON lb.transfer_id = x.id AND lb.amount > 0
         JOIN transactions b ON b.id = lb.transaction_id
         LEFT JOIN categories c ON c.id = x.category_id
         ORDER BY max(a.date, b.date) DESC, x.id DESC",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut latest = HashMap::new();
    for (a, b, category, archived) in found {
        let category = category.filter(|_| archived != Some(true));
        latest.entry((a.min(b), a.max(b))).or_insert(category);
    }
    Ok(latest)
}

fn transfer_category(
    latest: &HashMap<(i64, i64), Option<String>>,
    own: &Account,
    other: &Account,
) -> Option<String> {
    let allowed =
        transfer_allows_category((own.r#type, own.currency), (other.r#type, other.currency));
    let key = (own.id.min(other.id), own.id.max(other.id));
    latest.get(&key).cloned().flatten().filter(|_| allowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_of_payees() {
        assert_eq!(stem("ALBERT HEIJN 1234"), "albert heijn");
        assert_eq!(stem("Albert Heijn 5678"), "albert heijn");
        assert_eq!(stem("Acme B.V."), "acme b v");
        assert_eq!(stem("  Café   de Paris! "), "café de paris");
        assert_eq!(stem("1234"), "");
    }

    #[test]
    fn numbers_of_statements() {
        assert_eq!(
            number("417164300", "EUR"),
            ("417164300".into(), "417164300".into())
        );
        assert_eq!(
            number("NL91ABNA0417164300EUR", "EUR"),
            ("NL91ABNA0417164300".into(), "417164300".into())
        );
        assert_eq!(number("0417164300", "EUR").1, "417164300");
        assert_eq!(number("12-34/EUR", "EUR").0, "12-34/");
    }
}
