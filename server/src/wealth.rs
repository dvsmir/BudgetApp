//! What the household owns minus what it owes, month by month, and why it changed.
//!
//! One query reads every line of all accounts from the view `ledger_lines`, which has the
//! calculated interest of repayments too. Each amount goes into exactly one field of [`Flows`],
//! so for each account and period `end = start + all fields`. The wealth of a currency is the sum
//! of its accounts, so it cannot disagree with them.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use serde::Serialize;
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::accounts::AccountType;
use crate::date::Month;
use crate::money::{Amount, Currency};

/// The wealth of one currency in a year.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Wealth {
    currency: Currency,
    /// January to December.
    months: Vec<WealthMonth>,
    total: WealthPeriod,
    /// The on-budget accounts together, and then the tracking accounts by name. Only those with
    /// entries in the year or a balance other than zero at its start.
    accounts: Vec<WealthAccount>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WealthMonth {
    month: Month,
    /// False for a month after the current one, unless it or a later month has an entry in any
    /// account. Such a month has no amounts.
    started: bool,
    #[serde(flatten)]
    period: WealthPeriod,
}

/// The wealth in a month or in the year. `change` is the sum of the reasons.
#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WealthPeriod {
    change: Amount,
    /// Income minus expenses, with refunds.
    income_less_costs: Amount,
    /// Dividends, and interest above zero.
    gains: Amount,
    /// Interest below zero, with the calculated interest of repayments.
    debt_interest: Amount,
    /// Transfers between accounts of different currencies.
    exchanged: Amount,
    /// The other transfers: money that left in one period and arrives in another.
    on_its_way: Amount,
    /// All accounts of the currency together.
    #[serde(flatten)]
    sum: AccountPeriod,
}

/// An account in a year.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WealthAccount {
    /// Not set for the on-budget accounts together.
    account_id: Option<i64>,
    /// January to December.
    months: Vec<AccountPeriod>,
    total: AccountPeriod,
}

/// Accounts in a month or in the year. `end` is `start` and all other amounts together.
#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccountPeriod {
    /// Whether there are entries in the period or a balance other than zero at its start.
    in_use: bool,
    start: Amount,
    /// Transfers, and for on-budget accounts income, expenses and refunds.
    moved: Amount,
    /// Value updates by reason. Interest has the calculated interest of repayments too.
    interest: Amount,
    dividend: Amount,
    /// Value updates with the reason costs.
    fees: Amount,
    market: Amount,
    /// Opening balances.
    opened: Amount,
    end: Amount,
}

/// What changed one or more accounts in a period.
#[derive(Clone, Copy, Default)]
struct Flows {
    earned: Amount,
    transfers: Amount,
    interest_above: Amount,
    interest_below: Amount,
    dividend: Amount,
    fees: Amount,
    market: Amount,
    opened: Amount,
    /// Lines with an amount other than zero.
    lines: i64,
}

impl Flows {
    /// Puts lines into the only field they belong to. `above` says whether each is above zero.
    fn add(&mut self, kind: &str, reason: Option<&str>, above: bool, amount: Amount, lines: i64) {
        let field = match (kind, reason) {
            ("income" | "expense" | "refund", _) => &mut self.earned,
            ("transfer", _) => &mut self.transfers,
            ("opening", _) => &mut self.opened,
            (_, Some("interest")) if above => &mut self.interest_above,
            (_, Some("interest")) => &mut self.interest_below,
            (_, Some("dividend")) => &mut self.dividend,
            (_, Some("costs")) => &mut self.fees,
            _ => &mut self.market,
        };
        *field = field.plus(amount);
        self.lines += lines;
    }

    fn plus(self, other: Self) -> Self {
        Self {
            earned: self.earned.plus(other.earned),
            transfers: self.transfers.plus(other.transfers),
            interest_above: self.interest_above.plus(other.interest_above),
            interest_below: self.interest_below.plus(other.interest_below),
            dividend: self.dividend.plus(other.dividend),
            fees: self.fees.plus(other.fees),
            market: self.market.plus(other.market),
            opened: self.opened.plus(other.opened),
            lines: self.lines + other.lines,
        }
    }

