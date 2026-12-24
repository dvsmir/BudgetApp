//! A payslip layout in which each row of amounts is one text of a fixed width.
//!
//! ```text
//! description                                 this period  table  spec.rate  year to date  retroactive
//! Salary                                          5000,00  5000,00             15000,00
//! Correction 30%                                  1500,00- 1500,00-             4500,00-
//!                                 payments        3500,00  3500,00
//! Wage tax                                        1000,00                       3000,00
//!                               deductions        1000,00
//! Worked days                                       22,00
//! ...
//!                                      net        2500,00
//! NL00BANK0123456789 NAME                         2500,00
//! ```
//!
//! Columns are found by counting characters, because a row can have an amount for the year to
//! date and none for this period.

use std::sync::LazyLock;

use regex::Regex;

use super::{Payslip, SlipLine};
use crate::date::Day;
use crate::money::{Amount, Currency};

/// The character at which the amounts of a column end, counted from 0. A minus follows it.
const THIS_PERIOD: usize = 54;
const RETROACTIVE: usize = 98;
/// Taxable by table, taxable at the special rate, and the year to date.
const OTHERS: [usize; 3] = [65, 76, 87];

/// A payment that repeats what all retroactive amounts together are, so that this period has it too.
const RETROACTIVE_NET: &str = "net res retroactive";

const WRONG_LAYOUT: &str = "The layout of this payslip is not supported.";

/// The row below the heading "period description": the customer, employee, period, a letter or
/// digit, the run, sometimes the department, and the period in words.
static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    let row =
        r"^\s*\d+\s+(\d+)\s+(\d+)\s+\S+\s+(\d+)\s+(?:\d+\s+)?(\p{L}[\p{L} ]*?)\s+(\d{4})(?:\s|$)";
    Regex::new(row).expect("the pattern is valid")
});
/// The row below the heading "name employer": the name and the processing date.
static EMPLOYER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(\S.*?)\s+(\d{2})-(\d{2})-(\d{4})(?:\s|$)").expect("the pattern is valid")
});

/// Reads the rows of a payslip. None when it has another layout.
pub fn read(rows: &[String]) -> Option<Result<Payslip, String>> {
    let compact: Vec<String> = rows
        .iter()
        .map(|row| row.split_whitespace().collect())
        .collect();
    let is_table = compact
        .iter()
        .any(|r| r.starts_with("payment") && r.contains("deductions") && r.contains("days"));
    let below = |parts: &[&str]| {
        let found = compact
            .iter()
            .position(|r| parts.iter().all(|p| r.contains(p)))?;
        Some(&rows[found + 1..])
    };
    let table = below(&["thisperiod", "yeartodate"])?;
    if !is_table || !compact.iter().any(|r| r.contains("retroactive")) {
        return None;
    }
    // The first row below a heading that has the form of its values.
    let period = below(&["perioddescription"])?
        .iter()
        .take(4)
        .find_map(|r| PERIOD.captures(r))?;
    let employer = below(&["nameemployer", "processingdate"])?
        .iter()
        .take(2)
        .find_map(|r| EMPLOYER.captures(r))?;
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let date = Day::parse(&format!(
        "{}-{}-{}",
        &employer[4], &employer[3], &employer[2]
    ))?;
    Some(lines(table).map(|lines| Payslip {
        employer: words(&employer[1]),
        employee: period[1].to_owned(),
        period: format!("{} {}", words(&period[4]), &period[5]),
        run: format!("{}/{}", &period[2], &period[3]),
        date,
        currency: Currency::Eur,
        lines,
    }))
}

