//! Many random operations, compared with a simple model of what must come out.

use std::collections::HashMap;

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};

use crate::budget::view;
use crate::support::{App, id};

const CURRENCIES: [&str; 3] = ["EUR", "USD", "RUB"];
const COLUMNS: [&str; 8] = [
    "start", "moved", "interest", "dividend", "fees", "market", "opened", "end",
];
const REASONS: [&str; 8] = [
    "incomeLessCosts",
    "gains",
    "debtInterest",
    "fees",
    "market",
    "exchanged",
    "opened",
    "onItsWay",
];
/// Budgeting starts in June 2026.
const FIRST: u32 = 6;

/// What a record must add to balances, income, spending and the budget, in hundredths.
#[derive(Clone, Default)]
struct Effect {
    balances: Vec<(usize, i64)>,
    /// Payments from on-budget to tracking accounts: the account, the date and the amount.
    paid: Vec<(usize, String, i64)>,
    currency: usize,
    income: i64,
    spending: i64,
    /// Changes of on-budget money without a category, or from before the budget, by currency.
    loose: Vec<(usize, i64)>,
    /// Changes of a category's money, by category, currency and month.
    used: Vec<(Place, i64)>,
}

/// Index of an expense category, index of a currency, and month of 2026.
type Place = (usize, usize, u32);

struct Saved {
    path: String,
    version: i64,
    effect: Effect,
}

struct Model {
    app: App,
    random: StdRng,
    /// Two on-budget accounts and then one tracking account per currency.
    accounts: Vec<i64>,
    /// The sums of the entries, without calculated interest.
    balances: Vec<i64>,
    /// Interest percentages in hundredths by date, of accounts with regular repayments.
    percentages: HashMap<usize, Vec<(String, i64)>>,
    saved: Vec<Saved>,
    /// Food, Pets and "To sort", which MT940 rows choose when they are not sorted otherwise.
    expense: [i64; 3],
    /// The bank account number of each account.
    numbers: Vec<String>,
    /// On-budget opening balances by currency.
    opened: [i64; 3],
    assigned: HashMap<Place, i64>,
    pays: Vec<Pay>,
}

/// Pay details as they were saved. Their transactions change or disappear later.
struct Pay {
    id: i64,
    currency: usize,
    gross: i64,
    net: i64,
    transactions: Vec<i64>,
}

/// A test for each seed, so that they run at the same time.
macro_rules! random_operations_keep_the_books_right {
    ($($name:ident: $seed:literal),*) => {
        $(#[tokio::test]
        async fn $name() {
            run($seed).await;
        })*
    };
}
random_operations_keep_the_books_right!(books_0: 0, books_1: 1, books_2: 2, books_3: 3);

async fn run(seed: u64) {
    let mut m = Model {
        app: App::new().await,
        random: StdRng::seed_from_u64(seed),
        accounts: vec![],
        balances: vec![],
        percentages: HashMap::new(),
        saved: vec![],
        expense: [0; 3],
        numbers: vec![],
        opened: [0; 3],
        assigned: HashMap::new(),
        pays: vec![],
    };
    for (index, currency) in CURRENCIES.into_iter().enumerate() {
        for kind in ["onBudget", "onBudget", "tracking"] {
            let opening = m.random.random_range(-100_000..1_000_000);
            let name = format!("Account {}", m.accounts.len());
            let account = m.app.account(&name, currency, kind, &text(opening)).await;
            let number = format!("70{}", m.accounts.len());
            let path = format!("/accounts/{account}?version=1");
            // The loans in euros and rubles have regular repayments.
            let repayments = kind == "tracking" && index != 1;
            let body = json!({ "bankNumber": number, "repayments": repayments });
            m.app.ok("PATCH", &path, body).await;
            m.accounts.push(account);
            m.numbers.push(number);
            m.balances.push(opening);
            if kind == "onBudget" {
                m.opened[index] += opening;
            }
        }
    }
    let income = [
        m.app.category("income", "Salary").await,
        m.app.category("income", "Rent").await,
    ];
    m.expense = [
        m.app.category("expense", "Food").await,
        m.app.category("expense", "Pets").await,
        m.app.category("expense", "To sort").await,
    ];
    m.app.category("income", "To sort").await;
    // Statements of on-budget accounts sort the shops of "Pets" by this keyword.
    let path = format!("/categories/{}?version=1", m.expense[1]);
    m.app
        .ok("PATCH", &path, json!({ "keywords": ["PETSHOP"] }))
        .await;
    let tags = [m.app.tag("Trip").await, m.app.tag("House").await];

    let start = json!({ "month": month(FIRST), "expected": null });
    m.app.ok("PUT", "/budget/first-month", start).await;

    for step in 0..200 {
        match m.random.random_range(0..24) {
            21..=23 => m.pay().await,
            20 => m.change_percentages().await,
            0..=1 => m.delete().await,
            14..=15 => m.import(step).await,
            16..=17 => m.mt940(step).await,
            2 => m.state_value().await,
            18 => m.value_change().await,
            19 => m.edit_value_change().await,
            3..=5 => m.transfer().await,
            6..=8 => m.transaction(income, tags).await,
            9..=10 => m.assign().await,
            11..=12 => m.move_money().await,
            _ => m.copy().await,
        }
        if step % 10 == 9 {
            m.compare().await;
        }
    }
    m.compare_with_plans(income).await;
}

impl Model {
    fn date(&mut self) -> String {
        let month = self.random.random_range(1..=12);
        let day = self.random.random_range(1..=28);
        format!("2026-{month:02}-{day:02}")
    }

    async fn delete(&mut self) {
        if self.saved.is_empty() {
            return;
        }
        let index = self.random.random_range(0..self.saved.len());
        let record = self.saved.remove(index);
        let path = format!("{}?version={}", record.path, record.version);
        self.app.ok("DELETE", &path, Value::Null).await;
        self.apply(&record.effect, -1);
        if record.path.starts_with("/imports") {
            self.compare().await;
        }
    }

    async fn state_value(&mut self) {
        let account = self.random.random_range(0..3) * 3 + 2;
        let value = self.random.random_range(0..2_000_000);
        let path = format!("/accounts/{}/value-updates", self.accounts[account]);
        // After all other entries, so that the value becomes the balance.
        let body = json!({ "date": "2027-01-01", "value": text(value) });
        self.app.post(&path, body).await;
        // The interest that is calculated until then is not part of the entries.
        self.balances[account] = value + self.interest(account, "2027-01-01");
    }

    /// The interest that the account's percentages give for its payments until a date.
    fn interest(&self, account: usize, until: &str) -> i64 {
        let Some(list) = self.percentages.get(&account) else {
            return 0;
        };
        let paid = self.saved.iter().flat_map(|s| &s.effect.paid);
        paid.filter(|(to, date, _)| *to == account && date.as_str() <= until)
            .map(|(_, date, amount)| {
                let valid = list.iter().rev().find(|(from, _)| from <= date);
                let part = valid.map_or(0, |(_, hundredths)| *hundredths);
                (amount * part + 5_000) / 10_000
            })
            .sum()
    }