    fn sum(all: &[Self]) -> Self {
        all.iter().fold(Self::default(), |sum, f| sum.plus(*f))
    }

    fn change(self) -> Amount {
        [
            self.transfers,
            self.interest_above,
            self.interest_below,
            self.dividend,
            self.fees,
            self.market,
            self.opened,
        ]
        .into_iter()
        .fold(self.earned, Amount::plus)
    }
}

/// One or more accounts in the year.
#[derive(Clone, Copy, Default)]
struct Year {
    start: Amount,
    months: [Flows; 12],
    /// Whether one of the accounts has a balance other than zero before a month.
    held: [bool; 12],
}

impl Year {
    fn plus(mut self, other: &Self) -> Self {
        self.start = self.start.plus(other.start);
        for index in 0..12 {
            self.months[index] = self.months[index].plus(other.months[index]);
            self.held[index] |= other.held[index];
        }
        self
    }

    /// The balance before a month from 0 to 11, or at the end of the year for 12.
    fn before(&self, month: usize) -> Amount {
        self.start.plus(Flows::sum(&self.months[..month]).change())
    }

    fn period(&self, months: Range<usize>) -> AccountPeriod {
        let flows = Flows::sum(&self.months[months.clone()]);
        AccountPeriod {
            in_use: flows.lines > 0 || self.held[months.start],
            start: self.before(months.start),
            moved: flows.earned.plus(flows.transfers),
            interest: flows.interest_above.plus(flows.interest_below),
            dividend: flows.dividend,
            fees: flows.fees,
            market: flows.market,
            opened: flows.opened,
            end: self.before(months.end),
        }
    }

    fn account(&self, account_id: Option<i64>) -> WealthAccount {
        WealthAccount {
            account_id,
            months: (0..12).map(|m| self.period(m..m + 1)).collect(),
            total: self.period(0..12),
        }
    }
}

struct Account {
    id: i64,
    currency: Currency,
    kind: AccountType,
    archived: bool,
    year: Year,
    /// The balance with all entries, also those after the year.
    balance: Amount,
}

/// All accounts by name, with everything that changed them.
pub struct Accounts(Vec<Account>);

/// The balances now, whatever year is shown.
pub struct Balances {
    pub funds: Amount,
    pub debts: Amount,
    pub assets: Amount,
}

#[derive(sqlx::FromRow)]
struct Line {
    account_id: i64,
    /// 0 before the year, 1 to 12 for its months, and 13 after it.
    period: i64,
    kind: String,
    reason: Option<String>,
    above: bool,
    amount: Amount,
    lines: i64,
}