/// Reads the payments and deductions, and compares them with every total on the payslip.
fn lines(table: &[String]) -> Result<Vec<SlipLine>, String> {
    let mut rows = table.iter();
    let mut found: Vec<SlipLine> = vec![];
    let mut retroactive = Amount::ZERO;
    for (total, deduction) in [("payments", false), ("deductions", true)] {
        let mut sums = [Amount::ZERO; 2];
        loop {
            let row = Row::parse(rows.next().ok_or(WRONG_LAYOUT)?)?;
            if row.description == total {
                compare(total, sums, &row)?;
                retroactive = retroactive.plus(if deduction {
                    sums[1].negated()
                } else {
                    sums[1]
                });
                break;
            }
            for (sum, (amount, mark)) in sums
                .iter_mut()
                .zip([(row.this_period, ""), (row.retroactive, super::RETROACTIVE)])
            {
                if amount == Amount::ZERO {
                    continue;
                }
                if row.description.is_empty() {
                    return Err(WRONG_LAYOUT.into());
                }
                *sum = sum.plus(amount);
                found.push(SlipLine {
                    description: format!("{}{mark}", row.description),
                    amount,
                    deduction,
                });
            }
        }
    }
    // The retroactive amounts are lines already. Any other amount in this row is left to the
    // comparison with what was paid.
    found.retain(|line| {
        let repeats = line.description.to_lowercase() == RETROACTIVE_NET
            && !line.deduction
            && line.amount == retroactive;
        !repeats
    });
    // Everything until the net amount only informs, such as worked days and taxable wages.
    if !rows.any(|row| Row::parse(row).is_ok_and(|r| r.description == "net")) {
        return Err(WRONG_LAYOUT.into());
    }
    let paid: Vec<Amount> = rows
        .filter_map(|row| Row::parse(row).ok())
        .map(|row| row.this_period)
        .filter(|amount| *amount != Amount::ZERO)
        .collect();
    if paid.is_empty() {
        return Err(WRONG_LAYOUT.into());
    }
    let paid = paid.into_iter().fold(Amount::ZERO, Amount::plus);
    let net = found.iter().fold(Amount::ZERO, |sum, line| {
        sum.plus(if line.deduction {
            line.amount.negated()
        } else {
            line.amount
        })
    });
    if net != paid {
        return Err(format!(
            "The lines of this payslip add up to {net} EUR, but {paid} EUR was paid."
        ));
    }
    Ok(found)
}

fn compare(what: &str, sums: [Amount; 2], total: &Row) -> Result<(), String> {
    for (sum, printed, which) in [
        (sums[0], total.this_period, ""),
        (sums[1], total.retroactive, "retroactive "),
    ] {
        if sum != printed {
            return Err(format!(
                "The {which}{what} that were read add up to {sum} EUR, but the payslip says \
                 {printed} EUR."
            ));
        }
    }
    Ok(())
}

/// A row of the table. An amount that is not there is zero.
struct Row {
    description: String,
    this_period: Amount,
    retroactive: Amount,
}

impl Row {
    fn parse(text: &str) -> Result<Self, &'static str> {
        let characters: Vec<char> = text.chars().collect();
        let mut row = Self {
            description: String::new(),
            this_period: Amount::ZERO,
            retroactive: Amount::ZERO,
        };
        let mut description_ends = None;
        for (start, end, amount) in amounts(&characters)? {
            description_ends.get_or_insert(start);
            match end {
                THIS_PERIOD => row.this_period = amount,
                RETROACTIVE => row.retroactive = amount,
                other if OTHERS.contains(&other) => {}
                _ => return Err(WRONG_LAYOUT),
            }
        }
        let ends = description_ends.unwrap_or(characters.len());
        let description: String = characters[..ends].iter().collect();
        row.description = description.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(row)
    }
}

/// The amounts of a row, such as `1234,56` or `1234,56-`, with the characters at which their
/// digits start and end. A percentage is not an amount.
fn amounts(row: &[char]) -> Result<Vec<(usize, usize, Amount)>, &'static str> {
    let digit = |at: usize| row.get(at).is_some_and(char::is_ascii_digit);
    let mut found = vec![];
    let mut at = 0;
    while at < row.len() {
        if !digit(at) {
            at += 1;
            continue;
        }
        let start = at;
        while digit(at) {
            at += 1;
        }
        if row.get(at) != Some(&',') || !digit(at + 1) || !digit(at + 2) || digit(at + 3) {
            continue;
        }
        let end = at + 2;
        at = end + 1;
        let next = row.get(at).copied().unwrap_or(' ');
        if next == '%' {
            continue;
        }
        // Something else around it, such as a separator of thousands, is not this layout.
        let before = start.checked_sub(1).map_or(' ', |before| row[before]);
        if before != ' ' || !(next == '-' || next == ' ') {
            return Err(WRONG_LAYOUT);
        }
        let digits: String = row[start..=end].iter().collect();
        let amount = Amount::parse(&digits.replace(',', ".")).map_err(|_| WRONG_LAYOUT)?;
        let amount = if next == '-' {
            amount.negated()
        } else {
            amount
        };
        found.push((start, end, amount));
    }
    Ok(found)
}
