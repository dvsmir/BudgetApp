//! Estimates the income tax that the Dutch 30% ruling saved.
//!
//! A payslip under the ruling takes a part out of the taxed pay ("Correction 30%" or "Correct. 30%
//! spec.") and pays the same part tax-free ("Exempt all."). The app does not know which other
//! lines are taxed, so the estimate starts from the withheld tax: it finds the taxed yearly income
//! with exactly this tax, adds the tax-free part, and compares the tax of both. With payslips of
//! only some months, it calculates as if the whole year were like them, and takes their part.

use std::collections::HashSet;

use crate::date::Month;
use crate::money::Amount;
use crate::pay::{self, PayDetails, PayGroup};

/// The tax-free part of the pay, by [`pay::kind_key`].
const EXEMPT: &str = "exempt all.";
/// What takes this part out of the taxed pay.
const CORRECTIONS: [&str; 2] = ["correction", "correct. 30% spec."];

/// The income tax of a year for someone below the pension age, with the national insurance.
/// Limits and credits are in euros, and percentages in thousandths.
struct Rates {
    year: i32,
    /// The upper limit and the percentage of each bracket below the last.
    brackets: &'static [(i64, i64)],
    /// General tax credit: the maximum, the income above which it falls, and by which percentage.
    general: (i64, i64, i64),
    /// Labour tax credit: above which income, the credit there, and what each further euro adds.
    /// It falls in the last part until nothing is left.
    labour: [(i64, i64, i64); 4],
}

/// The percentage of the last bracket.
const LAST_BRACKET: i64 = 49_500;

/// Published by the Belastingdienst. `docs/development.md` says where, and how to add a year.
const RATES: [Rates; 6] = [
    Rates {
        year: 2022,
        brackets: &[(69_398, 37_070)],
        general: (2_888, 21_317, 6_007),
        labour: [
            (0, 0, 4_541),
            (10_350, 470, 28_461),
            (22_356, 3_887, 2_610),
            (36_649, 4_260, -5_860),
        ],
    },
    Rates {
        year: 2023,
        brackets: &[(73_031, 36_930)],
        general: (3_070, 22_660, 6_095),
        labour: [
            (0, 0, 8_231),
            (10_740, 884, 29_861),
            (23_201, 4_605, 3_085),
            (37_691, 5_052, -6_510),
        ],
    },
    Rates {
        year: 2024,
        brackets: &[(75_518, 36_970)],
        general: (3_362, 24_812, 6_630),
        labour: [
            (0, 0, 8_425),
            (11_490, 968, 31_433),
            (24_820, 5_158, 2_471),
            (39_957, 5_532, -6_510),
        ],
    },
    Rates {
        year: 2025,
        brackets: &[(38_441, 35_820), (76_817, 37_480)],
        general: (3_068, 28_406, 6_337),
        labour: [
            (0, 0, 8_053),
            (12_169, 980, 30_030),
            (26_288, 5_220, 2_258),
            (43_071, 5_599, -6_510),
        ],
    },
    Rates {
        year: 2026,
        brackets: &[(38_883, 35_750), (78_426, 37_560)],
        general: (3_115, 29_736, 6_398),
        labour: [
            (0, 0, 8_324),
            (11_965, 996, 31_009),
            (25_845, 5_300, 1_950),
            (45_592, 5_685, -6_510),
        ],
    },
    Rates {
        year: 2027,
        brackets: &[(39_337, 35_840), (80_819, 38_020)],
        general: (3_164, 30_910, 6_340),
        labour: [
            (0, 0, 8_273),
            (12_438, 1_029, 30_297),
            (26_865, 5_400, 1_869),
            (47_784, 5_791, -6_510),
        ],
    },
];

/// 100% in thousandths of a percent.
const WHOLE: i128 = 100_000;