    /// The balance of an account with everything that counts.
    fn balance(&self, account: usize) -> i64 {
        self.balances[account] - self.interest(account, "9999-12-31")
    }

    /// Replaces the percentages of the loan in euros or rubles.
    async fn change_percentages(&mut self) {
        let account = [2, 8][self.random.random_range(0..2)];
        let mut list: Vec<(String, i64)> = vec![];
        for _ in 0..self.random.random_range(0..4) {
            let from = self.date();
            if list.iter().all(|(date, _)| *date != from) {
                list.push((from, self.random.random_range(0..=10_000)));
            }
        }
        let interest: Vec<Value> = list
            .iter()
            .map(|(from, hundredths)| json!({ "from": from, "percent": text(*hundredths) }))
            .collect();
        let id = self.accounts[account];
        let version = &self.app.find_account(id).await["version"];
        let path = format!("/accounts/{id}?version={version}");
        self.app
            .ok("PATCH", &path, json!({ "interest": interest }))
            .await;
        list.sort();
        self.percentages.insert(account, list);
        self.compare().await;
    }

    /// Compares the balances that the check of a file promised with those after its import.
    async fn compare_check(&self, checked: &Value) {
        for account in checked["accounts"].as_array().unwrap() {
            let balance = self.app.balance(account["accountId"].as_i64().unwrap());
            assert_eq!(account["balanceAfter"], balance.await);
            let parts = [
                "balanceNow",
                "income",
                "expenses",
                "refunds",
                "transfers",
                "values",
            ];
            let sum: i64 = parts.iter().map(|p| minor(&account[*p])).sum();
            assert_eq!(minor(&account["balanceAfter"]), sum);
        }
    }

