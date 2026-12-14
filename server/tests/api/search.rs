use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::support::{App, id};

/// A value for an address, with everything but English letters and digits encoded.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

async fn find(app: &App, text: &str) -> Vec<i64> {
    app.listed(&format!("?text={}", encode(text))).await
}

#[tokio::test]
async fn text_is_found_in_every_field() {
    let app = App::new().await;
    let main = app.account("Карта", "EUR", "onBudget", "0").await;
    let cash = app.account("Wallet", "EUR", "onBudget", "0").await;
    let stocks = app.account("Stocks", "EUR", "tracking", "0").await;
    let food = app.category("expense", "Food").await;
    let savings = app.category("expense", "Ёлки").await;
    let trip = app.tag("Trip to Åre").await;
    let openings = app.listed("").await;

    let receipt = json!({
        "accountId": cash, "date": "2026-12-01", "amount": "-10",
        "payee": "Пятёрочка", "note": "With 100% cashback",
        "lines": [
            { "type": "expense", "amount": "4", "categoryId": food, "note": "bread a.b" },
            { "type": "expense", "amount": "6", "categoryId": savings, "tagIds": [trip] },
        ],
    });
    let receipt = id(&app.post("/transactions", receipt).await);
    let plain = json!({
        "accountId": cash, "date": "2026-12-02", "amount": "-3", "payee": "Shop 1000 axb",
        "lines": [{ "type": "expense", "amount": "3", "categoryId": food }],
    });
    let plain = id(&app.post("/transactions", plain).await);
    let transfer = json!({
        "from": { "accountId": main, "amount": "10", "date": "2026-12-03" },
        "to": { "accountId": stocks, "amount": "10", "date": "2026-12-03" },
        "categoryId": savings, "note": "Monthly plan",
    });
    app.post("/transfers", transfer).await;
    let sides: Vec<i64> = app
        .listed("?type=transfer")
        .await
        .into_iter()
        .filter(|entry| ![receipt, plain].contains(entry))
        .collect();
    assert_eq!(sides.len(), 2);
    let opening = |index: usize| openings[openings.len() - 1 - index];

    for (text, expected) in [
        // The payee, in any case and in any language.
        ("пятёр", vec![receipt]),
        ("ПЯТЁР", vec![receipt]),
        ("shop", vec![plain]),
        // The notes of the transaction, of a line and of a transfer.
        ("cashBACK", vec![receipt]),
        ("BREAD", vec![receipt]),
        ("monthly", sides.clone()),
        // Categories, tags and accounts. A transfer has the names of both accounts.
        ("food", vec![plain, receipt]),
        ("ёлки", [sides.clone(), vec![receipt]].concat()),
        ("trip to å", vec![receipt]),
        ("wallet", vec![plain, receipt, opening(1)]),
        ("карта", [sides.clone(), vec![opening(0)]].concat()),
        ("stocks", [sides.clone(), vec![opening(2)]].concat()),
        // Characters with a special meaning in patterns.
        ("100%", vec![receipt]),
        ("a.b", vec![receipt]),
        ("_", vec![]),
        ("(", vec![]),
        ("\\", vec![]),
        (".*", vec![]),
        // Spaces around the text do not matter, and nothing is no filter.
        ("  bread ", vec![receipt]),
    ] {
        assert_eq!(find(&app, text).await, expected, "{text}");
    }
    assert_eq!(find(&app, "  ").await, app.listed("").await);

    // All lines of what was found count.
    let totals = async |text: &str| {
        app.totals(&format!("?account={cash}&text={}", encode(text)))
            .await
    };
    assert_eq!(totals("bread").await, ["EUR +0.00 -10.00"]);
    assert_eq!(totals("trip").await, ["EUR +0.00 -10.00"]);
    assert_eq!(totals("food").await, ["EUR +0.00 -13.00"]);
    assert_eq!(totals("nothing").await, ["EUR +0.00 -0.00"]);

    // Together with other filters.
    for (query, expected) in [
        ("text=food&to=2026-12-01", vec![receipt]),
        ("text=food&from=2026-12-02", vec![plain]),
        ("text=monthly&type=expense", vec![]),
    ] {
        let listed = app.listed(&format!("?{query}")).await;
        assert_eq!(listed, expected, "{query}");
    }

    let long = encode(&"я".repeat(100));
    assert!(app.listed(&format!("?text={long}")).await.is_empty());
    for path in ["/transactions", "/summary"] {
        let path = format!("{path}?text={long}a");
        let refused = app.refused("GET", &path, Value::Null).await;
        assert_eq!(refused, (422, "invalid".into(), "text".into()));
    }
    app.check().await;
}

