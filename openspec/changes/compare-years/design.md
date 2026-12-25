# Design

## Context

See proposal.md for motivation and specs/ for required behavior. `GET /trends` answers with everything the page shows. `average_months` in `dashboard.rs` decides by how many months an average of one year is divided. `YearsTable` in `TrendsScreen.tsx` shows years beside each other, with a link in the head of each year.

## Goals / Non-Goals

**Goals:** make it impossible for the table to disagree with the dashboard or with "Spent" at the top of the page.

**Non-Goals:** storing yearly amounts, and changing the answers of `GET /dashboard`.

## Decisions

### 1. Part of the answer of Trends

`GET /trends` gets `income`, `costs` and `repayments`, each a list by currency, from `server/src/by_year.rs`. All have the same form: the years, the sum, and groups with their rows. A row has the id of a category or an account. Income and repayments are in one group without an id. Every row has for each year `total`, `average` and `change`, and the total of all years. One query groups the entries by kind, currency, year and category or account, and the service calculates the rest. Both views are in the answer, so switching is immediate.

*Alternative:* a request of its own. Rejected because the page always shows the table, and one database transaction makes it fit "Spent".

### 2. One rule for the average

`average_months` becomes `AverageMonths`, which reads the first counted month and the latest on-budget entry once, and then gives the number of months of any year. The dashboard and the new module use it.

The average of a group or of all costs is its own total divided by the months, not the sum of rounded averages. It can differ from that sum by a few cents, as on the dashboard. `change` is the difference of the two averages that are shown, so that a user who checks it finds the same amount.

### 3. Totals first, changes only per month

The totals add up to "Spent", so they are shown first, with the total of all years as the last column. A change of totals would say that everything became cheaper until December, so only the view per month has changes. An average hides that some bills come once a year, and a text says so. Each section has the switch, and each switch is for all three sections and all currencies, so that income, costs and repayments can always be compared with each other. The choice is not kept, because it saves nothing and is one click.

### 4. The same years in all three tables

The tables of a currency start with the first year that has income, costs or repayments in it, also when one of them starts later. So the same year is at the same place in all three.

### 5. No links

The heads of the years are plain text here, unlike in the other tables of the page, and so are the amounts. The table is the end of the page and not a way to somewhere else.

## Risks / Trade-offs

- [A category that had another name in the spreadsheet looks as if it started or ended] → The table shows both rows, also archived ones, so the break is visible.
- [Moving a category to another group changes the sums of the group in past years] → That is wanted: years are only comparable with the same groups.
- [The answer of Trends takes longer] → The test with 50,000 entries keeps its limit of 200 ms.
