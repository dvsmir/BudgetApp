# Proposal

## Why

The dashboard counts money from a tracking account as income and money to one as costs. Borrowing from family then looks like earning, and repaying a loan or investing looks like spending. A transfer only moves the household's own money or debt, so it is neither, on the dashboard as in the rest of the app.

## What Changes

- **BREAKING** No transfer counts as income or costs on the dashboard, whatever the types and currencies of its two accounts. Mortgage repayments, investments, and loans received and repaid leave income, costs and balance.
- The column **Exchange** becomes **Transfers**. It shows what all transfers together change in the funds of a currency in a month, so the funds still add up.
- The lists by category have only income and spending. A transfer is in neither list, also when it has a category.
- Averages per month start from the first income or spending in the ledger, not from a transfer.
- In the API, `exchange` of the dashboard becomes `transfers`, and an entry of the lists always has a `categoryId` and no `accountId`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dashboard`: income and costs without transfers, and a column for all transfers.
- `transfers`: the exception for the dashboard is removed.

## Impact

- Server: `server/src/dashboard.rs`, the API description and the API tests.
- Web app: `web/src/screens/DashboardScreen.tsx` and its tests.
- Docs: "How the dashboard is calculated" in `docs/development.md`.
- No change to the database or the budget. Interest of a mortgage counts as costs when it is entered as an expense.