#[tokio::test]
async fn entries_of_one_type() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "100").await;
    let cash = app.account("Cash", "EUR", "onBudget", "0").await;
    let salary = app.category("income", "Salary").await;
    let food = app.category("expense", "Food").await;
    let home = app.category("expense", "Home").await;
    let tag = app.tag("Renovation").await;
    let add = async |kind: &str, date: &str, amount: &str, category: i64| {
        id(&app.simple(kind, main, date, amount, category).await)
    };
    let income = add("income", "2026-12-01", "900", salary).await;
    let expense = add("expense", "2026-12-02", "800", food).await;
    let refund = add("refund", "2026-12-03", "50", food).await;
    // Types on different lines of one transaction.
    let mixed = json!({
        "accountId": main, "date": "2026-12-04", "amount": "-20",
        "lines": [
            { "type": "expense", "amount": "25", "categoryId": food, "tagIds": [tag] },
            { "type": "refund", "amount": "5", "categoryId": home },
        ],
    });
    let mixed = id(&app.post("/transactions", mixed).await);
    let transfer = json!({
        "from": { "accountId": main, "amount": "10", "date": "2026-12-05" },
        "to": { "accountId": cash, "amount": "10", "date": "2026-12-06" },
    });
    app.post("/transfers", transfer).await;
    let sides = app.listed("?from=2026-12-05").await;
    assert_eq!(sides.len(), 2);

    for (query, expected, totals) in [
        ("type=income", vec![income], "EUR +900.00 -0.00"),
        ("type=expense", vec![mixed, expense], "EUR +0.00 -825.00"),
        ("type=refund", vec![mixed, refund], "EUR +0.00 --55.00"),
        ("type=transfer", sides, "EUR +0.00 -0.00"),
        // The same line has the type and the category or tag.
        (
            &format!("type=refund&category={food}"),
            vec![refund],
            "EUR +0.00 --50.00",
        ),
        (
            &format!("type=refund&category={home}"),
            vec![mixed],
            "EUR +0.00 --5.00",
        ),
        (&format!("type=refund&tag={tag}"), vec![], "EUR +0.00 -0.00"),
        (
            &format!("type=expense&tag={tag}"),
            vec![mixed],
            "EUR +0.00 -25.00",
        ),
    ] {
        let query = format!("?{query}");
        assert_eq!(app.listed(&query).await, expected, "{query}");
        assert_eq!(app.totals(&query).await, [totals], "{query}");
    }
    let refused = app
        .refused("GET", "/transactions?type=opening", Value::Null)
        .await;
    assert_eq!(refused.0, 422);
    app.check().await;
}

#[tokio::test]
async fn a_search_in_ten_years_of_entries_is_fast() {
    const ENTRIES: usize = 50_000;
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let tag = app.tag("Trip").await;
    let mut tx = app.db.write().await.unwrap();
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
         INSERT INTO transactions (account_id, date, amount, payee, note, created_by)
         SELECT ?2, date('2026-01-01', (i % 3650) || ' days'), -100,
                CASE i WHEN 1 THEN 'Пятёрочка' ELSE 'Supermarket number ' || i END,
                'Paid with the card of the household', 1
         FROM n",
    )
    .bind(ENTRIES as i64)
    .bind(main)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO transaction_lines (transaction_id, position, kind, amount, category_id, note)
         SELECT id, 0, 'expense', -100, ?, 'Bread and milk for the weekend'
         FROM transactions WHERE payee IS NOT NULL",
    )
    .bind(food)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO line_tags SELECT id, ? FROM transaction_lines WHERE note IS NOT NULL")
        .bind(tag)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // The only match is among the oldest entries, so almost everything has to be read.
    for path in ["/transactions", "/summary"] {
        let path = format!("{path}?text={}", encode("пятёрочка"));
        let mut best = Duration::MAX;
        for _ in 0..3 {
            let start = Instant::now();
            let found = app.get(&path).await;
            best = best.min(start.elapsed());
            let found = found["entries"].as_array().map_or(1, Vec::len);
            assert_eq!(found, 1);
        }
        println!("{path}: {best:?}");
        // The tests are built without most optimisations, so the real service is faster.
        assert!(best < Duration::from_millis(200), "{path}: {best:?}");
    }
    let totals = app.totals(&format!("?text={}", encode("пятёр"))).await;
    assert_eq!(totals, ["EUR +0.00 -1.00"]);
}