    /// A reason that fits the amount of a value update.
    fn reason(&mut self, amount: i64) -> &'static str {
        let reasons: &[&str] = if amount > 0 {
            &["interest", "dividend", "costs", "market"]
        } else {
            &["interest", "costs", "market"]
        };
        reasons[self.random.random_range(0..reasons.len())]
    }

    /// Interest, a dividend, costs or a market change in a tracking account.
    async fn value_change(&mut self) {
        let account = self.random.random_range(0..3) * 3 + 2;
        let magnitude = self.random.random_range(1..50_000);
        let amount = if self.random.random_bool(0.5) {
            magnitude
        } else {
            -magnitude
        };
        let reason = self.reason(amount);
        let date = self.date();
        let path = format!("/accounts/{}/value-updates", self.accounts[account]);
        let body = json!({
            "date": date, "change": text(amount), "reason": reason, "payee": "Bank", "note": "Random",
        });
        self.app.post(&path, body).await;
        let listed = self.app.get(&path).await;
        let entry = listed.as_array().unwrap().iter().map(id).max().unwrap();
        self.balances[account] += amount;
        self.saved.push(Saved {
            path: format!("{path}/{entry}"),
            version: 1,
            effect: Effect {
                balances: vec![(account, amount)],
                currency: account / 3,
                ..Effect::default()
            },
        });
        self.compare().await;
    }

    /// Changes the reason, payee or note of a value change, after a try with an old version.
    async fn edit_value_change(&mut self) {
        let found: Vec<usize> = (0..self.saved.len())
            .filter(|i| self.saved[*i].path.contains("/value-updates/"))
            .collect();
        if found.is_empty() {
            return;
        }
        let index = found[self.random.random_range(0..found.len())];
        let amount = self.saved[index].effect.balances[0].1;
        let reason = self.reason(amount);
        let body = json!({ "reason": reason, "payee": "", "note": "Changed" });
        let record = &self.saved[index];
        if record.version > 1 {
            let old = format!("{}?version={}", record.path, record.version - 1);
            assert_eq!(self.app.call("PATCH", &old, body.clone()).await.status, 409);
        }
        let path = format!("{}?version={}", record.path, record.version);
        self.app.ok("PATCH", &path, body).await;
        self.saved[index].version += 1;
        self.compare().await;
    }

    async fn transfer(&mut self) {
        let count = self.accounts.len();
        let from = self.random.random_range(0..count);
        let to = (from + self.random.random_range(1..count)) % count;
        let sent = self.random.random_range(1..500_000);
        let received = if from / 3 == to / 3 {
            sent
        } else {
            self.random.random_range(1..500_000)
        };
        let (left, arrived) = (self.date(), self.date());
        // Tracking accounts are outside the budget, and a currency has its own budget.
        let on_budget = [from, to].into_iter().filter(|account| account % 3 < 2);
        let changes_purpose = match on_budget.count() {
            0 => false,
            1 => true,
            _ => from / 3 != to / 3,
        };
        let category = match self.random.random_range(0..4) {
            pick @ 0..2 if changes_purpose => Some(pick),
            _ => None,
        };
        let mut effect = Effect {
            balances: vec![(from, -sent), (to, received)],
            ..Effect::default()
        };
        if from % 3 < 2 && to % 3 == 2 {
            effect.paid.push((to, arrived.clone(), received));
        }
        for (account, date, amount) in [(from, &left, -sent), (to, &arrived, received)] {
            // Every third account is a tracking account.
            if account % 3 < 2 {
                effect.budget(category, account / 3, date, amount);
            }
        }
        let body = json!({
            "from": { "accountId": self.accounts[from], "amount": text(sent), "date": left },
            "to": { "accountId": self.accounts[to], "amount": text(received), "date": arrived },
            "categoryId": category.map(|index| self.expense[index]),
        });
        self.save("/transfers", body, effect).await;
    }

    async fn transaction(&mut self, income: [i64; 2], tags: [i64; 2]) {
        let (date, expense) = (self.date(), self.expense);
        let currency = self.random.random_range(0..3);
        let account = currency * 3 + self.random.random_range(0..2);
        let mut effect = Effect {
            currency,
            ..Effect::default()
        };
        let mut lines = vec![];
        for _ in 0..self.random.random_range(1..=4) {
            let amount = self.random.random_range(1..100_000);
            let pick = self.random.random_range(0..2);
            let (kind, category) = match self.random.random_range(0..4) {
                0 => {
                    effect.income += amount;
                    effect.budget(None, currency, &date, amount);
                    ("income", income[pick])
                }
                1 => {
                    effect.spending -= amount;
                    effect.budget(Some(pick), currency, &date, amount);
                    ("refund", expense[pick])
                }
                _ => {
                    effect.spending += amount;
                    effect.budget(Some(pick), currency, &date, -amount);
                    ("expense", expense[pick])
                }
            };
            let tagged = match kind {
                "income" => 0,
                _ => self.random.random_range(0..=2),
            };
            lines.push(json!({
                "type": kind, "amount": text(amount), "categoryId": category,
                "tagIds": tags[..tagged],
            }));
        }
        let total = effect.income - effect.spending;
        effect.balances = vec![(account, total)];
        let body = json!({
            "accountId": self.accounts[account], "date": date,
            "amount": text(total), "lines": lines,
        });
        self.save("/transactions", body, effect).await;
    }

    /// Imports a file of a few transactions and transfers in one currency. Deleting the record
    /// undoes the import.
    async fn import(&mut self, step: usize) {
        const INCOME: [&str; 2] = ["Salary", "Rent"];
        const EXPENSE: [&str; 2] = ["Food", "Pets"];
        let currency = self.random.random_range(0..3);
        let mut effect = Effect {
            currency,
            ..Effect::default()
        };
        let mut rows = vec![];
        for unit in 0..self.random.random_range(1..=4) {
            let date = self.date();
            let side = self.random.random_range(0..2);
            let account = currency * 3 + side;
            if self.random.random_range(0..4) == 0 {
                let amount = self.random.random_range(1..100_000);
                let loan = self.random.random_bool(0.5);
                let other = currency * 3 + if loan { 2 } else { 1 - side };
                if loan {
                    effect.paid.push((other, date.clone(), amount));
                    effect.budget(None, currency, &date, -amount);
                }
                for (at, signed) in [(account, -amount), (other, amount)] {
                    rows.push(format!(
                        "{date},Account {at},{},transfer,,,,,T{unit}",
                        text(signed)
                    ));
                    effect.balances.push((at, signed));
                }
                continue;
            }
            let count = self.random.random_range(1..=3);
            let group = if count > 1 {
                format!("S{unit}")
            } else {
                String::new()
            };
            let mut total = 0;
            for line in 0..count {
                let amount = self.random.random_range(1..100_000);
                let pick = self.random.random_range(0..2);
                let (kind, signed, category) = match self.random.random_range(0..4) {
                    0 => {
                        effect.income += amount;
                        effect.budget(None, currency, &date, amount);
                        ("income", amount, INCOME[pick])
                    }
                    1 => {
                        effect.spending -= amount;
                        effect.budget(Some(pick), currency, &date, amount);
                        ("refund", amount, EXPENSE[pick])
                    }
                    _ => {
                        effect.spending += amount;
                        effect.budget(Some(pick), currency, &date, -amount);
                        ("expense", -amount, EXPENSE[pick])
                    }
                };
                let tags = match kind {
                    "income" => "",
                    _ => ["", "Trip", "Trip;House"][self.random.random_range(0..3)],
                };
                // Only the first row of a split names the payee.
                let payee = if line == 0 {
                    format!("Shop {step}-{unit}")
                } else {
                    String::new()
                };
                rows.push(format!(
                    "{date},Account {account},{},{kind},{category},{payee},,{tags},{group}",
                    text(signed)
                ));
                total += signed;
            }
            effect.balances.push((account, total));
        }
        let content = format!(
            "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n{}\n",
            rows.join("\n")
        );
        // Whatever the check takes for a duplicate is imported too, so that the model holds.
        let include: Vec<usize> = (2..rows.len() + 2).collect();
        let file = json!({ "fileName": "random.csv", "content": content, "include": include });
        let checked = self.app.post("/imports/check", file.clone()).await;
        assert_eq!(checked["errors"], 0, "{checked:#}");
        let mut file = file;
        file["fingerprint"] = checked["fingerprint"].clone();
        let imported = self.app.post("/imports", file).await;
        self.apply(&effect, 1);
        self.saved.push(Saved {
            path: format!("/imports/{}", id(&imported)),
            version: 1,
            effect,
        });
        self.compare_check(&checked).await;
        self.compare().await;
    }

    /// Imports the MT940 statement of an on-budget account, sometimes with the statement of the
    /// other on-budget account of its currency. Its payees are new, so its income and expenses
    /// wait for a category, and its transfers are with the other account. Each row is sorted on
    /// the Import page: money out into an expense category, and money in into income or a
    /// refund. The categories "To sort" that earlier versions made can be chosen too. Some
    /// shops are sorted by the keyword of "Pets" instead.
    async fn mt940(&mut self, step: usize) {
        const EXPENSE: [&str; 2] = ["Food", "Pets"];
        let currency = self.random.random_range(0..3);
        let side = self.random.random_range(0..2);
        let (own, other) = (currency * 3 + side, currency * 3 + 1 - side);
        let both = self.random.random_range(0..2) == 0;
        let mut effect = Effect {
            currency,
            ..Effect::default()
        };
        let (mut mine, mut theirs) = (vec![], vec![]);
        // Changes by the place of their entry in the statement.
        let mut changes: Vec<(usize, Value)> = vec![];
        for unit in 0..self.random.random_range(1..=4) {
            let date = self.date();
            let amount = self.random.random_range(1..100_000);
            // Learning ignores digits, so the payee of each row has its own letters.
            let payee = format!("Kiosk {}", letters(step * 10 + unit));
            match self.random.random_range(0..4) {
                0 => {
                    let signed = if self.random.random_range(0..2) == 0 {
                        -amount
                    } else {
                        amount
                    };
                    let iban = |number: &str| {
                        format!("/TRTP/SEPA OVERBOEKING/IBAN/{number}/NAME/ME/REMI/Saving/EREF/X")
                    };
                    mine.push((date.clone(), signed, iban(&self.numbers[other])));
                    if both {
                        theirs.push((date.clone(), -signed, iban(&self.numbers[own])));
                    }
                    for (account, amount) in [(own, signed), (other, -signed)] {
                        effect.balances.push((account, amount));
                        effect.budget(None, currency, &date, amount);
                    }
                }
                1 => {
                    mine.push((date.clone(), amount, format!("{payee}  Payment")));
                    effect.balances.push((own, amount));
                    let pick = self.random.random_range(0..2);
                    match self.random.random_range(0..3) {
                        0 => {
                            let category = json!({ "name": EXPENSE[pick], "type": "expense" });
                            changes.push((
                                mine.len() - 1,
                                json!({ "category": category, "tags": ["Trip"] }),
                            ));
                            effect.spending -= amount;
                            effect.budget(Some(pick), currency, &date, amount);
                        }
                        changed => {
                            let name = if changed == 1 { "Salary" } else { "To sort" };
                            let category = json!({ "name": name, "type": "income" });
                            changes.push((
                                mine.len() - 1,
                                json!({ "category": category, "tags": [] }),
                            ));
                            effect.income += amount;
                            effect.budget(None, currency, &date, amount);
                        }
                    }
                }
                _ if self.random.random_range(0..4) == 0 => {
                    // The keyword of "Pets" sorts it, without a change on the page.
                    let shop = format!("Petshop {}  Payment", letters(step * 10 + unit));
                    mine.push((date.clone(), -amount, shop));
                    effect.balances.push((own, -amount));
                    effect.spending += amount;
                    effect.budget(Some(1), currency, &date, -amount);
                }
                _ => {
                    mine.push((date.clone(), -amount, format!("{payee}  Payment")));
                    effect.balances.push((own, -amount));
                    effect.spending += amount;
                    let pick = self.random.random_range(0..3);
                    let name = ["Food", "Pets", "To sort"][pick];
                    let category = json!({ "name": name, "type": "expense" });
                    let tags =
                        [json!([]), json!(["House"])][self.random.random_range(0..2)].clone();
                    changes.push((
                        mine.len() - 1,
                        json!({ "category": category, "tags": tags }),
                    ));
                    effect.budget(Some(pick), currency, &date, -amount);
                }
            }
        }
        let code = CURRENCIES[currency];
        let mut content = statement(&self.numbers[own], code, &mine);
        if !theirs.is_empty() {
            content.push_str(&statement(&self.numbers[other], code, &theirs));
        }
        // Whatever the check takes for a duplicate is imported too, so that the model holds.
        let include: Vec<usize> = (1..=content.lines().count()).collect();
        let mut file = json!({ "fileName": "random.sta", "content": content, "include": include });
        // The rows of the first statement come first, in the order of its entries.
        let checked = self.app.post("/imports/check", file.clone()).await;
        let lines: Vec<&Value> = checked["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["added"] == false)
            .map(|r| &r["line"])
            .collect();
        let changes: Vec<Value> = changes
            .into_iter()
            .map(|(at, mut change)| {
                change["line"] = lines[at].clone();
                change
            })
            .collect();
        file["changes"] = json!(changes);
        let checked = self.app.post("/imports/check", file.clone()).await;
        assert_eq!(checked["format"], "mt940");
        assert_eq!(checked["errors"], 0, "{checked:#}");
        file["fingerprint"] = checked["fingerprint"].clone();
        let imported = self.app.post("/imports", file).await;
        self.apply(&effect, 1);
        self.saved.push(Saved {
            path: format!("/imports/{}", id(&imported)),
            version: 1,
            effect,
        });
        self.compare_check(&checked).await;
        self.compare().await;
    }

    fn place(&mut self) -> Place {
        (
            self.random.random_range(0..2),
            self.random.random_range(0..3),
            self.random.random_range(FIRST..=12),
        )
    }

    async fn assign(&mut self) {
        let place = self.place();
        let amount = match self.random.random_range(0..5) {
            0 => 0,
            _ => self.random.random_range(-50_000..200_000),
        };
        let expected = self.assigned.insert(place, amount).unwrap_or(0);
        let body = json!({
            "categoryId": self.expense[place.0], "currency": CURRENCIES[place.1],
            "month": month(place.2), "amount": text(amount), "expected": text(expected),
        });
        self.app.ok("PUT", "/budget/assignments", body).await;
    }

    /// Moves money, or tries to move more than there is.
    async fn move_money(&mut self) {
        let (category, currency, in_month) = self.place();
        let (from, to) = match self.random.random_range(0..3) {
            0 => (None, Some(category)),
            1 => (Some(category), None),
            _ => (Some(category), Some(1 - category)),
        };
        let has = match from {
            Some(category) => self.available((category, currency, in_month)),
            None => self.ready(currency),
        };
        let amount = self.random.random_range(1..100_000);
        let id = |index: Option<usize>| index.map(|index| self.expense[index]);
        let body = json!({
            "month": month(in_month), "currentMonth": "2026-12", "currency": CURRENCIES[currency],
            "from": id(from), "to": id(to), "amount": text(amount),
        });
        if amount > has {
            let refused = self.app.refused("POST", "/budget/moves", body).await;
            assert_eq!(refused.2, "amount");
            return;
        }
        self.app.post("/budget/moves", body).await;
        for (category, change) in [(from, -amount), (to, amount)] {
            if let Some(category) = category {
                *self
                    .assigned
                    .entry((category, currency, in_month))
                    .or_default() += change;
            }
        }
    }

    async fn copy(&mut self) {
        let (_, currency, in_month) = self.place();
        let mut total = 0;
        for category in 0..2 {
            let get = |m: u32| self.assigned.get(&(category, currency, m)).copied();
            let before = get(in_month - 1).unwrap_or(0);
            if before > 0 && get(in_month).unwrap_or(0) == 0 {
                self.assigned.insert((category, currency, in_month), before);
                total += before;
            }
        }
        let body = json!({
            "month": month(in_month), "currency": CURRENCIES[currency],
            "expected": { "assigned": text(total), "income": "0.00", "savings": "0.00" },
        });
        self.app.post("/budget/copies", body).await;
    }

    /// Money without a category, minus everything that is assigned.
    fn ready(&self, currency: usize) -> i64 {
        let loose = self.saved.iter().flat_map(|s| &s.effect.loose);
        let loose: i64 = loose.filter(|l| l.0 == currency).map(|l| l.1).sum();
        let assigned = self
            .assigned
            .iter()
            .filter(|(place, _)| place.1 == currency);
        self.opened[currency] + loose - assigned.map(|(_, amount)| amount).sum::<i64>()
    }

    fn available(&self, (category, currency, until): Place) -> i64 {
        let used = self.saved.iter().flat_map(|s| &s.effect.used);
        let all = used
            .copied()
            .chain(self.assigned.iter().map(|(p, a)| (*p, *a)));
        all.filter(|(p, _)| (p.0, p.1) == (category, currency) && p.2 <= until)
            .map(|(_, amount)| amount)
            .sum()
    }

    /// Explains one or two transactions of a month with pay details, or deletes such details. This
    /// must change neither the dashboard nor the budget.
    async fn pay(&mut self) {
        let currency = self.random.random_range(0..3);
        let code = CURRENCIES[currency];
        let app = &self.app;
        let around = async || {
            (
                app.get("/dashboard?year=2026&month=2026-12").await,
                view(app, &month(12), code).await,
            )
        };
        let before = around().await;
        if !self.pays.is_empty() && self.random.random_range(0..4) == 0 {
            let index = self.random.random_range(0..self.pays.len());
            let pay = self.pays.remove(index);
            let path = format!("/pay-details/{}?version=1", pay.id);
            app.ok("DELETE", &path, Value::Null).await;
        } else {
            let date = format!("2026-{:02}-15", self.random.random_range(1..=12));
            let path = format!("/pay-details/candidates?currency={code}&date={date}");
            let found = app.get(&path).await;
            let found = found.as_array().unwrap();
            let chosen: Vec<&Value> = found
                .iter()
                .filter(|c| c["date"].as_str().unwrap()[..7] == date[..7])
                .take(self.random.random_range(1..=2))
                .collect();
            if chosen.is_empty() {
                return;
            }
            let net: i64 = chosen.iter().map(|c| minor(&c["amount"])).sum();
            let deducted = ["tax", "pension", "commission", "other"]
                .map(|group| (group, self.random.random_range(1..50_000)));
            let gross = net + deducted.iter().map(|d| d.1).sum::<i64>();
            let mut lines = vec![json!({
                "description": "Pay", "group": "pay", "amount": text(gross + 700),
            })];
            lines.push(json!({
                "description": "Correction", "group": "allowance", "amount": "-7.00",
            }));
            lines.extend(deducted.iter().map(
                |(group, amount)| json!({ "description": group, "group": group, "amount": text(*amount) }),
            ));
            let transactions: Vec<i64> = chosen.into_iter().map(id).collect();
            let payer = ["Works", "Studio"][self.random.random_range(0..2)];
            let body = json!({
                "payer": payer, "date": date, "currency": code, "lines": lines,
                "transactionIds": transactions,
            });
            let saved = app.post("/pay-details", body).await;
            assert_eq!(saved["state"], "matching");
            self.pays.push(Pay {
                id: id(&saved),
                currency,
                gross,
                net,
                transactions,
            });
        }
        assert_eq!(around().await, before);
        self.compare_income().await;
    }

    /// Checks that the Deductions page adds up to the dashboard, and counts exactly the pay details
    /// that still equal their transactions.
    async fn compare_income(&self) {
        let year = self.app.get("/deductions?year=2026&month=2026-12").await;
        let board = self.app.get("/dashboard?year=2026&month=2026-12").await;
        let shown = year["sources"].as_array().unwrap();
        // Income of which nothing is deducted is not on the page.
        for of_dashboard in board["currencies"].as_array().unwrap() {
            let code = &of_dashboard["currency"];
            let sources = || shown.iter().filter(|s| s["currency"] == *code);
            for month in 0..12 {
                let arrived = sources().map(|s| minor(&s["months"][month]["arrived"]));
                let income = minor(&of_dashboard["months"][month]["income"]);
                assert!(arrived.sum::<i64>() <= income);
            }
        }
        for found in shown {
            let months = found["months"].as_array().unwrap();
            for row in months.iter().chain([&found["total"]]) {
                let get = |column: &str| minor(&row[column]);
                let deducted = get("tax") + get("pension") + get("commission") + get("other");
                assert_eq!(get("gross") - deducted, get("net"));
                assert_eq!(get("net") + get("withoutDetails"), get("arrived"));
                assert!(get("withoutDetails") >= 0);
                assert_eq!(get("pay") + get("allowance"), get("gross"));
                assert_eq!(get("deducted"), deducted);
            }
            let missing = found["missing"].as_array().unwrap();
            let missing: i64 = missing.iter().map(|m| minor(&m["amount"])).sum();
            assert_eq!(missing, minor(&found["total"]["withoutDetails"]));
            // The rows of each group are its column in every month and in the year.
            let rows = found["breakdown"].as_array().unwrap();
            for (group, column) in [
                (json!("pay"), "pay"),
                (json!("allowance"), "allowance"),
                (json!("tax"), "tax"),
                (json!("pension"), "pension"),
                (json!("commission"), "commission"),
                (json!("other"), "other"),
            ] {
                let rows: Vec<_> = rows.iter().filter(|r| r["group"] == group).collect();
                for month in 0..12 {
                    let sum: i64 = rows.iter().map(|r| minor(&r["months"][month])).sum();
                    assert_eq!(sum, minor(&found["months"][month][column]), "{column}");
                }
                let sum: i64 = rows.iter().map(|r| minor(&r["total"])).sum();
                assert_eq!(sum, minor(&found["total"][column]), "{column}");
            }
        }

        // Each entry again, from its transactions as they are now.
        let mut counted = [(0, 0); 3];
        let mut open = vec![];
        for pay in &self.pays {
            let mut income = vec![];
            for transaction in &pay.transactions {
                let path = format!("/transactions/{transaction}");
                let reply = self.app.call("GET", &path, Value::Null).await;
                if reply.status == 404 {
                    continue;
                }
                let entry = reply.body;
                let lines = entry["lines"].as_array().unwrap();
                let amounts = lines.iter().filter(|l| l["type"] == "income");
                let amount: i64 = amounts.map(|l| minor(&l["amount"])).sum();
                let month = entry["date"].as_str().unwrap()[..7].to_owned();
                income.push((entry["currency"].clone(), month, amount));
            }
            let matches = !income.is_empty()
                && income
                    .iter()
                    .all(|i| i.0 == CURRENCIES[pay.currency] && i.1 == income[0].1 && i.2 > 0)
                && income.iter().map(|i| i.2).sum::<i64>() == pay.net;
            if matches {
                counted[pay.currency].0 += pay.gross;
                counted[pay.currency].1 += pay.net;
            } else {
                let state = if income.is_empty() {
                    "waiting"
                } else {
                    "notMatching"
                };
                open.push((pay.id, state.to_owned()));
            }
        }
        for (currency, (gross, net)) in counted.into_iter().enumerate() {
            let sources = || {
                shown
                    .iter()
                    .filter(|s| s["currency"] == CURRENCIES[currency])
            };
            let get = |column: &str| -> i64 { sources().map(|s| minor(&s["total"][column])).sum() };
            assert_eq!((get("gross"), get("net")), (gross, net));
        }
        let mut listed: Vec<(i64, String)> = year["open"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| (id(o), o["state"].as_str().unwrap().to_owned()))
            .collect();
        listed.sort();
        open.sort();
        assert_eq!(listed, open);
    }

    /// Replaces an earlier record of the same kind in one of three cases, or adds a new one.
    async fn save(&mut self, kind: &str, body: Value, effect: Effect) {
        let replace = self.random.random_range(0..3) == 0;
        let earlier = self.saved.iter().position(|s| s.path.starts_with(kind));
        if let Some(index) = earlier.filter(|_| replace) {
            let mut record = self.saved.remove(index);
            let path = format!("{}?version={}", record.path, record.version);
            self.app.ok("PUT", &path, body).await;
            self.apply(&record.effect, -1);
            self.apply(&effect, 1);
            record.version += 1;
            record.effect = effect;
            self.saved.push(record);
        } else {
            let record = self.app.post(kind, body).await;
            self.apply(&effect, 1);
            self.saved.push(Saved {
                path: format!("{kind}/{}", id(&record)),
                version: 1,
                effect,
            });
        }
    }

    fn apply(&mut self, effect: &Effect, sign: i64) {
        for (account, amount) in &effect.balances {
            self.balances[*account] += sign * amount;
        }
    }

    async fn compare(&self) {
        self.app.check().await;
        for (index, account) in self.accounts.iter().enumerate() {
            assert_eq!(self.app.balance(*account).await, text(self.balance(index)));
        }
        let expected: Vec<String> = (0..3)
            .map(|currency| {
                let effects = || {
                    let all = self.saved.iter().map(|s| &s.effect);
                    all.filter(|e| e.currency == currency)
                };
                let income = text(effects().map(|e| e.income).sum());
                let spending = text(effects().map(|e| e.spending).sum());
                format!("{} +{income} -{spending}", CURRENCIES[currency])
            })
            .collect();
        assert_eq!(self.app.totals("").await, expected);

        self.compare_dashboard().await;
        self.compare_income().await;
        self.compare_wealth().await;
        self.compare_trends().await;
        self.compare_years().await;
        for (currency, code) in CURRENCIES.into_iter().enumerate() {
            for viewed in [FIRST, 9, 12] {
                let budget = view(&self.app, &month(viewed), code).await;
                assert_eq!(budget["readyToAssign"], text(self.ready(currency)));
                assert_eq!(budget["leftToAssign"], text(self.ready(currency)));
                assert_eq!(budget["waiting"], "0.00");
                let listed = budget["categories"].as_array().unwrap();
                for (index, category) in self.expense.into_iter().enumerate() {
                    let found = listed.iter().find(|c| c["categoryId"] == category);
                    let shown = found.map_or("0.00", |c| c["available"].as_str().unwrap());
                    assert_eq!(shown, text(self.available((index, currency, viewed))));
                }
            }
        }
    }
}

