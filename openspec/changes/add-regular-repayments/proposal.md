# Proposal

## Why

A repayment of a mortgage or a car credit is not a cost, because the debt shrinks by the same amount. Still, the household has to pay it every month and cannot spend that money. With all transfers left out of income and costs, the dashboard shows whether the household gets richer or poorer, but not what is left of the income of a month. The two questions need two amounts.

## What Changes

- A tracking account has a setting **Regular repayments**, off by default. It is meant for debts that must be paid, such as a mortgage, and not for investments or money borrowed from family.
- The dashboard gets a column **Repayments** between Costs and Balance: money that went from on-budget accounts to accounts with this setting. The column is there only in years with such money.
- Balance becomes income minus costs minus repayments, which is the real cash flow of the month.
- The column Transfers has the other transfers. Money that comes from an account with the setting, such as a new part of a loan, is there and never income.
- A list **Repayments** beside income and costs by category shows them per account, with the average per month.
- The configuration file gets the column `Repayments`.
- The documentation describes how to record a mortgage: the whole payment as a transfer, sorted by a keyword of the loan account, and the interest as a value change of the loan.

### Out of scope

- Dividing a payment into interest and repayment by itself.
- A graph of the wealth over time.
- Any change to the budget. A transfer uses the money of its category there, as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `accounts`: the setting of a tracking account.
- `dashboard`: the column and the list of repayments, and the balance.
- `configuration-file`: the column `Repayments`.

## Impact

- Server: a migration with one column of `accounts`, `server/src/accounts.rs`, `server/src/dashboard.rs`, `server/src/configuration.rs` and the API description.
- Web app: the page of an account, the dashboard and their tests.
- Docs: `docs/configuration.md`, `docs/import.md` and `docs/development.md`.
- Builds on `keep-transfers-out-of-income`, `add-configuration-file` and `unify-settings-page`, which have to be archived before this change is.
