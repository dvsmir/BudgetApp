//! The part of regular repayments that is interest. An account has percentages, each valid from
//! a date. The views `repayments` and `ledger_lines` calculate the interest from them, and it is
//! never saved. [`Percent::of`] does the same for the rows of a file that are not saved yet.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::date::Day;
use crate::error::{ApiError, ApiResult};
use crate::money::Amount;

/// A percentage from 0 to 100 in hundredths. Decimal text such as `"29.5"` in the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ToSchema)]
#[schema(value_type = String, pattern = r"^\d{1,3}(\.\d{1,2})?$", example = "29.5")]
pub struct Percent(i64);

impl Percent {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        const FORM: &str = "a percentage is from 0 to 100, with at most two decimals";
        let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        if !digits(whole) || !digits(part) || whole.len() > 3 || part.len() > 2 {
            return Err(FORM);
        }
        let hundredths: i64 = format!("{whole}{part:0<2}").parse().map_err(|_| FORM)?;
        (hundredths <= 10_000)
            .then_some(Self(hundredths))
            .ok_or(FORM)
    }

    /// This part of an amount that was paid, rounded to hundredths, halves away from zero.
    pub fn of(self, paid: Amount) -> Amount {
        paid.times(self.0).divided(10_000)
    }
}

impl fmt::Display for Percent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (whole, part) = (self.0 / 100, self.0 % 100);
        match part {
            0 => write!(f, "{whole}"),
            _ if part % 10 == 0 => write!(f, "{whole}.{}", part / 10),
            _ => write!(f, "{whole}.{part:02}"),
        }
    }
}

impl Serialize for Percent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// The part of repayments that is interest, from a date until the next one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InterestFrom {
    pub from: Day,
    pub percent: Percent,
}

impl InterestFrom {
    /// Reads what [`fmt::Display`] writes, such as `29.5% 2027-01-01`.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        const FORM: &str = "Write each percentage with its date, such as 29.5% 2027-01-01.";
        let (percent, from) = text.trim().split_once(char::is_whitespace).ok_or(FORM)?;
        let percent = percent.strip_suffix('%').unwrap_or(percent);
        Ok(Self {
            from: Day::parse(from.trim()).ok_or(FORM)?,
            percent: Percent::parse(percent)
                .map_err(|_| "A percentage is from 0 to 100, with at most two decimals.")?,
        })
    }
}

impl fmt::Display for InterestFrom {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}% {}", self.percent, self.from.as_str())
    }
}

/// The percentages of an account, by date. The database gives them as a JSON array of texts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Percentages(pub Vec<InterestFrom>);

impl TryFrom<String> for Percentages {
    type Error = serde_json::Error;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let list: Vec<(Day, i64)> = serde_json::from_str(&text)?;
        let list = list.into_iter().map(|(from, hundredths)| InterestFrom {
            from,
            percent: Percent(hundredths),
        });
        Ok(Self(list.collect()))
    }
}

/// The percentages of the account `a`, as a JSON array.
macro_rules! of_account {
    () => {
        "(SELECT json_group_array(json_array(valid_from, hundredths) ORDER BY valid_from)
          FROM repayment_interest WHERE account_id = a.id)"
    };
}
pub(crate) use of_account;

impl Percentages {
    /// The interest of a repayment that arrives on a date.
    pub fn of(&self, paid: Amount, date: &Day) -> Amount {
        let valid = self.0.iter().rev().find(|p| p.from <= *date);
        valid.map_or(Amount::ZERO, |p| p.percent.of(paid))
    }
}

/// Sorts percentages by date. Two with the same date are an error.
pub fn clean(mut list: Vec<InterestFrom>) -> Result<Percentages, String> {
    list.sort_by(|a, b| a.from.cmp(&b.from));
    match list.windows(2).find(|pair| pair[0].from == pair[1].from) {
        Some(pair) => Err(format!(
            "Two percentages start on {}.",
            pair[0].from.as_str()
        )),
        None => Ok(Percentages(list)),
    }
}

/// Checks the percentages of a request for an account that has regular repayments, or has not.
pub fn check(list: &[InterestFrom], repayments: bool) -> ApiResult<Percentages> {
    let invalid = |message: String| ApiError::invalid("interest", message);
    if !repayments && !list.is_empty() {
        return Err(invalid(
            "Only an account with regular repayments has interest percentages.".into(),
        ));
    }
    clean(list.to_vec()).map_err(invalid)
}

