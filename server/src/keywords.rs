//! Keywords of categories and accounts, which sort the rows of bank statements before history
//! does.

use std::collections::HashMap;

use regex::Regex;
use serde::Serialize;
use sqlx::SqliteConnection;

use crate::categories::CategoryType;
use crate::error::{ApiError, ApiResult};
use crate::text::Name;

const MAX_LENGTH: usize = 100;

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
pub fn clean_list<'a>(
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
    let categories: Vec<(String, String, i64, bool)> = sqlx::query_as(
        "SELECT c.type, c.name, c.id, c.archived FROM categories c
         ORDER BY c.type = 'income',
             (SELECT g.position FROM category_groups g WHERE g.id = c.group_id) NULLS LAST,
             c.position, c.name_key",
    )
    .fetch_all(&mut *conn)
    .await?;
    let accounts: Vec<(String, i64, bool)> =
        sqlx::query_as("SELECT name, id, archived FROM accounts ORDER BY name_key")
            .fetch_all(&mut *conn)
            .await?;
    let texts: Vec<(Option<i64>, Option<i64>, String)> =
        sqlx::query_as("SELECT category_id, account_id, text FROM keywords ORDER BY id")
            .fetch_all(&mut *conn)
            .await?;
    let categories = categories
        .into_iter()
        .map(|(kind, name, id, archived)| Listed {
            owner: Owner::Category(id),
            kind,
            name,
            archived,
            keywords: Vec::new(),
        });
    let accounts = accounts.into_iter().map(|(name, id, archived)| Listed {
        owner: Owner::Account(id),
        kind: "account".into(),
        name,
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
    /// `expense`, `income` or `account`.
    kind: String,
    name: String,
    archived: bool,
    keywords: Vec<String>,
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
