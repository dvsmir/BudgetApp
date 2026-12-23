# Proposal

## Why

A bank writes one amount for a mortgage payment, although a part of it is interest and only the rest lowers the debt. The app takes the whole payment off the debt, so the debt looks too low until someone enters the interest by hand, every month. Interest that is an estimate also ends up in the ledger as entries that no bank ever wrote, and correcting the estimate means deleting and entering each of them again.

The household knows roughly which part of a payment is interest. When the account holds that percentage, the ledger can keep only the real payments, and the app can calculate the split.

The change serves the question of wealth: debts are right without monthly work, and the interest shows why wealth changed. Cash flow stays the same, because the whole payment still leaves the bank account. Costs stay the same, because the interest of a loan is shown in "Investments and interest", as now.

## What Changes

- A tracking account with regular repayments can have **interest percentages**, each valid from a date, such as 30% from 2026-01-01 and 29.5% from 2027-01-01.
- The interest of each payment is calculated from the payment and the percentage valid on its date. It is **never saved as an entry**. The ledger has only the transfer.
- The balance of the account, everywhere it is shown or used, counts the calculated interest. That includes debts on the dashboard, the value that a user states, and the balances in the check of an import.
- "Investments and interest" on the dashboard counts it in the column Interest.
- The page of the account lists its repayments, each with what was paid, the interest and what was repaid.
- Changing a percentage changes all payments it is valid for at once. A percentage from a later date leaves the earlier payments as they are.
- While percentages are edited, the page says when interest is also recorded by hand from that date on, because both would count.
- The configuration file gets the column `Interest`.
- The documentation recommends the percentage for a mortgage, with a yearly correction from the bank's overview.

### Out of scope

- Calculating interest from an interest rate, the remaining debt and a schedule of repayments.
- A percentage of its own for one payment, such as an extra repayment without interest. It is corrected with a value update.
- Splitting repayments on the dashboard, or counting the interest of a loan as costs.
- Deleting interest that was recorded by hand. The user does that on the page of the account.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `accounts`: the percentages, the calculated interest, the balance of a tracking account and the list of repayments.
- `dashboard`: calculated interest in "Investments and interest".
- `transaction-import`: calculated interest in the balances of the check and in value rows.
- `configuration-file`: the column `Interest`.

## Impact

- Server: a migration with a table for the percentages and a view of the ledger with the calculated interest; `accounts.rs`, `dashboard.rs`, `ledger.rs`, `configuration.rs`, `import/check.rs` and `import/mod.rs`; the API description.
- Web app: the page of an account and the tests.
- Docs: `docs/import.md`, `docs/configuration.md` and `docs/development.md`.
- Existing data: nothing changes until a user enters a percentage.