impl Rates {
    fn of(year: i32) -> Option<&'static Self> {
        RATES.iter().find(|rates| rates.year == year)
    }

    /// The tax on a yearly income from work, both in cents.
    fn tax(&self, income: i128) -> i128 {
        let cents = |euros: i64| i128::from(euros) * 100;
        let mut tax = 0;
        let mut from = 0;
        for (limit, percentage) in self.brackets {
            tax += (income.min(cents(*limit)) - from).max(0) * i128::from(*percentage);
            from = cents(*limit);
        }
        tax += (income - from).max(0) * i128::from(LAST_BRACKET);

        let (maximum, limit, percentage) = self.general;
        let falls = (income - cents(limit)).max(0) * i128::from(percentage);
        let general = (cents(maximum) * WHOLE - falls).max(0);

        let mut parts = self.labour.iter().rev();
        let (start, credit, percentage) = parts
            .find(|(start, ..)| *start == 0 || cents(*start) < income)
            .expect("the first part starts at zero");
        let more = (income - cents(*start)) * i128::from(*percentage);
        let labour = (cents(*credit) * WHOLE + more).max(0);

        (tax - general - labour).max(0) / WHOLE
    }

    /// The lowest yearly income with at least this tax.
    fn income(&self, tax: i128) -> i128 {
        // The credits are far below this, and what is above it is taxed by more than a third.
        let (mut low, mut high) = (0, tax * 3 + 10_000_000);
        while low < high {
            let middle = (low + high) / 2;
            if self.tax(middle) < tax {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The tax that was saved, from the tax-free pay and the withheld tax of some months.
    fn saving(&self, exempt: Amount, withheld: Amount, months: i128) -> Amount {
        let yearly = |amount: Amount| i128::from(amount.minor()) * 12 / months;
        let (exempt, withheld) = (yearly(exempt), yearly(withheld));
        let more = self.tax(self.income(withheld) + exempt) - withheld;
        Amount::from_minor((more * months / 12) as i64)
    }
}

/// What is known about the saving of an employer or of several.
#[derive(Debug, PartialEq, Eq)]
pub enum Saving {
    /// No payslip has a tax-free part, or no tax was withheld.
    Nothing,
    /// The rates of the year are not known.
    NoRates,
    Estimate(Amount),
}

/// The saving in one year from the payslips of one employer, with the month of each payment.
pub fn saving<'a>(
    year: i32,
    payslips: impl IntoIterator<Item = &'a (Month, PayDetails)>,
) -> Saving {
    let (mut exempt, mut withheld) = (Amount::ZERO, Amount::ZERO);
    let mut months = HashSet::new();
    for (month, details) in payslips {
        let Some(part) = tax_free(details) else {
            continue;
        };
        exempt = exempt.plus(part);
        withheld = withheld.plus(details.group(PayGroup::Tax));
        months.insert(month);
    }
    if !exempt.is_positive() || !withheld.is_positive() {
        return Saving::Nothing;
    }
    match Rates::of(year) {
        Some(rates) => Saving::Estimate(rates.saving(exempt, withheld, months.len() as i128)),
        None => Saving::NoRates,
    }
}

/// The tax-free part of a payslip under the ruling. Corrections of earlier months count too.
fn tax_free(details: &PayDetails) -> Option<Amount> {
    let keys = || details.lines.iter().map(|l| pay::kind_key(&l.description));
    if !keys().any(|key| CORRECTIONS.contains(&key.as_str())) {
        return None;
    }
    let mut exempt = { details.lines.iter() }.filter(|l| pay::kind_key(&l.description) == EXEMPT);
    let first = exempt.next()?.amount;
    Some(exempt.fold(first, |sum, line| sum.plus(line.amount)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount(text: &str) -> Amount {
        Amount::parse(text).unwrap()
    }

    fn tax(year: i32, euros: i64) -> String {
        let tax = Rates::of(year).unwrap().tax(i128::from(euros) * 100);
        Amount::from_minor(tax as i64).to_string()
    }

    /// Income and tax, calculated apart from this module with the published tables: at the limits
    /// of the labour credit, the general credit and the brackets, and above all of them.
    const TAXES: [(i32, [(i64, &str); 7]); 6] = [
        (
            2022,
            [
                (10_350, "478.75"),
                (22_356, "1574.75"),
                (21_317, "1422.89"),
                (36_649, "7358.73"),
                (69_398, "23384.93"),
                (109_346, "45500.09"),
                (200_000, "90373.82"),
            ],
        ),
        (
            2023,
            [
                (10_740, "12.27"),
                (23_201, "926.12"),
                (22_660, "854.90"),
                (37_691, "6713.40"),
                (73_031, "24218.98"),
                (115_295, "47891.02"),
                (200_000, "89820.00"),
            ],
        ),
        (
            2024,
            [
                (11_490, "0.00"),
                (24_820, "656.46"),
                (24_812, "655.49"),
                (39_957, "6882.18"),
                (75_518, "24701.83"),
                (124_934, "52379.92"),
                (200_000, "89537.59"),
            ],
        ),
        (
            2025,
            [
                (12_169, "310.96"),
                (26_288, "1128.42"),
                (28_406, "1839.20"),
                (43_071, "7767.25"),
                (76_817, "24750.56"),
                (129_078, "54022.08"),
                (200_000, "89128.47"),
            ],
        ),
        (
            2026,
            [
                (11_965, "166.52"),
                (25_845, "824.53"),
                (29_736, "2139.74"),
                (45_592, "8634.97"),
                (78_426, "25205.51"),
                (132_920, "55727.55"),
                (200_000, "88932.15"),
            ],
        ),
        (
            2027,
            [
                (12_438, "264.78"),
                (26_865, "1064.46"),
                (30_910, "2438.54"),
                (47_784, "9424.76"),
                (80_819, "26229.41"),
                (136_740, "57550.73"),
                (200_000, "88864.43"),
            ],
        ),
    ];

    #[test]
    fn tax_at_each_limit() {
        for (year, expected) in TAXES {
            for (income, wanted) in expected {
                assert_eq!(tax(year, income), wanted, "{year} {income}");
            }
        }
    }

    #[test]
    fn tax_never_falls() {
        for rates in &RATES {
            let mut before = 0;
            for euros in 0..150_000 {
                let tax = rates.tax(euros * 100);
                assert!(tax >= before, "{} {euros}", rates.year);
                before = tax;
            }
        }
    }

    #[test]
    fn finds_the_income_of_a_tax() {
        for rates in &RATES {
            for euros in [30_000, 38_441, 60_000, 76_000, 129_078, 400_000] {
                let tax = rates.tax(euros * 100);
                let income = rates.income(tax);
                assert_eq!(rates.tax(income), tax, "{} {euros}", rates.year);
                assert!((euros * 100 - income).abs() < 10, "{} {euros}", rates.year);
            }
        }
    }

    #[test]
    fn half_a_year_saves_half() {
        let rates = Rates::of(2024).unwrap();
        let year = rates.saving(amount("28800"), amount("18609.46"), 12);
        let half = rates.saving(amount("14400"), amount("9304.73"), 6);
        assert_eq!(year.divided(10_000), amount("1.54"));
        let difference = half.times(2).plus(year.negated()).minor();
        assert!(difference.abs() <= 1, "{half} {year}");
    }

    #[test]
    fn a_year_without_rates() {
        assert!(Rates::of(2021).is_none());
        assert!(Rates::of(2028).is_none());
    }
}
