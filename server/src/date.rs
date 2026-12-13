//! Calendar dates without a time or time zone, as on a bank statement.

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
}
