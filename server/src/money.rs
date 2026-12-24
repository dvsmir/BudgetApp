//! Exact amounts of money.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use utoipa::ToSchema;

/// 999,999,999,999.99. Sums of many entries stay far from the limit of the number type.
const MAX: i64 = 99_999_999_999_999;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    sqlx::Type,
    ToSchema,
)]
#[serde(rename_all = "UPPERCASE")]
#[sqlx(rename_all = "UPPERCASE")]
pub enum Currency {
    Eur,
    Usd,
    Rub,
}

impl Currency {
    pub const ALL: [Self; 3] = [Self::Eur, Self::Usd, Self::Rub];

    /// The ISO code, such as `EUR`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Eur => "EUR",
            Self::Usd => "USD",
            Self::Rub => "RUB",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == code)
    }
}

/// A number of hundredths of a currency unit. Decimal text such as `"1234.56"` in the API.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, sqlx::Type, ToSchema,
)]
#[sqlx(transparent)]
#[schema(value_type = String, pattern = r"^-?\d{1,12}(\.\d{1,2})?$", example = "1234.56")]
pub struct Amount(i64);

impl Amount {
    pub const ZERO: Self = Self(0);

    pub fn parse(text: &str) -> Result<Self, &'static str> {
        const FORM: &str = "an amount must look like 1234.56";
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (whole, cents) = digits.split_once('.').unwrap_or((digits, "0"));
        let number = |part: &str| {
            let valid = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            valid.then_some(()).ok_or(FORM)
        };
        number(whole)?;
        number(cents)?;
        if cents.len() > 2 {
            return Err("an amount has at most two decimals");
        }
        let whole = whole.trim_start_matches('0');
        if whole.len() > 12 {
            return Err("the amount is too large");
        }
        let minor: i64 = format!("0{whole}{cents:0<2}").parse().map_err(|_| FORM)?;
        Ok(Self(if negative { -minor } else { minor }))
    }

    /// The number of hundredths, for calculations that need more than sums.
    pub fn minor(self) -> i64 {
        self.0
    }

    pub fn from_minor(minor: i64) -> Self {
        Self(minor)
    }

    pub fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Whether a single entry can have this amount.
    pub fn within_limit(self) -> bool {
        self.0.abs() <= MAX
    }

    /// For sums of stored amounts, which stay far from the limit of the number type.
    pub fn plus(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }

    pub fn minus(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    pub fn negated(self) -> Self {
        Self(-self.0)
    }

    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    /// The amount times a small number, such as a percentage in hundredths.
    pub fn times(self, by: i64) -> Self {
        Self(self.0 * by)
    }

    /// The amount divided by a positive number, rounded to hundredths, halves away from zero.
    pub fn divided(self, by: i64) -> Self {
        assert!(by > 0, "divided by {by}");
        let (quotient, rest) = (self.0 / by, self.0 % by);
        let up = rest.abs() * 2 >= by;
        Self(quotient + if up { self.0.signum() } else { 0 })
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let minor = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", minor / 100, minor % 100)
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// An amount in a currency. Different currencies cannot be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money {
    pub amount: Amount,
    pub currency: Currency,
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.amount, self.currency.code())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MoneyError {
    DifferentCurrencies,
    TooLarge,
}

impl Money {
    pub fn new(amount: Amount, currency: Currency) -> Self {
        Self { amount, currency }
    }

    pub fn plus(self, other: Self) -> Result<Self, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::DifferentCurrencies);
        }
        let sum = self.amount.0.checked_add(other.amount.0);
        let amount = Amount(sum.ok_or(MoneyError::TooLarge)?);
        Ok(Self { amount, ..self })
    }
}

/// The rate of an exchange, such as 105.2632 RUB per EUR. It is never below 1.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Rate {
    /// Units of `currency` for one unit of `per`, with four decimals.
    #[schema(example = "105.2632")]
    pub value: String,
    pub currency: Currency,
    pub per: Currency,
}

