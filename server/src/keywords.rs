//! Keywords of categories and accounts, which sort the rows of bank statements before history
//! does, and the file that saves and loads all of them at once.

use std::collections::HashMap;

use axum::extract::State;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::categories::CategoryType;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::import::file::{Lines, blank, describe};
use crate::text::{self, Name};

const MAX_LENGTH: usize = 100;
const MAX_FILE: usize = 1024 * 1024;

/// The keywords of a category or an account, in the order they were given. The database gives
/// them as a JSON array.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(transparent)]
pub struct Keywords(pub Vec<String>);

impl TryFrom<String> for Keywords {
    type Error = serde_json::Error;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        serde_json::from_str(&text).map(Keywords)
    }
}

/// The keywords of the category `c`, as a JSON array.
macro_rules! of_category {
    () => {
        "(SELECT json_group_array(text ORDER BY id) FROM keywords WHERE category_id = c.id)"
    };
}
pub(crate) use of_category;

/// The keywords of the account `a`, as a JSON array.
macro_rules! of_account {
    () => {
        "(SELECT json_group_array(text ORDER BY id) FROM keywords WHERE account_id = a.id)"
    };
}
pub(crate) use of_account;

/// A keyword without the spaces around and inside it that do not count, and why it is wrong.
fn clean_one(text: &str) -> Result<Name, String> {
    let shown = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if shown.is_empty() {
        return Err("A keyword is not empty.".into());
    }
    if shown.chars().count() > MAX_LENGTH {
        return Err(format!("A keyword has at most {MAX_LENGTH} characters."));
    }
    if shown.contains(';') {
        return Err("A keyword has no semicolon.".into());
    }
    let key = shown.to_lowercase();
    Ok(Name { shown, key })
}

/// Cleans the keywords of one category or account. `what` names it in the messages.
fn clean_list<'a>(
    list: impl IntoIterator<Item = &'a str>,
    what: &str,
) -> Result<Vec<Name>, String> {
    let mut cleaned: Vec<Name> = Vec::new();
    for text in list {
        let keyword = clean_one(text)?;
        if cleaned.iter().any(|k| k.key == keyword.key) {
            return Err(format!(
                "The {what} has the keyword \u{201c}{}\u{201d} already.",
                keyword.shown
            ));
        }
        cleaned.push(keyword);
    }
    Ok(cleaned)
}

/// Cleans the keywords of a change of a category or an account.
pub fn clean(list: &[String], what: &str) -> ApiResult<Vec<Name>> {
    clean_list(list.iter().map(String::as_str), what).map_err(|m| ApiError::invalid("keywords", m))
}

/// What keywords belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Category(i64),
    Account(i64),
}

impl Owner {
    fn column(self) -> (&'static str, i64) {
        match self {
            Owner::Category(id) => ("category_id", id),
            Owner::Account(id) => ("account_id", id),
        }
    }
}