impl Model {
    /// Plans income and savings at random. Nothing but what is left to assign may change, and
    /// that must be what a simple calculation over all months gives. It is September.
    async fn compare_with_plans(&mut self, income: [i64; 2]) {
        let elsewhere = [
            "/dashboard?year=2026&month=2026-12",
            "/trends?month=2026-12",
            "/accounts",
        ];
        let mut before = vec![];
        for path in elsewhere {
            before.push(self.app.get(path).await);
        }
        // Without the months of averages, which do not depend on plans anyway.
        self.compare_left("2026-09").await;
        for _ in 0..40 {
            let (_, currency, in_month) = self.place();
            let amount = text(self.random.random_range(1..400_000));
            let mut body = json!({
                "currency": CURRENCIES[currency], "month": month(in_month),
                "amount": amount, "expected": "0",
            });
            // Only the dollars have a tracking account without regular repayments.
            let path = if self.random.random_bool(0.5) {
                body["categoryId"] = json!(income[self.random.random_range(0..2)]);
                "/budget/planned-income"
            } else {
                body["accountId"] = json!(self.accounts[5]);
                "/budget/planned-savings"
            };
            let reply = self.app.call("PUT", path, body).await;
            // The same place can come twice.
            assert!([204, 409].contains(&reply.status.as_u16()));
        }
        self.compare_left("2026-09").await;
        self.compare_left("2026-06").await;
        for (path, before) in elsewhere.into_iter().zip(&mut before) {
            let mut after = self.app.get(path).await;
            if path == "/accounts" {
                // An account with planned savings counts as used.
                for list in [&mut after, &mut *before] {
                    for account in list.as_array_mut().unwrap() {
                        account["used"] = Value::Null;
                    }
                }
            }
            assert_eq!(after, *before, "{path}");
        }
        self.app.check().await;
    }

