//! How the household developed over all its years, separately for each currency.
//!
//! Nothing here has rules of its own, so it cannot disagree with the other pages: wealth and its
//! reasons come from [`crate::wealth`] as on the dashboard, and gross pay from
//! [`crate::deductions`]. The years of income, costs and repayments are in
//! [`crate::by_year`]. The totals follow from both:
//!
//! `earned - taxed - other deductions - spent = left`, the income less costs of all years.
//!
//! Only the saving of the 30% ruling is estimated, in [`crate::ruling`]. No other amount has it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::{IntoParams, ToSchema};

use crate::by_year::{ByYear, CurrencyByYear, by_year};
use crate::dashboard::entry_years;
use crate::date::Month;
use crate::db::Db;
use crate::deductions::{self, DeductionsColumns, Payments, SourceDeductions};
use crate::error::{ApiResult, ErrorBody};
use crate::extract::Query;
use crate::money::{Amount, Currency};
use crate::pay;
use crate::ruling::{self, Saving};
use crate::wealth::{self, History, WealthHistory};

/// The estimate is rounded to this amount, because it is not more exact.
const ESTIMATE_STEP: i64 = 100 * 100;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TrendsQuery {
    /// The current month of the device. The service does not decide what today is.
    month: Month,
}

/// All years with entries. Amounts of a year are totals, also of a year that is not over. Only
/// income, costs and repayments have averages too.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Trends {
    /// The year of the first entry, or the current year when there is none.
    first_year: i32,
    /// The current year, or the year of the latest entry if that is later.
    last_year: i32,
    /// For each currency with entries.
    totals: Vec<TrendsTotals>,
    /// For each currency with entries.
    wealth: Vec<WealthHistory>,
    /// The sources of the Deductions page. Largest first in each currency.
    pay: Vec<PayHistory>,
    /// By category, for each currency with income.
    income: Vec<CurrencyByYear>,
    /// Expenses minus refunds by category, for each currency with one of them.
    costs: Vec<CurrencyByYear>,
    /// By account, for each currency in which something was repaid.
    repayments: Vec<CurrencyByYear>,
}

/// One currency in all years.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrendsTotals {
    currency: Currency,
    /// Income, and what was deducted from it before it arrived.
    earned: Amount,
    /// The taxes of pay details. Not set when there are none.
    taxed: Option<Amount>,
    /// The other deductions of pay details. Set together with `taxed`.
    other_deducted: Option<Amount>,
    /// Expenses minus refunds.
    spent: Amount,
    /// Earned without taxes, other deductions and what was spent.
    left: Amount,
    /// Whether income without its pay details makes earned, taxed and saved too low.
    incomplete: bool,
    /// Estimate of the income tax that the Dutch 30% ruling saved, rounded to 100 euros. Not set
    /// when no pay details have a tax-free part, or when the rates of none of their years are known.
    saved: Option<Amount>,
    /// Years with a tax-free part that are not in `saved`, because their tax rates are not known.
    without_rates: Vec<i32>,
}

/// The payments of a source in each year.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayHistory {
    /// The category of its income.
    category_id: i64,
    currency: Currency,
    /// Without gaps from its first year to the current one, and later ones in which it was paid.
    years: Vec<PayYear>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayYear {
    year: i32,
    /// Whether any payment has pay details. Otherwise only `arrived` is known.
    has_details: bool,
    #[serde(flatten)]
    columns: DeductionsColumns,
    /// Taxes in percent of the gross amount, with one decimal. Not set without a gross amount
    /// above zero.
    #[schema(example = "30.0")]
    tax_share: Option<String>,
    /// All deductions in percent of the gross amount. Set together with `taxShare`.
    #[schema(example = "35.0")]
    deducted_share: Option<String>,
}

/// Wealth, growth, pay, income, costs and repayments over all years.
#[utoipa::path(
    get, path = "/trends", tag = "trends", params(TrendsQuery),
    responses((status = 200, body = Trends), (status = "default", body = ErrorBody))
)]
pub async fn get_trends(
    State(db): State<Db>,
    Query(query): Query<TrendsQuery>,
) -> ApiResult<axum::Json<Trends>> {
    // One transaction, so that all parts fit together while someone adds entries.
    let mut tx = db.reader().begin().await?;
    Ok(axum::Json(trends(&mut tx, &query.month).await?))
}

async fn trends(conn: &mut SqliteConnection, current: &Month) -> sqlx::Result<Trends> {
    let (first_year, last_year) = entry_years(conn, current.year()).await?;
    let histories = wealth::of_all_years(conn, current, last_year).await?;
    let payments = Payments::read(conn).await?;
    let sources: Vec<(i32, SourceDeductions)> = payments
        .years()
        .flat_map(|year| { payments.sources(year).into_iter() }.map(move |source| (year, source)))
        .collect();
    let mut rulings = rulings(&payments);
    let mut totals = vec![];
    let mut wealth = vec![];
    for history in histories {
        let ruling = rulings.remove(&history.wealth.currency);
        totals.push(currency_totals(
            &history,
            &sources,
            ruling.unwrap_or_default(),
        ));
        wealth.push(history.wealth);
    }
    let ByYear {
        income,
        costs,
        repayments,
    } = by_year(conn, current, last_year).await?;
    Ok(Trends {
        first_year,
        last_year,
        totals,
        wealth,
        pay: pay_histories(sources, current.year()),
        income,
        costs,
        repayments,
    })
}

