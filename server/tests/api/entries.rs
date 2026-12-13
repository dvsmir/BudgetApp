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