    async fn compare_left(&self, current: &str) {
        for (currency, code) in CURRENCIES.into_iter().enumerate() {
            let mut months = vec![];
            for number in FIRST..=12 {
                let path = format!("/budget?month={}&currentMonth={current}", month(number));
                let budget = self.app.get(&path).await;
                let all = budget["currencies"].as_array().unwrap();
                let found = all.iter().find(|c| c["currency"] == code);
                months.push((number, found.unwrap().clone()));
                for (index, category) in self.expense.into_iter().enumerate() {
                    let listed = months.last().unwrap().1["categories"].as_array().unwrap();
                    let found = listed.iter().find(|c| c["categoryId"] == category);
                    let shown = found.map_or("0.00", |c| c["available"].as_str().unwrap());
                    assert_eq!(shown, text(self.available((index, currency, number))));
                }
            }
            let now = months.iter().position(|(n, _)| month(*n) == current);
            let now = now.unwrap();
            let open = |at: usize, kind: &str| minor(&months[at].1[kind]["open"]);
            // What is free at the end of each month from the current one on.
            let free: Vec<i64> = (now..months.len())
                .map(|at| {
                    let plans: i64 = (now..=at)
                        .map(|m| open(m, "income") - open(m, "savings"))
                        .sum();
                    let later = self.assigned.iter().filter(|(place, amount)| {
                        place.1 == currency && place.2 > months[at].0 && **amount > 0
                    });
                    self.ready(currency) + plans + later.map(|(_, amount)| amount).sum::<i64>()
                })
                .collect();
            let left = |at: usize| *free[at.max(now) - now..].iter().min().unwrap();
            let own = left(now) - open(now, "income");
            let ready = own.max(left(now).min(0));
            for (at, (number, budget)) in months.iter().enumerate() {
                assert_eq!(budget["leftToAssign"], text(left(at)), "{code} {number}");
                assert_eq!(budget["readyToAssign"], text(ready), "{code} {number}");
                let waiting = if left(now) < 0 { 0 } else { (-own).max(0) };
                assert_eq!(budget["waiting"], text(waiting), "{code} {number}");
            }
        }
    }

