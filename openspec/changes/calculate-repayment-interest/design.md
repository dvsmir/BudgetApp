# Design

## Context

Balances are sums of `transactions.amount`, written out as SQL in several places: the list of accounts, `now` on the dashboard, a stated value in `ledger::add_value_update`, and in `import/check.rs` the balance of each account, the comparison with the bank and value rows. `INVESTMENTS` in `dashboard.rs` sums `transaction_lines` by kind and reason. `import/mod.rs` adds the rows of a file to the balance for "after the import".

`accounts.repayments` marks an account whose payments are regular. A payment is a transfer line above zero in such an account whose other side is in an on-budget account.

## Goals / Non-Goals

**Goals:**
- The ledger has only what happened. Interest follows from it and from a setting.
- One definition of the calculated interest, so that no balance can forget it.

**Non-Goals:**
- Exact interest. Where the bank gives exact amounts, a value update corrects the rest.

## Decisions

### 1. Percentages with a date

A table `repayment_interest (account_id, valid_from, hundredths)` with the primary key `(account_id, valid_from)`, and `hundredths` from 0 to 10000, so 29.5% is 2950. The percentage of a payment is the one with the latest `valid_from` not after the date the money arrives. One percentage from the opening date is all that a household needs to start.

*Alternative:* one percentage per account. The share of interest falls over the years of a mortgage, and each correction would then change the debt of all years before, which the bank has already confirmed.

The percentages stay when regular repayments are turned off, and the view ignores them. Changing an unused account to on-budget deletes them.

### 2. A view that adds the interest

The migration creates the view `ledger_lines` with `account_id`, `date`, `kind`, `reason` and `amount`: all transaction lines, and for each payment with a percentage above zero a line of the kind `repaymentInterest` with the reason `interest` and the amount `-((amount * hundredths + 5000) / 10000)`. Integer arithmetic in hundredths rounds halves away from zero, since the payment is above zero.

All sums of a balance read the view instead of `transactions`. The dashboard's sum by `reason` then includes the interest without a change to its columns. Sums of only on-budget accounts (the budget, the funds, the parts of a month) keep reading the tables, because such accounts never have calculated interest. `used` keeps counting transactions.

*Alternative:* save the interest as an entry with each transfer. It would have to follow every change of a transfer, an import, an undo and a percentage, and the ledger would have entries that no bank wrote.

*Alternative:* calculate in Rust. Every balance is a sum in SQL now, so each would need a second query and a place to forget it.

A later migration that changes one of the tables of the view has to drop and create the view again.

### 3. The rows of a file

The check calculates balances of rows that are not saved yet. `check.rs` loads the percentages and the setting with the accounts, and one Rust function gives the interest of a payment. `values`, `bank_balances` and the balance after the import use it for the tracking side of a planned transfer from an on-budget account. A test compares it with the view for random amounts and percentages, and the randomised test compares the balance after the import in the check with the balance after importing.

### 4. API

`Account` has `interest`: a list of `{ "from": "2026-01-01", "percent": "30" }`, sorted by date. A change of an account replaces the whole list, like `keywords`, under the same version check. `percent` is a text, as amounts are, so no floating-point number is involved. `GET /accounts/{id}/repayments` gives the list of repayments with `paid`, `interest` and `repaid`.

### 5. Page of the account

Below "Regular repayments", when it is on, rows with a percentage and a date, and a button to add one. The first starts with the opening date. The notice about interest that counts twice uses the value updates that the page already loads. It is shown only while the percentages have unsaved changes, because a yearly correction is also a value update with the reason interest and is right.

The list of repayments is read-only and links nowhere: the transfer is changed on the Transactions page.

### 6. Interest stays out of costs

Interest of a loan recorded as a value update is in "Investments and interest" and not in costs, and the balance of a month already has the whole payment. Calculated interest follows the same rule, so both ways to record interest give the same dashboard.

## Risks / Trade-offs

- [Interest entered by hand counts twice after a percentage is entered] → The page says so with the number and the sum while the user edits, and the value updates can be deleted below. A percentage from a later date avoids it as well.
- [An extra repayment is all repayment, but gets interest] → The documentation says to correct it with a value update of interest above zero, or with the yearly correction.
- [Changing an old percentage changes the debt of past years] → This is the purpose for a correction. The documentation says to add a percentage from a new date for a new year.
- [A new query forgets the view] → The randomised test compares the balances of the accounts, the dashboard and the check with a model that has percentages.
- [The previous version of the app cannot open the database] → As with every migration, the app makes a backup before it.