/// Replaces the percentages of an account.
pub async fn replace(
    conn: &mut SqliteConnection,
    account: i64,
    list: &Percentages,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM repayment_interest WHERE account_id = ?")
        .bind(account)
        .execute(&mut *conn)
        .await?;
    for InterestFrom { from, percent } in &list.0 {
        sqlx::query(
            "INSERT INTO repayment_interest (account_id, valid_from, hundredths) VALUES (?, ?, ?)",
        )
        .bind(account)
        .bind(from)
        .bind(percent.0)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Amounts of one repayment, or of several.
#[derive(Debug, Clone, Copy, Default, Serialize, ToSchema)]
pub struct Split {
    /// What was paid.
    paid: Amount,
    /// The calculated part that is interest.
    interest: Amount,
    /// What the debt fell by: paid without the interest.
    repaid: Amount,
}

impl Split {
    fn new(paid: Amount, interest: Amount) -> Self {
        Self {
            paid,
            interest,
            repaid: paid.plus(interest.negated()),
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Repayment {
    /// The entry in the account.
    id: i64,
    date: Day,
    #[serde(flatten)]
    split: Split,
}

/// The repayments of a year, newest first, and their totals.
#[derive(Serialize, ToSchema)]
pub struct RepaymentYear {
    year: i32,
    #[serde(flatten)]
    total: Split,
    repayments: Vec<Repayment>,
}

/// The repayments to an account, newest first. An account without regular repayments has none.
pub async fn repayments(
    conn: &mut SqliteConnection,
    account: i64,
) -> sqlx::Result<Vec<RepaymentYear>> {
    let found: Vec<(i64, Day, Amount, Amount)> = sqlx::query_as(
        "SELECT id, date, paid, interest FROM repayments WHERE account_id = ?
         ORDER BY date DESC, id DESC",
    )
    .bind(account)
    .fetch_all(conn)
    .await?;
    let mut years: Vec<RepaymentYear> = vec![];
    for (id, date, paid, interest) in found {
        let year = date.as_str()[..4].parse().expect("a day has a year");
        if years.last().is_none_or(|last| last.year != year) {
            years.push(RepaymentYear {
                year,
                total: Split::default(),
                repayments: vec![],
            });
        }
        let last = years.last_mut().expect("the year was added");
        last.total = Split::new(
            last.total.paid.plus(paid),
            last.total.interest.plus(interest),
        );
        last.repayments.push(Repayment {
            id,
            date,
            split: Split::new(paid, interest),
        });
    }
    Ok(years)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_as_text() {
        for (text, shown) in [
            ("30", "30"),
            ("29.5", "29.5"),
            ("29.50", "29.5"),
            ("12.34", "12.34"),
            ("0.05", "0.05"),
            ("0", "0"),
            ("100", "100"),
        ] {
            assert_eq!(Percent::parse(text).unwrap().to_string(), shown);
        }
        for text in [
            "", "-1", "100.01", "33.333", "1000", ".5", "5.", "1,5", "a", "3 0",
        ] {
            assert!(Percent::parse(text).is_err(), "{text}");
        }
        for text in ["29.5% 2027-01-01", " 29.50  2027-01-01 "] {
            let parsed = InterestFrom::parse(text).unwrap();
            assert_eq!(parsed.to_string(), "29.5% 2027-01-01");
        }
        for text in ["30%", "2027-01-01", "30% 2027-13-01", "2027-01-01 30%"] {
            assert!(InterestFrom::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn interest_is_rounded_to_hundredths() {
        for (paid, percent, interest) in [
            ("1000.00", "30", "300.00"),
            ("1234.50", "33.33", "411.46"),
            // Exactly half a hundredth.
            ("0.01", "50", "0.01"),
            ("0.01", "49.99", "0.00"),
            ("9999999999.99", "100", "9999999999.99"),
        ] {
            let (paid, percent) = (Amount::parse(paid).unwrap(), Percent::parse(percent));
            assert_eq!(percent.unwrap().of(paid).to_string(), interest);
        }
    }
}
