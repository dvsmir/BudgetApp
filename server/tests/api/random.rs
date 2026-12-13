//! Many random operations, compared with a simple model of what must come out.

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};

use crate::support::{App, id};

const CURRENCIES: [&str; 3] = ["EUR", "USD", "RUB"];

/// What a record must add to balances, income and spending, in hundredths.
#[derive(Clone, Default)]
struct Effect {
    balances: Vec<(usize, i64)>,
    currency: usize,
    income: i64,
    spending: i64,
}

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
    balances: Vec<i64>,
    saved: Vec<Saved>,
}

#[tokio::test]
async fn random_operations_keep_the_books_right() {
    for seed in 0..4 {
        run(seed).await;
    }
}

async fn run(seed: u64) {
    let mut m = Model {
        app: App::new().await,
        random: StdRng::seed_from_u64(seed),
        accounts: vec![],
        balances: vec![],
        saved: vec![],
    };
    for currency in CURRENCIES {
        for kind in ["onBudget", "onBudget", "tracking"] {
            let opening = m.random.random_range(-100_000..1_000_000);
            let name = format!("Account {}", m.accounts.len());
            let account = m.app.account(&name, currency, kind, &text(opening)).await;
            m.accounts.push(account);
            m.balances.push(opening);
        }
    }
    let income = [
        m.app.category("income", "Salary").await,
        m.app.category("income", "Rent").await,
    ];
    let expense = [
        m.app.category("expense", "Food").await,
        m.app.category("expense", "Pets").await,
    ];
    let tags = [m.app.tag("Trip").await, m.app.tag("House").await];

    for step in 0..150 {
        match m.random.random_range(0..10) {
            0..=1 => m.delete().await,
            2 => m.state_value().await,
            3..=5 => m.transfer().await,
            _ => m.transaction(income, expense, tags).await,
        }
        if step % 10 == 9 {
            m.compare().await;
        }
    }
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
    }

    async fn state_value(&mut self) {
        let account = self.random.random_range(0..3) * 3 + 2;
        let value = self.random.random_range(0..2_000_000);
        let path = format!("/accounts/{}/value-updates", self.accounts[account]);
        // After all other entries, so that the value becomes the balance.
        let body = json!({ "date": "2027-01-01", "value": text(value) });
        self.app.post(&path, body).await;
        self.balances[account] = value;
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
        let body = json!({
            "from": { "accountId": self.accounts[from], "amount": text(sent), "date": left },
            "to": { "accountId": self.accounts[to], "amount": text(received), "date": arrived },
        });
        let effect = Effect {
            balances: vec![(from, -sent), (to, received)],
            ..Effect::default()
        };
        self.save("/transfers", body, effect).await;
    }

    async fn transaction(&mut self, income: [i64; 2], expense: [i64; 2], tags: [i64; 2]) {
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
                    ("income", income[pick])
                }
                1 => {
                    effect.spending -= amount;
                    ("refund", expense[pick])
                }
                _ => {
                    effect.spending += amount;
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
            "accountId": self.accounts[account], "date": self.date(),
            "amount": text(total), "lines": lines,
        });
        self.save("/transactions", body, effect).await;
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
        for (account, balance) in self.accounts.iter().zip(&self.balances) {
            assert_eq!(self.app.balance(*account).await, text(*balance));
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
    }
}

fn text(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", minor.abs() / 100, minor.abs() % 100)
}
