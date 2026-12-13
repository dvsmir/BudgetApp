use serde_json::json;

use crate::support::App;

#[tokio::test]
async fn a_month_with_every_kind_of_entry() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let rubles = app.account("Rubles", "RUB", "onBudget", "100000").await;
    let stocks = app.account("Stocks", "EUR", "tracking", "0").await;
    let salary = app.category("income", "Salary").await;
    let interest = app.category("income", "Interest").await;
    let food = app.category("expense", "Food").await;
    for (kind, account, date, amount, category) in [
        ("income", main, "2026-11-30", "77", salary),
        ("income", main, "2026-12-01", "2988", salary),
        ("income", main, "2026-12-02", "12", interest),
        ("expense", main, "2026-12-03", "800", food),
        ("refund", main, "2026-12-04", "50", food),
        ("expense", rubles, "2026-12-31", "5000", food),
    ] {
        app.simple(kind, account, date, amount, category).await;
    }
    let exchange = json!({
        "from": { "accountId": rubles, "amount": "90000", "date": "2026-12-05" },
        "to": { "accountId": main, "amount": "950", "date": "2026-12-05" },
    });
    app.post("/transfers", exchange).await;
    let update = json!({ "date": "2026-12-06", "value": "200" });
    app.post(&format!("/accounts/{stocks}/value-updates"), update)
        .await;

    let month = "?from=2026-12-01&to=2026-12-31";
    let totals = app.totals(month).await;
    assert_eq!(totals, ["EUR +3000.00 -750.00", "RUB +0.00 -5000.00"]);

    let totals = app.totals(&format!("{month}&category={interest}")).await;
    assert_eq!(totals, ["EUR +12.00 -0.00", "RUB +0.00 -0.00"]);
    let totals = app.totals(&format!("{month}&account={rubles}")).await;
    assert_eq!(totals, ["RUB +0.00 -5000.00"]);
    app.check().await;
}

#[tokio::test]
async fn more_refunds_than_expenses() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    app.simple("expense", main, "2026-12-03", "20", food).await;
    app.simple("refund", main, "2026-12-04", "50", food).await;
    assert_eq!(app.totals("").await, ["EUR +0.00 --30.00"]);
}

#[tokio::test]
async fn the_cost_of_a_project_per_currency() {
    let app = App::new().await;
    let main = app.account("Main", "EUR", "onBudget", "0").await;
    let rubles = app.account("Rubles", "RUB", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let household = app.category("expense", "Household").await;
    let renovation = app.tag("Renovation").await;
    let trip = app.tag("Trip").await;
    let receipt = json!({
        "accountId": main, "date": "2026-12-10", "amount": "-87.40",
        "lines": [
            { "type": "expense", "amount": "60.00", "categoryId": food },
            { "type": "expense", "amount": "27.40", "categoryId": household,
              "tagIds": [renovation, trip] },
        ],
    });
    app.post("/transactions", receipt).await;
    let paint = json!({
        "accountId": rubles, "date": "2026-12-11", "amount": "-10000",
        "lines": [{ "type": "expense", "amount": "10000", "categoryId": household,
                    "tagIds": [renovation] }],
    });
    app.post("/transactions", paint).await;

    let totals = app.totals(&format!("?tag={renovation}")).await;
    assert_eq!(totals, ["EUR +0.00 -27.40", "RUB +0.00 -10000.00"]);
    // The line with two tags counts once.
    let totals = app.totals("").await;
    assert_eq!(totals, ["EUR +0.00 -87.40", "RUB +0.00 -10000.00"]);
    app.check().await;
}