impl Rate {
    /// The rate between two positive amounts. None when the currency is the same.
    pub fn between(a: Money, b: Money) -> Option<Self> {
        if a.currency == b.currency || !a.amount.is_positive() || !b.amount.is_positive() {
            return None;
        }
        let (more, less) = match a.amount.cmp(&b.amount) {
            Ordering::Less => (b, a),
            _ => (a, b),
        };
        let (more_minor, less_minor) = (i128::from(more.amount.0), i128::from(less.amount.0));
        let scaled = (more_minor * 10_000 * 2 + less_minor) / (less_minor * 2);
        Some(Self {
            value: format!("{}.{:04}", scaled / 10_000, scaled % 10_000),
            currency: more.currency,
            per: less.currency,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_rounds_halves_away_from_zero() {
        let amount = |text| Amount::parse(text).unwrap();
        assert_eq!(amount("4800").divided(8), amount("600"));
        assert_eq!(amount("1").divided(3), amount("0.33"));
        assert_eq!(amount("2").divided(3), amount("0.67"));
        assert_eq!(amount("0.05").divided(2), amount("0.03"));
        assert_eq!(amount("-0.05").divided(2), amount("-0.03"));
        assert_eq!(amount("-0.04").divided(3), amount("-0.01"));
        assert_eq!(amount("-30").divided(12), amount("-2.50"));
    }

    fn amount(text: &str) -> Amount {
        Amount::parse(text).unwrap()
    }

    #[test]
    fn parses_and_formats_exactly() {
        for (text, formatted) in [
            ("0", "0.00"),
            ("-0.00", "0.00"),
            ("12.5", "12.50"),
            ("0.07", "0.07"),
            ("-0.07", "-0.07"),
            ("007.10", "7.10"),
            ("25000000.55", "25000000.55"),
            ("999999999999.99", "999999999999.99"),
            ("-999999999999.99", "-999999999999.99"),
        ] {
            assert_eq!(amount(text).to_string(), formatted);
        }
    }

    #[test]
    fn rejects_everything_else() {
        for text in [
            "",
            "-",
            ".",
            "1.",
            ".5",
            "1,5",
            "10.005",
            "1000000000000",
            "+1",
            "--1",
            "1e3",
            " 1",
            "1 000",
            "1.2.3",
            "٣",
            "NaN",
        ] {
            assert!(Amount::parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn is_text_in_json() {
        assert_eq!(serde_json::to_string(&amount("3.1")).unwrap(), r#""3.10""#);
        assert!(serde_json::from_str::<Amount>("3.1").is_err());
        assert_eq!(
            serde_json::from_str::<Amount>(r#""3.1""#).unwrap(),
            amount("3.10")
        );
    }

    #[test]
    fn adds_only_the_same_currency() {
        let eur = |text| Money::new(amount(text), Currency::Eur);
        let rub = Money::new(amount("1"), Currency::Rub);
        assert_eq!(eur("0.10").plus(eur("0.20")), Ok(eur("0.30")));
        assert_eq!(eur("1").plus(rub), Err(MoneyError::DifferentCurrencies));
        let huge = Money::new(Amount(i64::MAX), Currency::Eur);
        assert_eq!(huge.plus(eur("0.01")), Err(MoneyError::TooLarge));
    }

    #[test]
    fn rate_is_at_least_one_in_both_directions() {
        let rub = Money::new(amount("100000"), Currency::Rub);
        let eur = Money::new(amount("950"), Currency::Eur);
        let rate = Rate::between(rub, eur).unwrap();
        assert_eq!(rate.value, "105.2632");
        assert_eq!((rate.currency, rate.per), (Currency::Rub, Currency::Eur));
        assert_eq!(Rate::between(eur, rub).unwrap(), rate);
        assert_eq!(Rate::between(eur, eur), None);

        let usd = Money::new(amount("950"), Currency::Usd);
        assert_eq!(Rate::between(usd, eur).unwrap().value, "1.0000");
    }
}
