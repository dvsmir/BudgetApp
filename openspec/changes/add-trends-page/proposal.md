# Proposal

## Why

The app now has entries of several years, but every page shows one year at most. The household cannot see how its wealth developed since the first entry, whether it grows faster or slower than before, or how gross pay and taxes changed from year to year. It would have to open each year and compare from memory.

The change serves the question of wealth: does it grow, and why? The totals also answer the question of costs for the whole period. The part about pay serves none of the three questions directly. It explains the income behind them, as the Deductions page does for one year. No amount of another page changes.

## What Changes

- A new page **Trends**, with its own place in the menu. It is about development over the years, so it is mostly graphs, and does not repeat the dashboard with larger totals. Everything is per currency.
- **Totals** of the whole period at the top: what was earned, taxed and spent, and as a single number what the 30% ruling saved. This saving is an estimate of the income tax that would have been due on the tax-free part of the pay, which the payslips say. It changes no other amount.
- **Wealth over time**: one graph from the first year to the last, by month, with available money and assets above zero, debts below it, and wealth as the line of all three together.
- **Growth by year**: a graph of how much wealth grew in each year, and a small graph for each reason, such as income less costs, interest on debts or market changes. Opened accounts are not growth, because their money was there before. They are shown apart.
- **Pay by year**, from gross to net, for each source of the Deductions page: a graph of what the gross pay became (net, taxes, pension, commissions, other), and the share that was deducted. Money without a payslip is part of the graph, so that a year with missing payslips does not look like a year with less pay.
- A **table with the years as columns** below the graphs of growth and of pay, with every amount. A year leads to the dashboard or the Deductions page of that year.
- Years have their totals. A year that is not over is marked "so far".
- On narrow phones the menu shows Settings as a symbol, because six words do not fit on one line.

### Out of scope

- Income, costs, repayments and categories by year. Costs are only in the totals, and income less costs is a reason of growth.
- The saving of the 30% ruling by year.
- An estimate for years without payslips. The app does not know what was tax-free then.
- Other effects of the 30% ruling: on savings and investments (box 3), pension, unemployment benefits and allowances that depend on income.
- Averages per month, comparing the same months of each year, and forecasts.
- One wealth over all currencies. "Combined" means available money, assets and debts together in one currency.
- Choosing a range of years. The page always covers everything that is recorded, so its titles name no years.

## Capabilities

### New Capabilities

- `trends`: the page about several years: totals of the whole period with what the 30% ruling saved, wealth over time, its growth and reasons by year, and pay from gross to net by year.

### Modified Capabilities

- `web-app`: the main menu has a place for Trends, and Settings is a symbol on narrow phones.

## Impact

- Server: a new module and `GET /api/v1/trends`, and a table of Dutch income tax rates by year. It needs new rates once a year. `wealth.rs` and `deductions.rs` are rearranged so that both pages use the same rules. Existing answers stay the same.
- Web app: a new screen, a plot component shared with the dashboard, two more chart colors, the menu, and their tests.
- Docs: `README.md`, `docs/development.md`, `docs/deductions.md` and `docs/style.md`.
- Existing data: no migration and nothing to enter.
