# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- `transaction_lines` has the kind and the signed amount of everything that changes a balance. `transfers.category_id` has the optional category of a transfer. Both sides of a transfer have the same `transfer_id`.
- Balances and totals are calculated for every request and never stored. The budget of a month takes less than 200 ms with 50,000 entries.
- The browser calculates nothing with money except what remains of a split. It sends the current month where it matters, because the service does not decide what today is.
- `GET /summary` gives income and spending for a filter, without transfers.
- `restyle-and-navigation` provides the style, the menu, the panels and the address `/budget`.

The agreed mockup is at https://claude.ai/artifact/JNoUFKZayqpCSTtDvJAoJP (private). Where it differs from the specs, the specs apply.

## Goals / Non-Goals

**Goals:**

- Make it impossible for the dashboard and the account balances to disagree.
- Show the whole page with one request.

**Non-Goals:**

- Storing monthly amounts.
- A chart library.
- A general report builder.

## Decisions

### 1. Every on-budget amount goes into exactly one column

| Kind of line in an on-budget account | Column |
|---|---|
| income | Income |
| expense, refund | Costs |
| transfer, other side in a tracking account, money arrives | Income |
| transfer, other side in a tracking account, money leaves | Costs |
| transfer, other side in an on-budget account | Exchange |
| opening balance | Opened |

Value updates exist only in tracking accounts. These are all kinds there are, so for each currency and month:

```
funds(m) = funds(m - 1) + income(m) - costs(m) + exchange(m) + opened(m)
```

holds by construction, and the funds after the last month are the sum of the balances. Transfers within one currency add up to zero in the exchange column, except while money is on its way over the end of a month.

*Alternative:* follow the app's income and spending, so that a mortgage payment is in none of the columns. Rejected because the funds would change for a reason that the table does not show, and because the household counts these payments as costs in its spreadsheet.
*Alternative:* show transfers to debts and assets in a column of their own. Rejected because the monthly balance would then look better than it is.

Elsewhere in the app, "income" and "spending" keep their meaning. The dashboard says "costs" for its wider amount, so the two words are never mixed.

### 2. Opening balances have their own column

Income must not include them, and leaving them out would break the formula above. The column exists only in years in which an on-budget account was opened with money.

*Alternative:* add them to the funds at the start of the year. Rejected because the funds of the months before the account was opened would be wrong.

### 3. One request for a year

`GET /api/v1/dashboard?year=2026&month=2026-12`, where `month` is the current month of the device.

```
firstYear, lastYear
now:        per currency: funds, debts, assets
currencies: per currency in use in the year
  start
  months[12]: started, income, costs, balance, exchange, opened, funds, inUse
  total:      income, costs, balance, exchange, opened, funds
  income[], costs[]:
    categoryId or accountId, months[12], total, average
  incomeSum, costsSum: months[12], total, average
```

- `started` is false for a month after the current one, unless it or a later month has an entry. Such a month has no amounts in the table and no point in the graph.
- `inUse` tells whether the currency has a line in this month.
- Account names and balances come from `GET /accounts`, which the app already loads. Only their sums are in `now`.
- Amounts are exact text with two decimals, as everywhere in the API. The browser rounds rubles when it shows them.

A new `dashboard` module reads this in one database transaction: one query groups the lines of on-budget accounts by currency, month, column and category or other account, and one adds up everything before the year. The query joins the other side of a transfer to know the type of its account. The module adds, divides and sorts in Rust with the existing exact amounts. An average is rounded to two decimals.

*Alternative:* several small requests for the table, the graph and the lists. Rejected because they could show different states while the other person is adding entries.

### 4. Sorting by month happens in the browser

The lists come in the order of the year. For one month, the browser sorts by the amount of that month with the existing exact comparison. Choosing a month therefore needs no request and is immediate.

### 5. Graphs as plain SVG

Each graph is one line and one filled area in an SVG that stretches with the panel, with the scale, labels and markers in HTML, so that text is never stretched. One component draws all graphs of the year with a common marker. A range control over the graphs makes them work with the keyboard and a screen reader, and the table has the same numbers as text.

- The scale goes from zero, or from the lowest amount if it is negative, to the next round number above the highest one.
- All lines have the same color, because each graph has one line and a title with its currency.
- Bars in the lists are blocks with a width in percent of the largest amount in that list. Amounts below zero have no bar.

*Alternative:* a chart library. Rejected because it adds far more code than one line chart needs and would have to be adapted to the style.

### 6. Address

`/` is the dashboard, with `?year=2025&detail=02` for another year and a chosen month. Before this change, `/` led to the budget, and saved addresses of the budget have `month` in them. So `/` with `month` still leads to `/budget`.

Moving the pointer over the graphs marks a month but does not change the address. Choosing a month in the table or in the list of months does.

### 7. Arrangement

On wide screens, the three parts of "now" are beside each other. Below them, the table takes less than half of the width and the graphs the rest. Income and costs by category follow beside each other. The switch for the year is below "now", because those balances do not depend on it. On narrow screens, everything is in one column in the same order.

## Risks / Trade-offs

- [The dashboard and the Transactions page show different amounts for the same month] → They have different names, costs and spending. A short note below the table says that costs include money moved to debts and assets.
- [A new loan is shown as income] → It is listed under the name of the loan account, not under a category, so it is recognisable. The same happens in the spreadsheet.
- [A payment to a mortgage includes interest] → The app records what the household enters. Interest can be entered as an expense next to the transfer. Both are costs on the dashboard.
- [An average is low at the start of a month, because the current month counts fully] → Accepted, because leaving the month out would make the average differ from the amounts shown.
- [Rounded rubles may differ by one from their rounded total] → The totals are rounded from exact amounts, so each shown number is right by itself.
- [The table and lists are long with three currencies] → Currencies without entries are left out, also within a month.

## Migration Plan

Install after `restyle-and-navigation`, as described in `docs/operations.md`. There is no database migration. To go back, start the previous image with the same data.
