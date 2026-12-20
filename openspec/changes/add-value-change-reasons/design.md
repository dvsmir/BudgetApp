# Design

## Context

See proposal.md for motivation and specs/ for required behavior. This change comes after `add-mt940-import` and `edit-import-categories`. What exists then:

- A value update is an entry in `transactions` with one line of kind `revaluation` in `transaction_lines`. `ledger::add_value_update` gets a stated value, works out the difference from the balance at the end of the date, and records it with no payee and no note. `ledger::delete_value_update` deletes one, with the version check. There is no way to change one.
- `transactions` already has `payee` and `note`, and the database checks that only tracking accounts have `revaluation` lines (`ledger::check_on`).
- The dashboard and the budget leave `revaluation` lines out. Income and costs count only lines of on-budget accounts and transfers between on-budget and tracking accounts.
- `dashboard.rs` calculates every amount of the dashboard. Its "now" panels show balances whatever the year. The table of months and the lists by category count only on-budget lines and transfers between on-budget and tracking accounts.
- The import knows the kinds income, expense, refund, transfer and value. `Unit::Value` rows become differences in `check::values`, which adds up the balance at the end of each date from existing entries and the file's saved rows.
- MT940's `connect` writes CSV values for each entry and learns categories by payee stem. In a tracking account, its rows are income or expense, which the check rejects.
- `edit-import-categories` sends `changes` keyed by line, rewrites the row's values, and parses it again. The page offers "the same payee" by `payeeKey`.

## Goals / Non-Goals

**Goals:**

- Every way of making a value update (stating a value, entering a change, CSV, MT940) ends in the same ledger function, with the same rules.
- Nothing that counts income, costs or the budget changes. A test proves it.
- The section Investments and interest adds up by construction, and a test proves it against the balances.

**Non-Goals:**

- A new kind of line. The four reasons are a property of `revaluation` lines, so every query that leaves value updates out still does.
- Showing value updates by reason outside the dashboard and the account page.
- Returns as a percentage.

## Decisions

### 1. The reason is a column of the line

```sql
ALTER TABLE transaction_lines ADD COLUMN reason TEXT
    CHECK (reason IN ('interest', 'dividend', 'costs', 'market'));
UPDATE transaction_lines SET reason = 'market' WHERE kind = 'revaluation';
```

`ledger::check_on` gets the rule that a line has a reason exactly when its kind is `revaluation`, and that a dividend is above zero. SQLite cannot add a table constraint over two columns with `ALTER TABLE`, and rebuilding `transaction_lines` would touch every row of the ledger. The database check already holds rules of this sort, and runs in the tests and before every import commits.

In the API the reason is `"interest" | "dividend" | "costs" | "market"`, and the web app shows "Interest", "Dividend", "Costs" and "Market change".

*Alternative:* A kind per reason (`interest`, `costs`, …) instead of `revaluation`. Every query that leaves value updates out of income, costs and the budget would have to list four kinds, and a missed one would count interest as spending.

### 2. One ledger function for both ways

`ledger::add_value_update` takes a `ValueChange { date, amount: Stated(Amount) | Change(Amount), reason, payee, note }`. For `Stated`, it works out the difference as today, and records nothing when it is zero. For `Change`, the amount is the line, and zero is rejected. Then it checks the reason's sign, the lengths of payee and note as in the forms, the tracking account and the archived flag, and inserts the entry and the line.

`POST /accounts/{id}/value-updates` takes `{ date, value?, change?, reason?, payee?, note? }`. Exactly one of `value` and `change` is given. `reason` is required with `change` and is `market` when it is left out with `value`. The answer stays the account.

`PATCH /accounts/{id}/value-updates/{entryId}?version=` takes `{ reason?, payee?, note? }`. It uses the same `claim` with a version as delete, and checks the dividend's sign against the stored amount.

### 3. Value updates on the account page

`GET /accounts/{id}/value-updates` answers the value updates of a tracking account, newest first: `{ id, date, amount, reason, payee, note, version }`. The account page shows them below the value form, with **Edit** (reason, payee, note) and **Delete**. The form has two choices, **New value** and **Change**. Each has a date, an amount, a reason, and an optional payee and note. New value starts with market change, and Change with interest for an amount above zero and costs below.

The page shows no totals. They are on the dashboard (decision 4).

### 4. The dashboard section

`server/src/dashboard.rs` calculates the section, as it calculates everything else on the dashboard, and the web app only shows amounts. The answer gets `investments: [{ currency, rows: [Investment], total: InvestmentColumns }]`, where `InvestmentColumns` is `{ start, transfers, interest, dividend, costs, market, end, result }` and `Investment` is `{ accountId, name, archived }` with those columns. The total has no account, so it has only the columns.