/// Replaces the keywords of a category or an account.
pub async fn replace(conn: &mut SqliteConnection, owner: Owner, list: &[Name]) -> sqlx::Result<()> {
    let (column, id) = owner.column();
    let delete = sqlx::AssertSqlSafe(format!("DELETE FROM keywords WHERE {column} = ?"));
    sqlx::query(delete).bind(id).execute(&mut *conn).await?;
    let insert = format!("INSERT INTO keywords (text, text_key, {column}) VALUES (?, ?, ?)");
    for keyword in list {
        sqlx::query(sqlx::AssertSqlSafe(insert.clone()))
            .bind(&keyword.shown)
            .bind(&keyword.key)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
/// Categories in the order of the Categories page, expenses before income, then accounts by name,
/// with their keywords.
async fn owners(conn: &mut SqliteConnection) -> sqlx::Result<Vec<Listed>> {
    let categories: Vec<(String, String, String, i64, bool)> = sqlx::query_as(
        "SELECT c.type, c.name, c.name_key, c.id, c.archived FROM categories c
         ORDER BY c.type = 'income',
             (SELECT g.position FROM category_groups g WHERE g.id = c.group_id) NULLS LAST,
             c.position, c.name_key",
    )
    .fetch_all(&mut *conn)
    .await?;
    let accounts: Vec<(String, String, i64, bool)> =
        sqlx::query_as("SELECT name, name_key, id, archived FROM accounts ORDER BY name_key")
            .fetch_all(&mut *conn)
            .await?;
    let texts: Vec<(Option<i64>, Option<i64>, String)> =
        sqlx::query_as("SELECT category_id, account_id, text FROM keywords ORDER BY id")
            .fetch_all(&mut *conn)
            .await?;
    let categories = categories
        .into_iter()
        .map(|(kind, name, key, id, archived)| Listed {
            owner: Owner::Category(id),
            kind,
            name,
            key,
            archived,
            keywords: Vec::new(),
        });
    let accounts = accounts
        .into_iter()
        .map(|(name, key, id, archived)| Listed {
            owner: Owner::Account(id),
            kind: "account".into(),
            name,
            key,
            archived,
            keywords: Vec::new(),
        });
    let mut listed: Vec<Listed> = categories.chain(accounts).collect();
    let at: HashMap<Owner, usize> = listed
        .iter()
        .enumerate()
        .map(|(i, l)| (l.owner, i))
        .collect();
    for (category, account, text) in texts {
        let owner = match (category, account) {
            (Some(id), _) => Owner::Category(id),
            (_, Some(id)) => Owner::Account(id),
            _ => continue,
        };
        if let Some(i) = at.get(&owner) {
            listed[*i].keywords.push(text);
        }
    }
    Ok(listed)
}

struct Listed {
    owner: Owner,
    /// `expense`, `income` or `account`, as the file writes it.
    kind: String,
    name: String,
    key: String,
    archived: bool,
    keywords: Vec<String>,
}

/// The file of all keywords.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeywordsCsv {
    /// A CSV file with the columns Type, Name and Keywords: one line for each category or
    /// account with keywords, which are separated by semicolons.
    content: String,
}

/// All keywords as a CSV file, categories in the order of the Categories page, then accounts.
#[utoipa::path(
    get, path = "/keywords/csv", tag = "keywords",
    responses((status = 200, body = KeywordsCsv), (status = "default", body = ErrorBody))
)]
pub async fn save_keywords(State(db): State<Db>) -> ApiResult<axum::Json<KeywordsCsv>> {
    let mut conn = db.reader().acquire().await?;
    let listed = owners(&mut conn).await?;
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    let failed = |e: csv::Error| ApiError::Internal(e.into());
    writer
        .write_record(["Type", "Name", "Keywords"])
        .map_err(failed)?;
    for item in listed.iter().filter(|l| !l.keywords.is_empty()) {
        writer
            .write_record([&item.kind, &item.name, &item.keywords.join("; ")])
            .map_err(failed)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("{e}")))?;
    let content = String::from_utf8(bytes).map_err(|e| ApiError::Internal(e.into()))?;
    Ok(axum::Json(KeywordsCsv { content }))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeywordsFile {
    content: String,
    /// Replace all keywords with the file's, when it has no errors. Otherwise only check it.
    apply: bool,
}

/// An error at a line of the file of keywords.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LineError {
    /// Counted from 1.
    line: u64,
    /// Type, Name or Keywords. None for the file as a whole.
    column: Option<String>,
    message: String,
}

/// What loading the file does, or would do.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeywordsLoad {
    /// Nothing changes while the file has errors.
    errors: Vec<LineError>,
    /// Categories and accounts whose keywords the file changes.
    changed: usize,
    /// Categories and accounts with keywords that the file does not name. They lose them.
    cleared: usize,
    /// Whether the keywords were replaced.
    applied: bool,
}

