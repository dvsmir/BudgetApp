# Proposal

## Why

The household wants to see how its wealth develops and why, and what is left of each month. The dashboard has most of these numbers, but not the answers. Funds, debts and assets are never added up, so wealth is nowhere to be seen. The graph has only the funds. What made wealth change is spread over the table of months and "Investments and interest", which shows only whole years. A month has no overview of its own, because choosing one changes only the lists by category.

The change serves the questions of wealth and cash flow, and shows both in the same way for the year and for one month. Income, costs and repayments keep their meaning and amounts.

## What Changes

The dashboard stays one page, with three sections. The agreed mockup is linked in design.md.

- **Now** gets a fourth part, wealth: available money plus assets minus debts, with its change in this month and in this year.
- **The year** starts with three graphs side by side: wealth, balance (income, costs, repayments and what is left of each month) and available money.
- **Why wealth changed**, for the year: income less costs, interest and dividends, interest on debts, fees, market changes, and where needed exchanged money, opened accounts and money on its way. They explain the whole change.
- **By account** below it replaces the section "Investments and interest". It has the same amounts, also for a month, and a row for available money, so that its total is the wealth. The column Result is dropped, because the reasons above the table show it. An opening balance gets a column of its own and is no longer part of Start.
- **One month** becomes a section of its own, with why wealth changed, the cash flow and the lists by category. One month is always chosen, at first the current one. The lists of the year stay visible.
- **The cash flow of a month** goes from income to what is left, and from there to the change of available money. Borrowed money has a line of its own after what is left. It is not income and does not change wealth.
- The lists are in the order income, costs, repayments. Repayments get a color of their own.
- Funds are shown as "Available" and the column Balance as "Left".
- The dashboard uses the width of large screens. Other pages stay as they are.

### Out of scope

- What an asset cost, and how much of it the household owns after the loan for it. This needs new data and is a change of its own.
- Counting interest and dividends of tracking accounts in what is left of a month. They stay in the account, so they are shown under wealth.
- Marking bank costs of on-budget accounts. They are an expense category like any other.
- A total over several currencies.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dashboard`: wealth now, over the year and in a month with its reasons, graphs of wealth and balance, a section for one month, and the table by account in place of "Investments and interest".

## Impact

- Server: `dashboard.rs` and the API description. `GET /dashboard` gets the wealth and the details of each month, and loses `investments`. Only the web app uses it.
- Web app: `DashboardScreen.tsx`, the graphs, the styles and their tests.
- Docs: `README.md`, `docs/development.md`, `docs/import.md`, `docs/configuration.md` and `docs/style.md`.
- Existing data: no migration and nothing to enter.
