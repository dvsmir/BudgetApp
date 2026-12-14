//! Calendar dates and months without a time or time zone, as on a bank statement.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use time::Date;
use time::macros::format_description;
use utoipa::ToSchema;

/// A date in the form `2026-12-13`. Text order is date order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, sqlx::Type, ToSchema)]
#[serde(transparent)]
#[sqlx(transparent)]
#[schema(value_type = String, format = Date, example = "2026-12-13")]
pub struct Day(String);

impl Day {
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == 10
            && text.as_bytes()[0].is_ascii_digit()
            && Date::parse(text, format_description!("[year]-[month]-[day]")).is_ok();
        valid.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| serde::de::Error::custom("a date must look like 2026-12-13"))
    }
}

/// A month in the form `2026-12`. Text order is time order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, sqlx::Type, ToSchema)]
#[serde(transparent)]
#[sqlx(transparent)]
#[schema(value_type = String, pattern = r"^\d{4}-\d{2}$", example = "2026-12")]
pub struct Month(String);

impl Month {
    pub fn parse(text: &str) -> Option<Self> {
        Day::parse(&format!("{text}-01")).map(|_| Self(text.to_owned()))
    }

    pub fn previous(&self) -> Option<Self> {
        self.shifted(-1)
    }

    pub fn next(&self) -> Option<Self> {
        self.shifted(1)
    }

    fn shifted(&self, months: i32) -> Option<Self> {
        let (year, month) = self.parts();
        let count = year * 12 + month - 1 + months;
        (0..120_000)
            .contains(&count)
            .then(|| Self(format!("{:04}-{:02}", count / 12, count % 12 + 1)))
    }

    fn parts(&self) -> (i32, i32) {
        let number = |text: &str| text.parse().expect("a month has only digits");
        (number(&self.0[..4]), number(&self.0[5..]))
    }
}

/// For messages to people, such as `December 2026`.
impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const NAMES: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let (year, month) = self.parts();
        write!(f, "{} {year}", NAMES[month as usize - 1])
    }
}

impl<'de> Deserialize<'de> for Month {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("a month must look like 2026-12"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_real_dates() {
        assert!(Day::parse("2028-02-29").is_some());
        for text in [
            "2026-02-29",
            "2026-13-01",
            "26-1-1",
            "13.12.2026",
            "+026-12-13",
            "",
        ] {
            assert!(Day::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn months_follow_each_other() {
        let month = |text| Month::parse(text).unwrap();
        assert_eq!(month("2026-12").next(), Some(month("2027-01")));
        assert_eq!(month("2027-01").previous(), Some(month("2026-12")));
        assert_eq!(month("2026-06").next(), Some(month("2026-07")));
        assert_eq!(month("2026-06").previous(), Some(month("2026-05")));
        assert_eq!(month("9999-12").next(), None);
        assert_eq!(month("0000-01").previous(), None);
        assert!(month("2026-12") < month("2027-01"));
        assert_eq!(month("2026-12").to_string(), "December 2026");
    }

    #[test]
    fn accepts_only_real_months() {
        for text in [
            "2026-13",
            "2026-00",
            "2026-1",
            "2026-12-01",
            "26-12",
            "2026/12",
            "",
        ] {
            assert!(Month::parse(text).is_none(), "{text}");
        }
    }
}