fn currency_totals(
    history: &History,
    sources: &[(i32, SourceDeductions)],
    ruling: Ruling,
) -> TrendsTotals {
    let currency = history.wealth.currency;
    let mut deducted = DeductionsColumns::default();
    let (mut has_details, mut incomplete) = (false, false);
    for (_, source) in sources.iter().filter(|(_, s)| s.currency == currency) {
        deducted.tax = deducted.tax.plus(source.total.tax);
        deducted.deducted = deducted.deducted.plus(source.total.deducted);
        has_details |= source.has_details();
        incomplete |= !source.missing.is_empty();
    }
    let others = deducted.deducted.plus(deducted.tax.negated());
    let income = history.left.plus(history.spent);
    TrendsTotals {
        currency,
        earned: income.plus(deducted.deducted),
        taxed: has_details.then_some(deducted.tax),
        other_deducted: has_details.then_some(others),
        spent: history.spent,
        left: history.left,
        incomplete,
        saved: ruling
            .saved
            .map(|sum| sum.divided(ESTIMATE_STEP).times(ESTIMATE_STEP)),
        without_rates: ruling.without_rates.into_iter().collect(),
    }
}

/// What the 30% ruling saved in all years.
#[derive(Default)]
struct Ruling {
    saved: Option<Amount>,
    without_rates: BTreeSet<i32>,
}

/// The ruling is only for pay in euros. Each employer of each source is estimated on its own.
fn rulings(payments: &Payments) -> HashMap<Currency, Ruling> {
    let mut ruling = Ruling::default();
    for year in payments.years() {
        let mut employers = BTreeMap::<(i64, String), Vec<_>>::new();
        for ((currency, category), payslip) in payments.details(year) {
            if currency == Currency::Eur {
                let employer = (category, pay::key(&payslip.1.payer));
                employers.entry(employer).or_default().push(payslip);
            }
        }
        for payslips in employers.into_values() {
            match ruling::saving(year, payslips) {
                Saving::Nothing => {}
                Saving::NoRates => {
                    ruling.without_rates.insert(year);
                }
                Saving::Estimate(saved) => {
                    ruling.saved = Some(ruling.saved.unwrap_or_default().plus(saved));
                }
            }
        }
    }
    HashMap::from([(Currency::Eur, ruling)])
}

/// Sorts the totals of each year by their source.
fn pay_histories(sources: Vec<(i32, SourceDeductions)>, this_year: i32) -> Vec<PayHistory> {
    let mut found = BTreeMap::<(Option<usize>, i64), (Currency, BTreeMap<i32, PayYear>)>::new();
    for (year, source) in sources {
        let key = (deductions::place(source.currency), source.category_id);
        let (_, years) = found
            .entry(key)
            .or_insert_with(|| (source.currency, BTreeMap::new()));
        years.insert(year, pay_year(year, source.has_details(), source.total));
    }
    let mut all: Vec<_> = found
        .into_iter()
        .map(|((place, category_id), (currency, mut years))| {
            let arrived =
                { years.values() }.fold(Amount::ZERO, |sum, y| sum.plus(y.columns.arrived));
            let first = years.keys().next().copied().unwrap_or(this_year);
            for year in first..=this_year {
                years
                    .entry(year)
                    .or_insert_with(|| pay_year(year, false, DeductionsColumns::default()));
            }
            let history = PayHistory {
                category_id,
                currency,
                years: years.into_values().collect(),
            };
            ((place, std::cmp::Reverse(arrived)), history)
        })
        .collect();
    all.sort_by_key(|(order, _)| *order);
    all.into_iter().map(|(_, history)| history).collect()
}

fn pay_year(year: i32, has_details: bool, columns: DeductionsColumns) -> PayYear {
    PayYear {
        year,
        has_details,
        columns,
        tax_share: share(columns.tax, columns.gross),
        deducted_share: share(columns.deducted, columns.gross),
    }
}

/// A part of an amount in percent with one decimal, halves up.
fn share(part: Amount, whole: Amount) -> Option<String> {
    if !whole.is_positive() {
        return None;
    }
    let (part, whole) = (i128::from(part.minor()), i128::from(whole.minor()));
    let tenths = (part * 2000 + whole).div_euclid(whole * 2);
    let sign = if tenths < 0 { "-" } else { "" };
    let size = tenths.abs();
    Some(format!("{sign}{}.{}", size / 10, size % 10))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_round_halves_up() {
        let share = |part, whole| {
            let amount = |text| Amount::parse(text).unwrap();
            share(amount(part), amount(whole))
        };
        assert_eq!(share("18000", "60000").as_deref(), Some("30.0"));
        assert_eq!(share("1", "3").as_deref(), Some("33.3"));
        assert_eq!(share("2", "3").as_deref(), Some("66.7"));
        assert_eq!(share("0.05", "100").as_deref(), Some("0.1"));
        assert_eq!(share("-300", "60000").as_deref(), Some("-0.5"));
        assert_eq!(share("-0.01", "60000").as_deref(), Some("0.0"));
        assert_eq!(share("0", "60000").as_deref(), Some("0.0"));
        assert_eq!(share("100", "0"), None);
        assert_eq!(share("100", "-5"), None);
    }
}