    /// Checks that Trends shows what the dashboard and the Deductions page show of each year, and
    /// that its totals add up.
    async fn compare_trends(&self) {
        let trends = self.app.get("/trends?month=2026-12").await;
        let (first, last) = (&trends["firstYear"], &trends["lastYear"]);
        let years = first.as_i64().unwrap()..=last.as_i64().unwrap();
        let mut boards = vec![];
        for year in years {
            let at = |page| format!("/{page}?year={year}&month=2026-12");
            let board = self.app.get(&at("dashboard")).await;
            boards.push((year, board, self.app.get(&at("deductions")).await));
        }
        let list = |value: &Value| value.as_array().unwrap().clone();
        for (shown, totals) in list(&trends["wealth"]).iter().zip(list(&trends["totals"])) {
            let code = &shown["currency"];
            assert_eq!(totals["currency"], *code);
            let mut months = vec![];
            let mut ends = 0;
            let mut left = 0;
            let growth = list(&shown["years"]);
            assert_eq!(growth.last().unwrap()["year"], *last);
            for row in &growth {
                let year = row["year"].as_i64().unwrap();
                let (_, board, _) = boards.iter().find(|b| b.0 == year).unwrap();
                let reasons = REASONS.map(|c| minor(&row[c]));
                // All but the opened accounts.
                let sum = reasons.iter().sum::<i64>() - minor(&row["opened"]);
                assert_eq!(minor(&row["growth"]), sum, "{code} {year}");
                assert_eq!(minor(&row["start"]), ends, "{code} {year}");
                ends += sum + minor(&row["opened"]);
                assert_eq!(minor(&row["end"]), ends, "{code} {year}");
                left += minor(&row["incomeLessCosts"]);
                let wealth = list(&board["wealth"]);
                let Some(same) = wealth.iter().find(|w| w["currency"] == *code) else {
                    assert_eq!((reasons, ends), ([0; 8], 0), "{code} {year}");
                    continue;
                };
                for column in REASONS.iter().chain(&["start", "end"]) {
                    assert_eq!(row[column], same["total"][column], "{code} {year} {column}");
                }
                let started = list(&same["months"]);
                months.extend(started.into_iter().filter(|m| m["started"] == true));
            }
            for row in list(&shown["months"]) {
                let get = |column: &str| minor(&row[column]);
                assert_eq!(get("funds") + get("assets") + get("debts"), get("wealth"));
                assert!(get("debts") <= 0 && get("assets") >= 0);
                match months.iter().find(|m| m["month"] == row["month"]) {
                    Some(same) => assert_eq!(row["wealth"], same["end"], "{}", row["month"]),
                    None => assert_eq!(get("wealth"), 0, "{}", row["month"]),
                }
            }

            let get = |column: &str| match &totals[column] {
                Value::Null => 0,
                amount => minor(amount),
            };
            let deducted = get("taxed") + get("otherDeducted");
            assert_eq!(get("earned") - deducted - get("spent"), left, "{code}");
            assert_eq!(get("left"), left, "{code}");
            let (mut income, mut costs, mut from_pay, mut missing) = (0, 0, 0, 0);
            for (_, board, deductions) in &boards {
                for year in list(&board["currencies"]) {
                    if year["currency"] == *code {
                        income += minor(&year["total"]["income"]);
                        costs += minor(&year["total"]["costs"]);
                    }
                }
                for source in list(&deductions["sources"]) {
                    if source["currency"] == *code {
                        from_pay += minor(&source["total"]["deducted"]);
                        missing += list(&source["missing"]).len();
                    }
                }
            }
            assert_eq!(get("earned"), income + from_pay, "{code}");
            assert_eq!((get("spent"), deducted), (costs, from_pay), "{code}");
            assert_eq!(totals["incomplete"], missing > 0, "{code}");
        }
        for (year, _, deductions) in &boards {
            let sources = list(&deductions["sources"]);
            for source in list(&trends["pay"]) {
                let years = list(&source["years"]);
                let row = years.iter().find(|y| y["year"] == *year);
                let is_same =
                    |s: &&Value| ["categoryId", "currency"].iter().all(|c| s[c] == source[c]);
                let same = sources.iter().find(is_same);
                let Some(row) = row else {
                    assert!(same.is_none());
                    continue;
                };
                let Some(same) = same else {
                    assert_eq!((minor(&row["arrived"]), minor(&row["gross"])), (0, 0));
                    continue;
                };
                for (column, amount) in same["total"].as_object().unwrap() {
                    assert_eq!(row[column], *amount, "{year} {column}");
                }
            }
        }
    }