impl Accounts {
    /// Reads all lines, for the year from `from` to before `to`.
    pub async fn read(conn: &mut SqliteConnection, from: &str, to: &str) -> sqlx::Result<Self> {
        let found: Vec<(i64, Currency, AccountType, bool)> = sqlx::query_as(
            "SELECT id, currency, type, archived FROM accounts ORDER BY name_key, id",
        )
        .fetch_all(&mut *conn)
        .await?;
        let mut accounts: Vec<Account> = found
            .into_iter()
            .map(|(id, currency, kind, archived)| Account {
                id,
                currency,
                kind,
                archived,
                year: Year::default(),
                balance: Amount::ZERO,
            })
            .collect();
        let places: HashMap<i64, usize> = accounts
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id, i))
            .collect();
        let lines: Vec<Line> = sqlx::query_as(
            "SELECT account_id,
                CASE WHEN date < ?1 THEN 0 WHEN date >= ?2 THEN 13
                    ELSE CAST(substr(date, 6, 2) AS INTEGER) END AS period,
                kind, reason, amount > 0 AS above,
                sum(amount) AS amount, count(*) FILTER (WHERE amount <> 0) AS lines
             FROM ledger_lines GROUP BY 1, 2, 3, 4, 5",
        )
        .bind(from)
        .bind(to)
        .fetch_all(conn)
        .await?;
        for line in lines {
            let account = &mut accounts[places[&line.account_id]];
            account.balance = account.balance.plus(line.amount);
            match line.period {
                0 => account.year.start = account.year.start.plus(line.amount),
                13 => {}
                month => {
                    let flows = &mut account.year.months[month as usize - 1];
                    let reason = line.reason.as_deref();
                    flows.add(&line.kind, reason, line.above, line.amount, line.lines);
                }
            }
        }
        for account in &mut accounts {
            let year = account.year;
            account.year.held = std::array::from_fn(|m| year.before(m) != Amount::ZERO);
        }
        Ok(Self(accounts))
    }

    /// Whether an account is below zero at the start or the end of a month from 0 to 11.
    pub fn is_debt(&self, account: i64, month: usize) -> bool {
        self.0.iter().any(|a| {
            a.id == account
                && (a.year.before(month).is_negative() || a.year.before(month + 1).is_negative())
        })
    }

    /// `None` when the currency has only archived accounts without money.
    pub fn balances(&self, currency: Currency) -> Option<Balances> {
        let mine = || self.0.iter().filter(move |a| a.currency == currency);
        if !mine().any(|a| !a.archived || a.balance != Amount::ZERO) {
            return None;
        }
        let sum = |wanted: fn(&Account) -> bool| {
            mine()
                .filter(|a| wanted(a))
                .fold(Amount::ZERO, |sum, a| sum.plus(a.balance))
        };
        Some(Balances {
            funds: sum(|a| a.kind == AccountType::OnBudget),
            debts: sum(|a| a.kind == AccountType::Tracking && a.balance.is_negative()),
            assets: sum(|a| a.kind == AccountType::Tracking && a.balance.is_positive()),
        })
    }

    /// The wealth of a currency in the year, or `None` when no account is in use in it.
    /// `exchanged` has its transfers from and to other currencies by month.
    fn wealth(
        &self,
        currency: Currency,
        year: i32,
        started: &[bool],
        exchanged: [Amount; 12],
    ) -> Option<Wealth> {
        let (on_budget, tracking): (Vec<&Account>, Vec<&Account>) = self
            .0
            .iter()
            .filter(|a| a.currency == currency)
            .partition(|a| a.kind == AccountType::OnBudget);
        let together =
            |all: &[&Account]| all.iter().fold(Year::default(), |sum, a| sum.plus(&a.year));
        let funds = together(&on_budget);
        let all = funds.plus(&together(&tracking));
        let period = |months: Range<usize>| {
            let flows = Flows::sum(&all.months[months.clone()]);
            let exchanged = exchanged[months.clone()]
                .iter()
                .fold(Amount::ZERO, |sum, e| sum.plus(*e));
            WealthPeriod {
                change: flows.change(),
                income_less_costs: flows.earned,
                gains: flows.interest_above.plus(flows.dividend),
                debt_interest: flows.interest_below,
                exchanged,
                on_its_way: flows.transfers.plus(exchanged.negated()),
                sum: all.period(months),
            }
        };
        let total = period(0..12);
        if !total.sum.in_use {
            return None;
        }
        let accounts = std::iter::once(funds.account(None))
            .chain(tracking.iter().map(|a| a.year.account(Some(a.id))))
            .filter(|a| a.total.in_use)
            .collect();
        Some(Wealth {
            currency,
            months: (0..12)
                .map(|index| WealthMonth {
                    month: Month::of(year, index as u32 + 1).expect("a month of the year"),
                    started: started[index],
                    period: period(index..index + 1),
                })
                .collect(),
            total,
            accounts,
        })
    }
}

/// The transfers of each currency and month from and to other currencies, for dates from `from`
/// to before `to`.
async fn exchanged(
    conn: &mut SqliteConnection,
    (from, to): (&str, &str),
) -> sqlx::Result<Vec<(Currency, Month, Amount)>> {
    sqlx::query_as(
        "SELECT a.currency, substr(t.date, 1, 7), sum(l.amount)
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         JOIN transaction_lines l ON l.transaction_id = t.id AND l.kind = 'transfer'
         JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
         JOIN transactions ot ON ot.id = o.transaction_id
         JOIN accounts b ON b.id = ot.account_id AND b.currency <> a.currency
         WHERE t.date >= ?1 AND t.date < ?2
         GROUP BY 1, 2",
    )
    .bind(from)
    .bind(to)
    .fetch_all(conn)
    .await
}

