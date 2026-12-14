use serde_json::{Value, json};

use crate::support::{App, id};

#[tokio::test]
async fn lists_every_kind_newest_first() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let stocks = app.account("Stocks", "EUR", "tracking", "0").await;
    let food = app.category("expense", "Food").await;
    let transfer = json!({
        "from": { "accountId": main, "amount": "10", "date": "2026-03-01" },
        "to": { "accountId": stocks, "amount": "10", "date": "2026-03-02" },
    });
    app.post("/transfers", transfer).await;
    app.simple("expense", main, "2026-02-01", "1", food).await;
    let update = json!({ "date": "2026-04-01", "value": "12" });
    app.post(&format!("/accounts/{stocks}/value-updates"), update)
        .await;

    let page = app.get("/transactions").await;
    let kinds: Vec<&str> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    let expected = [
        "revaluation",
        "transfer",
        "transfer",
        "transaction",
        "opening",
        "opening",
    ];
    assert_eq!(kinds, expected);
    assert_eq!(page["nextCursor"], Value::Null);
    app.check().await;
}

#[tokio::test]
async fn filters_combine() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let cash = app.account("Cash", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let household = app.category("expense", "Household").await;
    let renovation = app.tag("Renovation").await;

    let line = |category: i64, tags: Value| json!({ "type": "expense", "amount": "5", "categoryId": category, "tagIds": tags });
    let add = async |account: i64, date: &str, lines: Value| {
        let total = format!("-{}", lines.as_array().unwrap().len() * 5);
        let body = json!({ "accountId": account, "date": date, "amount": total, "lines": lines });
        id(&app.post("/transactions", body).await)
    };
    let both = json!([line(household, json!([renovation])), line(food, json!([]))]);
    let same = add(main, "2026-12-01", both).await;
    // The tag and the category are on different lines.
    let apart = json!([line(household, json!([])), line(food, json!([renovation]))]);
    let apart = add(main, "2026-12-02", apart).await;
    let plain = add(cash, "2026-12-03", json!([line(household, json!([]))])).await;

    for (query, expected) in [
        (format!("tag={renovation}&category={household}"), vec![same]),
        (format!("tag={renovation}"), vec![apart, same]),
        (format!("category={household}"), vec![plain, apart, same]),
        (
            format!("category={household}&account={main}"),
            vec![apart, same],
        ),
        ("from=2026-12-02&to=2026-12-02".into(), vec![apart]),
        (
            format!("from=2026-12-02&category={household}&account={cash}"),
            vec![plain],
        ),
    ] {
        let listed = app.listed(&format!("?{query}")).await;
        assert_eq!(listed, expected, "{query}");
    }
    let totals = app
        .totals(&format!("?tag={renovation}&category={household}"))
        .await;
    assert_eq!(totals, ["EUR +0.00 -5.00"]);

    for (path, status) in [
        ("/transactions?from=soon", 422),
        ("/transactions?cursor=x", 422),
        ("/transactions/999", 404),
        ("/transactions/abc", 404),
    ] {
        let refused = app.refused("GET", path, Value::Null).await;
        assert_eq!(refused.0, status, "{path}");
    }
}

#[tokio::test]
async fn a_long_list_loads_in_parts_without_gaps_or_repeats() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let mut expected = app.listed("").await;
    for number in 0..45 {
        // Most entries are on one date.
        let date = if number % 9 == 0 {
            "2026-12-09"
        } else {
            "2026-12-10"
        };
        let entry = app.simple("expense", main, date, "1", food).await;
        expected.push(id(&entry));
    }

    let mut seen = vec![];
    let mut cursor = String::new();
    loop {
        let page = app.get(&format!("/transactions?limit=7{cursor}")).await;
        let entries = page["entries"].as_array().unwrap();
        assert!(entries.len() <= 7);
        seen.extend(entries.iter().map(|e| (e["date"].to_string(), id(e))));
        match page["nextCursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => break,
        }
    }
    let mut sorted = seen.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(seen, sorted);
    let mut ids: Vec<i64> = seen.into_iter().map(|(_, id)| id).collect();
    ids.sort();
    assert_eq!(ids, expected);
}

#[tokio::test]
async fn the_category_filter_finds_transfers_that_moved_its_money() {
    let app = App::new().await;
    let euros = app.account("Euros", "EUR", "onBudget", "5000").await;
    let rubles = app.account("Rubles", "RUB", "onBudget", "0").await;
    let loan = app.account("Loan", "EUR", "tracking", "-9000").await;
    let savings = app.category("expense", "Savings").await;
    let home = app.category("expense", "Home").await;
    let trip = app.tag("Trip").await;
    let tagged = json!({
        "accountId": euros, "date": "2026-12-01", "amount": "-50",
        "lines": [{ "type": "expense", "amount": "50", "categoryId": savings, "tagIds": [trip] }],
    });
    let expense = id(&app.post("/transactions", tagged).await);
    let transfer = async |to: i64, received: &str, date: &str, category: Value| {
        let body = json!({
            "from": { "accountId": euros, "amount": "1000", "date": date },
            "to": { "accountId": to, "amount": received, "date": date },
            "categoryId": category,
        });
        app.post("/transfers", body).await;
    };
    transfer(rubles, "95000", "2026-12-02", json!(savings)).await;
    transfer(loan, "1000", "2026-12-03", json!(home)).await;
    transfer(rubles, "95000", "2026-12-04", Value::Null).await;

    /// Account and amount of each listed entry.
    async fn sides(app: &App, query: &str) -> Vec<(i64, String)> {
        let page = app.get(&format!("/transactions{query}")).await;
        let side = |e: &Value| {
            let amount = e["amount"].as_str().unwrap().to_owned();
            (e["accountId"].as_i64().unwrap(), amount)
        };
        let mut all: Vec<_> = page["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(side)
            .collect();
        all.sort();
        all
    }
    let side = |account: i64, amount: &str| (account, amount.to_owned());
    let query = format!("?category={savings}");
    assert_eq!(
        sides(&app, &query).await,
        [
            side(euros, "-1000.00"),
            side(euros, "-50.00"),
            side(rubles, "95000.00")
        ]
    );
    assert_eq!(app.totals(&query).await[0], "EUR +0.00 -50.00");
    // A loan account is not part of the budget.
    let query = format!("?category={home}");
    assert_eq!(sides(&app, &query).await, [side(euros, "-1000.00")]);
    let query = format!("?category={savings}&tag={trip}");
    assert_eq!(app.listed(&query).await, [expense]);

    let query = format!("?category={savings}&currency=RUB");
    assert_eq!(sides(&app, &query).await, [side(rubles, "95000.00")]);
    assert_eq!(app.listed("?currency=RUB").await.len(), 3);
    assert_eq!(app.totals("?currency=RUB").await, ["RUB +0.00 -0.00"]);
    let refused = app
        .refused("GET", "/summary?currency=GBP", Value::Null)
        .await;
    assert_eq!(refused.0, 422);
}
