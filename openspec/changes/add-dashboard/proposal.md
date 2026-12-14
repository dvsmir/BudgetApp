# Proposal

## Why

The app shows balances, budgets and entries, but not how the year is going. The household follows that in a spreadsheet with one page per year: what there is, what came in and went out each month, and for what. The dashboard brings this overview into the app, always up to date, so the spreadsheet is no longer needed for it.

## What Changes

- Add a **Dashboard** and make it the first page. The budget moves to its own place in the menu.
- Show what there is now: funds, debts and assets, with totals per currency and the balance of every account.
- Show one year at a time, with a table of all months: income, costs, balance, exchange and funds at the end of the month, and totals for the year.
- Show the funds over the year in a graph for each currency, all with the same months.
- Show income and costs by category for the year or for one month, next to the average per month.
- Keep currencies apart. Nothing is converted, and a currency appears only where it was used.
- On the dashboard, count money that leaves the funds for a debt or an asset as a cost, such as a mortgage payment or an investment, and money that comes back as income. Currency exchange and moves between the household's own funds count as neither. Income and spending elsewhere in the app do not change.

### Out of scope

- Converting amounts to one currency, exchange rates, and one net worth for everything.
- Comparing years, and graphs over more than a year.
- Charts of debts and assets over time.
- Choosing what the dashboard shows.
- Importing the spreadsheet.

## Capabilities

### New Capabilities

- `dashboard`: The overview of a year: current funds, debts and assets, income and costs by month and category, and the development of the funds, separately for each currency.

### Modified Capabilities

- `budget`: The app no longer opens on the budget.
- `transfers`: Names the dashboard as the one place where transfers to and from debts and assets are part of income and costs.

## Impact

- **Order**: Needs `restyle-and-navigation`, which provides the style, the menu and the address `/budget`.
- **Data**: No change. Everything is calculated from existing entries, so past months are complete from the first day.
- **API**: One new request under `/api/v1` for the dashboard of a year.
- **Web app**: A new page, the first one in the menu.
- **Dependencies**: None added. The graphs are drawn by the app itself.