/// The wealth of each currency in use in the year from `from` to before `to`.
pub async fn of_year(
    conn: &mut SqliteConnection,
    accounts: &Accounts,
    year: i32,
    (from, to): (&str, &str),
    started: &[bool],
) -> sqlx::Result<Vec<Wealth>> {
    let found = exchanged(conn, (from, to)).await?;
    let mut exchanged: HashMap<Currency, [Amount; 12]> = HashMap::new();
    for (currency, month, amount) in found {
        exchanged.entry(currency).or_default()[month.number() as usize - 1] = amount;
    }
    Ok(Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let exchanged = exchanged.get(&currency).copied().unwrap_or_default();
            accounts.wealth(currency, year, started, exchanged)
        })
        .collect())
}

/// The wealth of one currency since its first entry.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WealthHistory {
    pub currency: Currency,
    /// From the month of the first entry to the last month that has started.
    months: Vec<MonthEnd>,
    /// From the year of the first entry to the current one, or that of the latest entry.
    years: Vec<Growth>,
}

/// The balances at the end of a month.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MonthEnd {
    month: Month,
    /// All on-budget accounts.
    funds: Amount,
    /// Tracking accounts above zero.
    assets: Amount,
    /// Tracking accounts below zero.
    debts: Amount,
    /// Funds, assets and debts together.
    wealth: Amount,
}

/// Why the wealth of a year changed. `end` is `start`, `growth` and `opened` together.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    year: i32,
    start: Amount,
    /// The seven reasons below together: the change without opened accounts.
    growth: Amount,
    /// Income minus expenses, with refunds.
    income_less_costs: Amount,
    /// Dividends, and interest above zero.
    gains: Amount,
    /// Interest below zero, with the calculated interest of repayments.
    debt_interest: Amount,
    /// Value updates with the reason costs.
    fees: Amount,
    market: Amount,
    /// Transfers between accounts of different currencies.
    exchanged: Amount,
    /// The other transfers: money that left in one year and arrives in another.
    on_its_way: Amount,
    /// Opening balances.
    opened: Amount,
    end: Amount,
}

/// The wealth of one currency in all years, with what it earned and spent in them.
pub struct History {
    pub wealth: WealthHistory,
    /// Income minus expenses, with refunds.
    pub left: Amount,
    /// Expenses minus refunds.
    pub spent: Amount,
}

/// The lines of an account in a month, of one kind and reason.
#[derive(sqlx::FromRow)]
struct MonthLine {
    account_id: i64,
    currency: Currency,
    #[sqlx(rename = "type")]
    account_type: AccountType,
    month: Month,
    kind: String,
    reason: Option<String>,
    above: bool,
    amount: Amount,
    lines: i64,
}

/// The wealth of each currency with entries, for all years until `last_year`.
pub async fn of_all_years(
    conn: &mut SqliteConnection,
    current: &Month,
    last_year: i32,
) -> sqlx::Result<Vec<History>> {
    let lines: Vec<MonthLine> = sqlx::query_as(
        "SELECT l.*, a.currency, a.type FROM (
            SELECT account_id, substr(date, 1, 7) AS month, kind, reason, amount > 0 AS above,
                sum(amount) AS amount, count(*) FILTER (WHERE amount <> 0) AS lines
            FROM ledger_lines GROUP BY 1, 2, 3, 4, 5
         ) l JOIN accounts a ON a.id = l.account_id
         ORDER BY l.month",
    )
    .fetch_all(&mut *conn)
    .await?;
    let exchanged = exchanged(conn, ("", "9999-99")).await?;
    // The latest entry of any account says until when months have started, as on the dashboard.
    let latest = lines.last().map_or(current, |line| &line.month);
    let until = latest.max(current);
    Ok(Currency::ALL
        .into_iter()
        .filter_map(|currency| {
            let mine: Vec<&MonthLine> = lines.iter().filter(|l| l.currency == currency).collect();
            let of = |year| {
                exchanged
                    .iter()
                    .filter(|(c, month, _)| *c == currency && month.year() == year)
                    .fold(Amount::ZERO, |sum, (.., amount)| sum.plus(*amount))
            };
            history(currency, &mine, of, until, last_year)
        })
        .collect())
}

