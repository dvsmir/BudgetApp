# Proposal

## Why

The Trends page says what the household earned and spent in all years, but only as single numbers. The dashboard has income and costs by category and repayments by account, but only for one year at a time. To see whether groceries became more expensive, which category made a year expensive, or whether the income kept up, the user has to open each year and compare from memory.

The change serves the questions of costs and cash flow: what made the household poorer, and how did income, costs and repayments change over the years? It only shows amounts: wealth, income, costs, repayments and the cash flow stay as they are.

## What Changes

- **Income by year, costs by year and repayments by year**, three new sections at the end of the Trends page, after pay by year. For each currency they have a table with the years as columns. The rows are the income categories, the expense categories in their groups, and the accounts with regular repayments, each with a sum of everything.
- **Two views**: the totals of each year, and the average per month. A year that is not over, or that was recorded only in part, can be compared fairly only by its average. The view of averages also shows how much each row changed since the year before.

### Out of scope

- Pages of their own, graphs, and links from or to the tables.
- What is left of the income by year. The table of growth has the income less costs.
- Tags and other transfers by year.
- Changes in percent, correction for inflation, and forecasts.
- Joining categories that have different names in different years.
- Showing what a group was in the past. Categories are in the groups that they have now.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `trends`: sections that compare income, costs and repayments over all years, as totals and as averages per month.

## Impact

- Server: a new module, whose result is part of `GET /api/v1/trends`. The number of months of an average is shared with the dashboard, whose answers stay the same.
- Web app: three sections on the Trends page.
- Docs: `README.md`, `docs/development.md` and `api/openapi.json`.
- Existing data: no migration and nothing to enter.