/// Checks a file of keywords, and replaces all keywords with it when asked and it has no
/// errors.
#[utoipa::path(
    post, path = "/keywords/csv", tag = "keywords", request_body = KeywordsFile,
    responses((status = 200, body = KeywordsLoad), (status = "default", body = ErrorBody))
)]
pub async fn load_keywords(
    State(db): State<Db>,
    Json(input): Json<KeywordsFile>,
) -> ApiResult<axum::Json<KeywordsLoad>> {
    let mut tx = db.write().await?;
    let listed = owners(&mut tx).await?;
    let (wanted, errors) = read(&input.content, &listed);
    let mut load = KeywordsLoad {
        errors,
        changed: 0,
        cleared: 0,
        applied: false,
    };
    let mut changes: Vec<(Owner, Vec<Name>)> = Vec::new();
    for item in &listed {
        let new = wanted.get(&item.owner);
        let old: Vec<&str> = item.keywords.iter().map(String::as_str).collect();
        let same = match new {
            Some(new) => new.iter().map(|k| k.shown.as_str()).eq(old.iter().copied()),
            None => old.is_empty(),
        };
        if same {
            continue;
        }
        match new {
            Some(_) => load.changed += 1,
            None => load.cleared += 1,
        }
        changes.push((item.owner, new.cloned().unwrap_or_default()));
    }
    if input.apply && load.errors.is_empty() {
        for (owner, list) in &changes {
            replace(&mut tx, *owner, list).await?;
            let bump = match owner {
                Owner::Category(_) => "UPDATE categories SET version = version + 1 WHERE id = ?",
                Owner::Account(_) => "UPDATE accounts SET version = version + 1 WHERE id = ?",
            };
            sqlx::query(bump)
                .bind(owner.column().1)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        load.applied = true;
    }
    Ok(axum::Json(load))
}

/// The keywords that a file gives, and its errors.
fn read(content: &str, listed: &[Listed]) -> (HashMap<Owner, Vec<Name>>, Vec<LineError>) {
    let mut wanted = HashMap::new();
    let mut errors = Vec::new();
    let whole = |message: &str| LineError {
        line: 1,
        column: None,
        message: message.to_owned(),
    };
    if content.len() > MAX_FILE {
        errors.push(whole("A file of keywords has at most 1 MB."));
        return (wanted, errors);
    }
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(content.as_bytes());
    let mut lines = Lines::new(content);
    let mut columns: Option<[usize; 3]> = None;
    let mut seen: HashMap<Owner, u64> = HashMap::new();
    for record in reader.records() {
        let record = match record {
            Ok(record) => record,
            Err(error) => {
                errors.push(whole(&describe(error)));
                break;
            }
        };
        if blank(&record) {
            continue;
        }
        let line = record.position().map_or(0, |p| lines.at(p.byte()));
        let Some([kind_at, name_at, keywords_at]) = columns else {
            let find = |name: &str| {
                record
                    .iter()
                    .position(|v| v.trim().eq_ignore_ascii_case(name))
            };
            match (find("Type"), find("Name"), find("Keywords")) {
                (Some(t), Some(n), Some(k)) => columns = Some([t, n, k]),
                _ => {
                    errors.push(LineError {
                        line,
                        column: None,
                        message: "The first line names the columns Type, Name and Keywords.".into(),
                    });
                    break;
                }
            }
            continue;
        };
        let value = |at: usize| record.get(at).unwrap_or("").trim();
        let mut error = |column: &str, message: String| {
            errors.push(LineError {
                line,
                column: Some(column.to_owned()),
                message,
            });
        };
        let kind = value(kind_at).to_lowercase();
        let what = match kind.as_str() {
            "expense" => "expense category",
            "income" => "income category",
            "account" => "account",
            _ => {
                error(
                    "Type",
                    "Write the type as expense, income or account.".into(),
                );
                continue;
            }
        };
        let name = match text::name(value(name_at)) {
            Ok(name) => name,
            Err(_) => {
                error("Name", format!("Write the name of the {what}."));
                continue;
            }
        };
        let Some(item) = listed.iter().find(|l| l.kind == kind && l.key == name.key) else {
            error(
                "Name",
                format!("There is no {what} \u{201c}{}\u{201d}.", name.shown),
            );
            continue;
        };
        if let Some(earlier) = seen.get(&item.owner) {
            error("Name", format!("This {what} is on line {earlier} already."));
            continue;
        }
        seen.insert(item.owner, line);
        let texts = value(keywords_at)
            .split(';')
            .filter(|t| !t.trim().is_empty());
        let short = if kind == "account" {
            "account"
        } else {
            "category"
        };
        match clean_list(texts, short) {
            Ok(list) => {
                wanted.insert(item.owner, list);
            }
            Err(message) => error("Keywords", message),
        }
    }
    if columns.is_none() && errors.is_empty() {
        errors.push(whole("The file is empty."));
    }
    (wanted, errors)
}

/// What a keyword sorts a row into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gives {
    Category {
        r#type: CategoryType,
        name: String,
    },
    /// A transfer with the account of this id.
    Account(i64),
}