/// `lines` are sorted by month. `exchanged` has the transfers of a year from and to other
/// currencies.
fn history(
    currency: Currency,
    lines: &[&MonthLine],
    exchanged: impl Fn(i32) -> Amount,
    until: &Month,
    last_year: i32,
) -> Option<History> {
    let first = lines.first()?.month.clone();
    let first_year = first.year();
    let mut flows = BTreeMap::<i32, Flows>::new();
    let mut spent = Amount::ZERO;
    let mut balances = HashMap::<i64, (AccountType, Amount)>::new();
    let mut months = vec![];
    let mut rest = lines;
    let mut next = Some(first);
    while let Some(month) = next.filter(|month| month <= until) {
        let count = rest.partition_point(|line| line.month <= month);
        let (now, later) = rest.split_at(count);
        rest = later;
        let year = flows.entry(month.year()).or_default();
        for line in now {
            let reason = line.reason.as_deref();
            year.add(&line.kind, reason, line.above, line.amount, line.lines);
            if matches!(line.kind.as_str(), "expense" | "refund") {
                spent = spent.plus(line.amount.negated());
            }
            let zero = (line.account_type, Amount::ZERO);
            let (_, balance) = balances.entry(line.account_id).or_insert(zero);
            *balance = balance.plus(line.amount);
        }
        next = month.next();
        months.push(month_end(month, balances.values()));
    }

    let mut start = Amount::ZERO;
    let mut left = Amount::ZERO;
    let years = (first_year..=last_year)
        .map(|year| {
            let flows = flows.get(&year).copied().unwrap_or_default();
            let exchanged = exchanged(year);
            let growth = Growth {
                year,
                start,
                growth: flows.change().plus(flows.opened.negated()),
                income_less_costs: flows.earned,
                gains: flows.interest_above.plus(flows.dividend),
                debt_interest: flows.interest_below,
                fees: flows.fees,
                market: flows.market,
                exchanged,
                on_its_way: flows.transfers.plus(exchanged.negated()),
                opened: flows.opened,
                end: start.plus(flows.change()),
            };
            start = growth.end;
            left = left.plus(flows.earned);
            growth
        })
        .collect();
    Some(History {
        wealth: WealthHistory {
            currency,
            months,
            years,
        },
        left,
        spent,
    })
}

fn month_end<'a>(
    month: Month,
    balances: impl Iterator<Item = &'a (AccountType, Amount)>,
) -> MonthEnd {
    let (mut funds, mut assets, mut debts) = (Amount::ZERO, Amount::ZERO, Amount::ZERO);
    for (kind, balance) in balances {
        let sum = match kind {
            AccountType::OnBudget => &mut funds,
            AccountType::Tracking if balance.is_negative() => &mut debts,
            AccountType::Tracking => &mut assets,
        };
        *sum = sum.plus(*balance);
    }
    MonthEnd {
        month,
        funds,
        assets,
        debts,
        wealth: funds.plus(assets).plus(debts),
    }
}

/// How much the wealth of each currency changed in a month and in its year.
pub async fn changes(
    conn: &mut SqliteConnection,
    month: &Month,
) -> sqlx::Result<HashMap<Currency, (Amount, Amount)>> {
    let found: Vec<(Currency, Amount, Amount)> = sqlx::query_as(
        "SELECT a.currency,
            coalesce(sum(l.amount) FILTER (WHERE substr(l.date, 1, 7) = ?2), 0), sum(l.amount)
         FROM ledger_lines l JOIN accounts a ON a.id = l.account_id
         WHERE l.date BETWEEN ?1 || '-01-01' AND ?1 || '-12-31'
         GROUP BY a.currency",
    )
    .bind(format!("{:04}", month.year()))
    .bind(month)
    .fetch_all(conn)
    .await?;
    Ok(found.into_iter().map(|(c, m, y)| (c, (m, y))).collect())
}
