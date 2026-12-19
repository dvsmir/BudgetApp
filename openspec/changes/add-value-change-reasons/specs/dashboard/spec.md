# Spec Delta

## MODIFIED Requirements

### Requirement: Dashboard on a phone
The dashboard SHALL work on a screen 360 pixels wide. Only the table of months and the table of investments and interest MAY scroll sideways within their frames, and the names of the months and of the accounts SHALL stay visible while they do.

#### Scenario: Scroll the table
- **WHEN** a user on a phone scrolls the table to the column with the funds
- **THEN** the name of each month is still visible, and the rest of the page does not move

#### Scenario: Scroll the investments
- **WHEN** a user on a phone scrolls the table of investments and interest to the column End
- **THEN** the name of each account is still visible, and the rest of the page does not move

## ADDED Requirements

### Requirement: Investments and interest
The dashboard SHALL have a section for the viewed year that lists, per currency, each tracking account with entries in that year or a balance other than zero at its start or end, archived ones included. Each row SHALL show Start, In/out, Interest, Dividends, Costs, Market change, End and Result. A currency SHALL have a total row. Without such accounts in a year, the section SHALL NOT be shown.

#### Scenario: Savings in a year
- **WHEN** "Savings" had 5000.00 EUR at the end of 2025, and in 2026 received 1000.00 from "Joint EUR", earned interest of +148.20 and paid costs of -12.00
- **THEN** its row for 2026 shows Start 5000.00, In/out +1000.00, Interest +148.20, Costs -12.00, End 6136.20 and Result +136.20

#### Scenario: A loan
- **WHEN** "Mortgage" had -180000.00 EUR at the end of 2025, and in 2026 received payments of 9360.00 and interest of -3720.00
- **THEN** its row shows Start -180000.00, In/out +9360.00, Interest -3720.00, End -174360.00 and Result -3720.00

#### Scenario: Year without tracking accounts
- **WHEN** a year has no tracking account with entries or a balance
- **THEN** the dashboard has no section for investments and interest

### Requirement: Columns of investments and interest
Start SHALL be the balance at the end of the previous year, or the opening balance when the account was opened in the viewed year. In/out SHALL be the sum of the account's sides of transfers in the year. Interest, Dividends, Costs and Market change SHALL be the sums of its value updates of the year with that reason. Result SHALL be the sum of these four. The section SHALL show the whole year, also when a month is chosen for the lists.

#### Scenario: Opened this year
- **WHEN** "Brokerage" was opened on 2026-03-01 with 2000.00 USD
- **THEN** its row for 2026 shows Start 2000.00

#### Scenario: Earlier value updates
- **WHEN** a value update of +800.00 was recorded before value updates had reasons
- **THEN** it is shown under Market change

#### Scenario: A month chosen
- **WHEN** the user chooses February for the lists by category
- **THEN** the section still shows the amounts of the whole year

### Requirement: Investments and interest add up
For each row, End SHALL equal Start plus In/out plus Result, and End SHALL equal the account's balance at the end of the viewed year. The total row of a currency SHALL be the sum of its rows in each column. Amounts in different currencies MUST NOT be added together or converted.

#### Scenario: Compare with the account
- **WHEN** a user views the current year and no entry of "Brokerage" has a later date
- **THEN** End of "Brokerage" equals its balance shown under assets now

### Requirement: Value updates stay outside the cash flow
Interest, dividends, costs and market changes in tracking accounts SHALL NOT change income, costs, funds or the lists by category of the dashboard, nor anything in the budget. They SHALL appear only in the section for investments and interest.

#### Scenario: Dividend on stocks
- **WHEN** a dividend of +40.00 USD is recorded in "Brokerage USD"
- **THEN** USD income, costs and funds of the month do not change, and the Dividends of "Brokerage USD" rise by 40.00