    /// Checks that income, costs and repayments of each year, in all and per month, are those of the
    /// dashboard, that they add up to their groups and sums, and that all costs are what was spent.
    async fn compare_years(&self) {
        let trends = self.app.get("/trends?month=2026-12").await;
        let list = |value: &Value| value.as_array().unwrap().clone();
        let totals = |row: &Value| -> Vec<i64> {
            { list(&row["amounts"]).into_iter() }
                .map(|y| minor(&y["total"]))
                .chain([minor(&row["total"])])
                .collect()
        };
        let sum = |rows: Vec<Vec<i64>>| {
            let all = rows.into_iter().reduce(|a, b| {
                let both = a.iter().zip(&b);
                both.map(|(a, b)| a + b).collect()
            });
            all.unwrap()
        };
        let find = |all: &Value, key: &str, wanted: &Value| {
            list(all).into_iter().find(|one| one[key] == *wanted)
        };
        for spent in list(&trends["totals"]) {
            match find(&trends["costs"], "currency", &spent["currency"]) {
                Some(shown) => assert_eq!(shown["sum"]["total"], spent["spent"]),
                None => assert_eq!(minor(&spent["spent"]), 0),
            }
        }
        let years = trends["firstYear"].as_i64().unwrap()..=trends["lastYear"].as_i64().unwrap();
        for year in years {
            let path = format!("/dashboard?year={year}&month=2026-12");
            let board = self.app.get(&path).await;
            for (which, key, total) in [
                ("income", "categoryId", "incomeSum"),
                ("costs", "categoryId", "costsSum"),
                ("repayments", "accountId", "repaymentsSum"),
            ] {
                // Everything that the dashboard has is in the table.
                for same in list(&board["currencies"]) {
                    let shown = find(&trends[which], "currency", &same["currency"]);
                    let Some(shown) = shown else {
                        assert_eq!(list(&same[which]).len(), 0);
                        continue;
                    };
                    let at = list(&shown["years"]).iter().position(|y| *y == json!(year));
                    let Some(at) = at else {
                        assert_eq!(list(&same[which]).len(), 0);
                        continue;
                    };
                    assert_eq!(shown["sum"]["amounts"][at]["total"], same[total]["total"]);
                    let groups = list(&shown["groups"]);
                    let rows: Vec<Value> = groups.iter().flat_map(|g| list(&g["rows"])).collect();
                    for source in list(&same[which]) {
                        let row = rows.iter().find(|r| r["id"] == source[key]).unwrap();
                        assert_eq!(row["amounts"][at]["total"], source["total"], "{year}");
                        assert_eq!(row["amounts"][at]["average"], source["average"], "{year}");
                    }
                }
            }
        }
        for which in ["income", "costs", "repayments"] {
            for shown in list(&trends[which]) {
                let groups = list(&shown["groups"]);
                for group in &groups {
                    let rows = list(&group["rows"]).iter().map(totals).collect();
                    assert_eq!(sum(rows), totals(&group["sum"]));
                }
                let rows = groups.iter().map(|g| totals(&g["sum"])).collect();
                assert_eq!(sum(rows), totals(&shown["sum"]));
            }
        }
    }

    /// Checks that wealth and each account add up in every month and year, that each month starts
    /// where the one before ends, and that the last year ends with the balances of the accounts.
    async fn compare_wealth(&self) {
        // Entries are dated in 2026, and stated values on 2027-01-01.
        let mut ends: HashMap<(usize, Option<i64>), i64> = HashMap::new();
        for year in 2025..=2028 {
            let path = format!("/dashboard?year={year}&month=2026-12");
            let board = self.app.get(&path).await;
            let mut next = HashMap::new();
            for shown in board["wealth"].as_array().unwrap() {
                let code = shown["currency"].as_str().unwrap();
                let currency = CURRENCIES.iter().position(|c| *c == code).unwrap();
                let get = |row: &Value, columns: [&str; 8]| columns.map(|c| minor(&row[c]));
                let months = shown["months"].as_array().unwrap();
                let accounts = shown["accounts"].as_array().unwrap();
                for (index, row) in months.iter().chain([&shown["total"]]).enumerate() {
                    let place = format!("{code} {year} {index}");
                    let reasons: i64 = get(row, REASONS).iter().sum();
                    let [start, .., end] = get(row, COLUMNS);
                    assert_eq!(minor(&row["change"]), reasons, "{place}");
                    assert_eq!(end, start + reasons, "{place}");
                    let mut sum = [0; 8];
                    for account in accounts {
                        let part = account["months"].get(index).unwrap_or(&account["total"]);
                        let columns = get(part, COLUMNS);
                        assert_eq!(columns[7], columns[..7].iter().sum::<i64>(), "{place}");
                        for at in 0..8 {
                            sum[at] += columns[at];
                        }
                    }
                    assert_eq!(get(row, COLUMNS), sum, "{place}");
                }
                for column in REASONS {
                    let sum: i64 = months.iter().map(|m| minor(&m[column])).sum();
                    assert_eq!(
                        minor(&shown["total"][column]),
                        sum,
                        "{code} {year} {column}"
                    );
                }
                for account in accounts {
                    let key = (currency, account["accountId"].as_i64());
                    let mut end = ends.get(&key).copied().unwrap_or(0);
                    assert_eq!(minor(&account["total"]["start"]), end);
                    for month in account["months"].as_array().unwrap() {
                        assert_eq!(minor(&month["start"]), end);
                        end = minor(&month["end"]);
                    }
                    assert_eq!(minor(&account["total"]["end"]), end);
                    next.insert(key, end);
                }
            }
            // An account that is not listed starts the year at zero.
            for (key, end) in &ends {
                assert!(next.contains_key(key) || *end == 0);
            }
            ends = next;
        }
        for currency in 0..3 {
            let of = |key| ends.get(&(currency, key)).copied().unwrap_or(0);
            let funds = self.balances[currency * 3] + self.balances[currency * 3 + 1];
            assert_eq!(of(None), funds);
            let tracking = currency * 3 + 2;
            assert_eq!(of(Some(self.accounts[tracking])), self.balance(tracking));
        }
    }