/// One keyword, ready to be found in a payee or a note.
#[derive(Debug)]
pub struct Matcher {
    pattern: Regex,
    /// In characters. The longest keyword that matches decides.
    length: usize,
    /// The place of its category or account: the lower one decides between equal lengths.
    rank: usize,
    pub keyword: String,
    pub gives: Gives,
}

/// The keywords that sort rows, of categories and accounts that are not archived.
#[derive(Debug, Default)]
pub struct Matchers(Vec<Matcher>);

/// A keyword that starts a word: at the start of the text or after a character that is not a
/// letter or a digit, ignoring letter case, with any spaces between its words.
fn pattern(keyword: &str) -> Regex {
    let words: Vec<String> = keyword.split_whitespace().map(regex::escape).collect();
    Regex::new(&format!(
        r"(?i)(?:^|[^\p{{L}}\p{{N}}]){}",
        words.join(r"\s+")
    ))
    .expect("an escaped keyword is a pattern")
}

impl Matchers {
    /// Keywords in the order that decides between equal lengths.
    pub fn new(entries: Vec<(String, Gives)>) -> Self {
        Self(
            entries
                .into_iter()
                .enumerate()
                .map(|(rank, (keyword, gives))| Matcher {
                    pattern: pattern(&keyword),
                    length: keyword.chars().count(),
                    rank,
                    keyword,
                    gives,
                })
                .collect(),
        )
    }