The lines of a tracking account are only opening balances, transfers and value updates, which the database check already enforces. So one query over the lines of tracking accounts, grouped by account, kind, reason and "before the year" or "in the year", gives every column:

- `start`: the lines dated before 1 January, plus the opening line when it is dated in the year;
- `transfers`: the transfer lines of the year;
- the four reasons: the revaluation lines of the year with each reason;
- `end`: `start + transfers + result`, which the service also compares with the sum of the lines up to 31 December in a test.

A row is listed when the account has a line in the year, or `start` or `end` is not zero. Rows are sorted by the account's name, and archived accounts are marked as in "What there is now". Currencies come in the dashboard's order.

The web app shows the section below "Month by month" and above the lists by category, also in a year that has entries only in tracking accounts, which then shows no table of months, as a table whose first column, the account, stays in place when the table scrolls sideways on a phone, like the months. RUB amounts are whole, as elsewhere on the dashboard. The choice of a month does not change it.

*Alternative:* Extending the "now" panels with these amounts. They show balances now whatever the year, and these amounts belong to the viewed year. Next to each other they would mix two periods.

### 5. The CSV types

`file::Kind` gets `Interest`, `Dividend`, `Costs` and `Change`, with `is_change()`. Their type rules: the amount is not zero, a dividend is above zero, there is no category, no tags and no group, and a payee and a note are allowed. `Value` now allows a note. `file::group` makes a `Unit::Change(row)` for each, like `Unit::Value`.

`check` rejects them in an on-budget account at Account, with a message per type: interest and dividends are income there, costs are an expense, and a change only exists in a tracking account. `check::values` counts change rows that will be saved in the balance at the end of a date, as it does for other rows, so a value row after interest on the same date records the rest. The summary per account counts them under `values`, which the page shows as "Value updates".

**Duplicates.** `check::duplicates` loads the `revaluation` entries of the file's accounts between the first and last date, with date, amount and payee key. A change row matches one with the same account, date, amount and payee, in line order, each existing one used once. The reason is left out of the match on purpose: after the user corrects interest to dividend, the next statement still finds it.

Saving inserts the entry with payee, note and `import_id`, and the line with its reason, in the same batches as other lines. Undo already deletes all entries with the import's id.

### 6. MT940 in a tracking account

In `connect`, an entry of a tracking account's statement that is not a transfer between own accounts gets the type `interest` for money in and `costs` for money out, and no category. Learning looks at the value updates of the same account, newest first by date and id, grouped by the payee stem that categories use. It takes the first one whose reason is not `market` and that fits the amount, which only rules out a dividend for money out. Without a match, the default stays.

Only the same account counts, because the same bank pays interest on savings and charges costs on a loan, and the reason depends on the account more than on the payee.

### 7. The reason on the Import page

The `changes` of `edit-import-categories` get an optional `reason` for change rows, which rewrites `values[Type]`, so the row is parsed again with the type rules of decision 5. `CheckedRow.categoryChoice` gets the value `"reason"` for these rows, and `CheckedRow.dividendFits` says whether a dividend fits, so that the page does not judge amounts itself. The editor then shows a reason select in place of the category, and no tags. The offer for the same payee counts change rows with the same `payeeKey` that the user has not changed and where the reason fits.

### 8. Documentation

In `docs/import.md`: the four types in the table of types, a paragraph on value changes in tracking accounts, the note on value rows, the duplicate rule for change rows, the sentence "Tracking accounts have only transfers and values" corrected, and in the MT940 section how statements of tracking accounts are read.

## Risks / Trade-offs

- [A query that leaves value updates out lists line kinds instead of excluding `revaluation`] → The reason is a column, not a kind, so no query changes. A test records interest, a dividend, costs and a market change, and checks that the dashboard, the budget and Ready to Assign are the same as without them.
- [The rule "reason exactly on value updates" lives in the database check, not in a constraint] → `check_on` runs in the tests, in the randomised test and before each import commits. The ledger is the only place that writes lines.
- [MT940 calls every credit in a brokerage interest] → The preview shows the reason, the page can change it with the same-payee offer, and later statements learn from the corrected one.
- [Interest on a loan is below zero and shows as "Interest -310.25"] → That is how the balance changes. The dashboard section shows it under Interest of the loan, and nothing counts it as spending.

## Migration Plan

1. The migration adds the column and sets `market` on every existing `revaluation` line. Nothing else changes, and balances stay the same.
2. The service backs up before migrating, as always. Going back needs that backup.
3. The OpenAPI file and the web app's types are generated again.