    /// Checks that the amounts of the dashboard add up to the balances of the accounts.
    async fn compare_dashboard(&self) {
        let board = self.app.get("/dashboard?year=2026&month=2026-12").await;
        let shown = board["currencies"].as_array().unwrap();
        let now = board["now"].as_array().unwrap();
        for (currency, code) in CURRENCIES.into_iter().enumerate() {
            let funds = self.balances[currency * 3] + self.balances[currency * 3 + 1];
            let tracking = self.balance(currency * 3 + 2);
            let found = now.iter().find(|n| n["currency"] == code).unwrap();
            let (debts, assets) = (tracking.min(0), tracking.max(0));
            let wealth = funds + tracking;
            for (part, expected) in [
                ("funds", funds),
                ("debts", debts),
                ("assets", assets),
                ("wealth", wealth),
            ] {
                assert_eq!(found[part], text(expected), "{code} {part}");
            }

            let Some(year) = shown.iter().find(|c| c["currency"] == code) else {
                assert_eq!(funds, 0, "{code} is missing");
                continue;
            };
            assert_eq!(minor(&year["start"]), 0);
            let mut running = 0;
            for (index, month) in year["months"].as_array().unwrap().iter().enumerate() {
                let get = |column: &str| minor(&month[column]);
                assert_eq!(
                    get("balance"),
                    get("income") - get("costs") - get("repayments")
                );
                assert_eq!(
                    get("change"),
                    get("balance") + get("transfers") + get("opened")
                );
                let moves = month["moves"].as_array().unwrap();
                let moved: i64 = moves.iter().map(|m| minor(&m["amount"])).sum();
                assert_eq!(moved, get("transfers"), "{code} moves {}", index + 1);
                if !month["repaidInterest"].is_null() {
                    assert_eq!(get("repaidInterest") + get("repaidOff"), get("repayments"));
                }
                running += get("change");
                assert_eq!(get("funds"), running, "{code} month {}", index + 1);
                for (list, sum, column) in [
                    ("income", "incomeSum", "income"),
                    ("costs", "costsSum", "costs"),
                    ("repayments", "repaymentsSum", "repayments"),
                ] {
                    let sources = year[list].as_array().unwrap();
                    let listed: i64 = sources.iter().map(|s| minor(&s["months"][index])).sum();
                    assert_eq!(listed, get(column), "{code} {list} month {}", index + 1);
                    assert_eq!(minor(&year[sum]["months"][index]), get(column));
                }
            }
            assert_eq!(running, funds, "{code} funds at the end of the year");
            let repaid: i64 = sqlx::query_scalar(
                "SELECT coalesce(-sum(l.amount), 0) FROM transaction_lines l
                 JOIN transactions t ON t.id = l.transaction_id
                 JOIN accounts a ON a.id = t.account_id
                 WHERE a.type = 'onBudget' AND a.currency = ? AND l.amount < 0
                     AND t.date BETWEEN '2026-01-01' AND '2026-12-31'
                     AND l.transfer_id IN (SELECT o.transfer_id FROM transaction_lines o
                         JOIN transactions ot ON ot.id = o.transaction_id
                         WHERE ot.account_id IN (SELECT id FROM accounts WHERE repayments))",
            )
            .bind(code)
            .fetch_one(self.app.db.reader())
            .await
            .unwrap();
            assert_eq!(year["total"]["repayments"], text(repaid), "{code}");
            assert_eq!(minor(&year["total"]["funds"]), funds);
        }
    }
}

fn minor(value: &Value) -> i64 {
    value.as_str().unwrap().replace('.', "").parse().unwrap()
}

impl Effect {
    fn budget(&mut self, category: Option<usize>, currency: usize, date: &str, amount: i64) {
        let month = date[5..7].parse().unwrap();
        match category {
            Some(category) if month >= FIRST => {
                self.used.push(((category, currency, month), amount));
            }
            _ => self.loose.push((currency, amount)),
        }
    }
}

/// Digits written as letters, such as `bc` for 12.
fn letters(number: usize) -> String {
    let digits = number.to_string();
    digits
        .bytes()
        .map(|d| char::from(b'a' + d - b'0'))
        .collect()
}

/// An MT940 statement of an account that opens with zero, with entries of a date, an amount in
/// hundredths, and a description.
fn statement(number: &str, currency: &str, entries: &[(String, i64, String)]) -> String {
    let short = |date: &str| date.replace('-', "")[2..].to_owned();
    let amount = |minor: i64| {
        let mark = if minor < 0 { "D" } else { "C" };
        format!("{mark}{},{:02}", minor.abs() / 100, minor.abs() % 100)
    };
    let mut text = format!(":20:STATEMENT\n:25:{number}\n:60F:C251231{currency}0,\n");
    for (date, minor, description) in entries {
        let date = short(date);
        let mark = amount(*minor);
        text.push_str(&format!(
            ":61:{date}{}{mark}NTRFNONREF\n:86:{description}\n",
            &date[2..]
        ));
    }
    let sum = entries.iter().map(|e| e.1).sum::<i64>();
    let last = entries
        .iter()
        .map(|e| short(&e.0))
        .max()
        .unwrap_or_default();
    let closing = amount(sum);
    text.push_str(&format!(
        ":62F:{}{last}{currency}{}\n-\n",
        &closing[..1],
        &closing[1..]
    ));
    text
}

fn month(number: u32) -> String {
    format!("2026-{number:02}")
}

fn text(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", minor.abs() / 100, minor.abs() % 100)
}