    pub async fn load(conn: &mut SqliteConnection) -> sqlx::Result<Self> {
        let listed = owners(conn).await?;
        let mut entries = Vec::new();
        for item in listed.into_iter().filter(|l| !l.archived) {
            let gives = match (item.owner, item.kind.as_str()) {
                (Owner::Account(id), _) => Gives::Account(id),
                (Owner::Category(_), kind) => Gives::Category {
                    r#type: match kind {
                        "income" => CategoryType::Income,
                        _ => CategoryType::Expense,
                    },
                    name: item.name.clone(),
                },
            };
            entries.extend(item.keywords.into_iter().map(|k| (k, gives.clone())));
        }
        Ok(Self::new(entries))
    }

    /// The keyword that decides a row of money in or out of the account `own`: expense
    /// categories for money out, income categories for money in, and other accounts for both.
    pub fn find(
        &self,
        money_in: bool,
        own: i64,
        payee: Option<&str>,
        note: Option<&str>,
    ) -> Option<&Matcher> {
        let fits = |m: &&Matcher| match &m.gives {
            Gives::Category { r#type, .. } => (*r#type == CategoryType::Income) == money_in,
            Gives::Account(id) => *id != own,
        };
        let found = |m: &&Matcher| {
            [payee, note]
                .into_iter()
                .flatten()
                .any(|text| m.pattern.is_match(text))
        };
        self.0
            .iter()
            .filter(fits)
            .filter(found)
            .min_by_key(|m| (std::cmp::Reverse(m.length), m.rank))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expense(name: &str) -> Gives {
        Gives::Category {
            r#type: CategoryType::Expense,
            name: name.into(),
        }
    }

    fn income(name: &str) -> Gives {
        Gives::Category {
            r#type: CategoryType::Income,
            name: name.into(),
        }
    }

    fn decide<'a>(m: &'a Matchers, money_in: bool, payee: &str, note: &str) -> Option<&'a str> {
        m.find(money_in, 1, Some(payee), Some(note))
            .map(|m| m.keyword.as_str())
    }

    #[test]
    fn a_keyword_starts_a_word() {
        let m = Matchers::new(vec![
            ("AMAZON".into(), expense("Shop")),
            ("AVIA".into(), expense("Car")),
            ("WWW.OVPAY.NL".into(), expense("Transport")),
            ("ALBERT HEIJN".into(), expense("Groceries")),
            ("продукты".into(), expense("Groceries")),
        ]);
        assert_eq!(
            decide(&m, false, "AMAZONPAYMENTS EUROPE SCA", ""),
            Some("AMAZON")
        );
        assert_eq!(decide(&m, false, "STRAWBERRIYAVIA ING ZAKELIJK", ""), None);
        assert_eq!(decide(&m, false, "TANK-AVIA DELFT", ""), Some("AVIA"));
        assert_eq!(
            decide(&m, false, "NLOVWRJVRWKXXPWJP4", "WWW.OVPAY.NL"),
            Some("WWW.OVPAY.NL")
        );
        // The dots are dots.
        assert_eq!(decide(&m, false, "WWWXOVPAYXNL", ""), None);
        // Several words with the padding of the bank, in any letter case.
        assert_eq!(
            decide(&m, false, "albert   heijn 1391", ""),
            Some("ALBERT HEIJN")
        );
        assert_eq!(decide(&m, false, "ALBERTHEIJN", ""), None);
        assert_eq!(decide(&m, false, "ПРОДУКТЫ У ДОМА", ""), Some("продукты"));
        assert_eq!(decide(&m, false, "", ""), None);
    }

    #[test]
    fn the_longest_keyword_wins() {
        let m = Matchers::new(vec![
            ("AH".into(), expense("Groceries")),
            ("ALBERT HEIJN".into(), expense("Groceries")),
            ("ALBERT HEIJN ONLINE".into(), expense("Delivery")),
            ("WWW.OVPAY.NL".into(), expense("Transport")),
            ("SHOP".into(), expense("First")),
            ("SHOP".into(), expense("Second")),
            ("ICS".into(), Gives::Account(7)),
            ("SALARY".into(), income("Salary")),
        ]);
        let gives = |money_in: bool, payee: &str, note: &str| {
            m.find(money_in, 1, Some(payee), Some(note))
                .map(|m| m.gives.clone())
        };
        assert_eq!(
            gives(false, "ALBERT HEIJN ONLINE", ""),
            Some(expense("Delivery"))
        );
        assert_eq!(
            gives(false, "ALBERT HEIJN 1391", ""),
            Some(expense("Groceries"))
        );
        assert_eq!(
            gives(false, "AH TO GO", "WWW.OVPAY.NL"),
            Some(expense("Transport"))
        );
        // Equal lengths: the earlier category.
        assert_eq!(gives(false, "SHOP", ""), Some(expense("First")));
        // The direction: expense keywords for money out, income keywords for money in, and
        // accounts for both.
        assert_eq!(gives(true, "ALBERT HEIJN", ""), None);
        assert_eq!(gives(true, "ACME", "SALARY"), Some(income("Salary")));
        assert_eq!(gives(false, "ACME", "SALARY"), None);
        assert_eq!(gives(false, "ICS", ""), Some(Gives::Account(7)));
        assert_eq!(gives(true, "ICS", ""), Some(Gives::Account(7)));
        // Not a transfer with the account itself.
        assert_eq!(m.find(false, 7, Some("ICS"), None).map(|m| &m.gives), None);
    }

    #[test]
    fn keywords_are_cleaned() {
        let list = |texts: &[&str]| clean_list(texts.iter().copied(), "category");
        let names: Vec<String> = list(&[" ALBERT   HEIJN ", "Jumbo"])
            .unwrap()
            .into_iter()
            .map(|n| n.shown)
            .collect();
        assert_eq!(names, ["ALBERT HEIJN", "Jumbo"]);
        assert_eq!(
            list(&["JUMBO", "jumbo"]).unwrap_err(),
            "The category has the keyword \u{201c}jumbo\u{201d} already."
        );
        assert!(list(&["  "]).is_err());
        assert!(list(&["A;B"]).is_err());
        assert!(list(&[&"x".repeat(101)]).is_err());
    }
}
