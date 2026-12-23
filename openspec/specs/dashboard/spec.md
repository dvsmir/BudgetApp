# dashboard Specification

## Purpose

Shows how the household's year is going: what there is now, what came in and went out each month and for what, and how the funds develop, separately for each currency.

## Requirements

### Requirement: Dashboard is the first page
The web app SHALL open on the dashboard, with the current year, and the dashboard SHALL be the first page in the main menu. The chosen year and month SHALL be part of the address.

#### Scenario: Open the app
- **WHEN** a logged-in user opens the app
- **THEN** it shows the dashboard of the current year

#### Scenario: Go back to a year
- **WHEN** a user views February 2025 on the dashboard, opens an account and goes back
- **THEN** the dashboard shows February 2025 again

#### Scenario: No account yet
- **WHEN** a user opens the app while no account exists
- **THEN** the dashboard leads to adding the first account

### Requirement: What there is now
The dashboard SHALL show the current balances in three parts, whatever year is viewed: funds are all on-budget accounts, debts are tracking accounts below zero, and assets are tracking accounts above zero. Each part SHALL list its accounts and show one total per currency. Archived accounts are listed only while their balance is not zero.

#### Scenario: Three parts
- **WHEN** the household has 12000.00 EUR in two on-budget accounts, a mortgage of -120000.00 EUR and a house of 215000.00 EUR
- **THEN** funds are 12000.00 EUR, debts -120000.00 EUR and assets 215000.00 EUR

#### Scenario: Assets in two currencies
- **WHEN** there are assets of 18500.00 EUR and 4500000.00 RUB
- **THEN** both totals are shown, and nothing is converted

#### Scenario: Debt is paid off
- **WHEN** the balance of a tracking account reaches zero
- **THEN** it is in neither debts nor assets

#### Scenario: Look at an account
- **WHEN** a user chooses an account on the dashboard
- **THEN** the page of that account opens

### Requirement: One year at a time
The dashboard SHALL show one calendar year and let the user go to the previous and next year, from the year of the first entry to the current year, or to the year of the latest entry if that is later.

#### Scenario: Previous year
- **WHEN** the first entry is from 2025 and a user goes back from 2026
- **THEN** the dashboard shows 2025 and offers no earlier year

### Requirement: Month by month
The dashboard SHALL show a table with a row for each month of the year and, per currency, income, costs, balance, transfers and the funds at the end of the month. Balance is income minus costs and minus repayments. The table SHALL start with the funds at the end of the previous year and end with the totals of the year. Each currency has its own line in a row.

#### Scenario: A month
- **WHEN** January starts with 1000.00 EUR and has income of 3000.00 EUR, expenses of 800.00 EUR and a refund of 50.00 EUR
- **THEN** its EUR line shows income 3000.00, costs -750.00, balance 2250.00 and funds 3250.00

#### Scenario: What is left of a month
- **WHEN** a month has income of 3000.00 EUR, costs of 1900.00 EUR and repayments of 780.00 EUR
- **THEN** its balance is 320.00 EUR

#### Scenario: Change an old entry
- **WHEN** a user changes an expense of last March from 20.00 to 30.00 EUR
- **THEN** the costs of March and the funds of March and of every later month change by 10.00 EUR

#### Scenario: Month that has not started
- **WHEN** a user views the current year in August and September has no entries
- **THEN** September is listed without amounts

### Requirement: Income and costs of the year
On the dashboard, income SHALL be all income lines, and costs SHALL be expense lines minus refund lines. Each counts in the month and the currency of its account. Transfers, opening balances and value updates are neither.

#### Scenario: Mortgage payment
- **WHEN** the user transfers 780.00 EUR from a bank account to the tracking account "Mortgage" in March
- **THEN** March shows transfers of -780.00 EUR, and its income and costs do not change

#### Scenario: Sell an investment
- **WHEN** the user transfers 500.00 EUR from the tracking account "Brokerage" to a bank account
- **THEN** the month shows transfers of 500.00 EUR, and its income and costs do not change

#### Scenario: An asset gains value
- **WHEN** the value of "Brokerage" is updated by +800.00 EUR
- **THEN** income, costs and funds do not change

#### Scenario: Other totals stay
- **WHEN** a mortgage payment of 780.00 EUR is in March
- **THEN** the income and costs of March on the dashboard equal the income and spending totals of the Transactions page for March

### Requirement: Transfers are neither income nor cost
A transfer MUST NOT count as income or costs, whatever the types and currencies of its two accounts, and also when it has a category. The effect on the funds of a currency in a month of all transfers that are not repayments SHALL be shown as transfers.

#### Scenario: Exchange euros for rubles
- **WHEN** the user exchanges 650.00 EUR for 60000.00 RUB in January between on-budget accounts
- **THEN** January shows transfers of -650.00 EUR and 60000.00 RUB, and income and costs do not change

#### Scenario: Move to savings
- **WHEN** the user transfers 500.00 EUR between two on-budget accounts on one day
- **THEN** no amount in the table changes

#### Scenario: Money arrives in the next month
- **WHEN** 500.00 EUR leaves one on-budget account on January 31 and arrives in another on February 2
- **THEN** transfers are -500.00 EUR in January and 500.00 EUR in February

#### Scenario: Borrow and repay
- **WHEN** the tracking account "Family loan", without regular repayments, lends 200000.00 RUB to an on-budget account in May, and 50000.00 RUB is repaid in June
- **THEN** transfers are 200000.00 RUB in May and -50000.00 RUB in June, and neither month has income, costs or repayments from it

### Requirement: Accounts opened during the year
When an on-budget account with an opening balance other than zero was opened in the viewed year, the table SHALL show these balances in a column of their own. In other years it MUST NOT have this column.

#### Scenario: First year in the app
- **WHEN** the household opens its accounts in December 2026 with 12000.00 EUR in total
- **THEN** December shows 12000.00 EUR as opened and no income from it

#### Scenario: Next year
- **WHEN** the user views 2027, in which no account was opened
- **THEN** the table has no such column, and 2027 starts with the funds at the end of 2026

### Requirement: Amounts add up
For every month and currency, the funds at the end SHALL equal the funds at the end of the previous month plus income, minus costs, minus repayments, plus transfers and opened accounts. The funds after all recorded months SHALL equal the sum of the balances of all on-budget accounts in that currency, including archived ones.

#### Scenario: Compare with the accounts
- **WHEN** no entry has a date after the current month
- **THEN** the funds of the current month equal the total of the funds shown above

### Requirement: Only currencies in use
A currency SHALL appear in a year only if it has entries in on-budget accounts in that year, or funds at its start. In a row of the table, it SHALL appear only if the month has such entries or funds at its end. Amounts in different currencies MUST NOT be added together or converted.

#### Scenario: Currency without entries
- **WHEN** the household never used dollars
- **THEN** USD is nowhere on the dashboard

#### Scenario: Dollars for a trip
- **WHEN** dollars were bought in March 2025, spent in June, and the rest was exchanged back in October
- **THEN** the USD line is in the rows from March to October 2025 and in the totals, and 2026 has no USD

#### Scenario: Quiet month
- **WHEN** 180.00 USD is left and August has no dollar entries
- **THEN** August has a USD line with funds of 180.00

### Requirement: Graph of the funds
The dashboard SHALL show a graph of the funds at the end of each month for each currency in use in that year. All graphs SHALL have the same months below each other and their own scale that includes zero. Pointing at a month, or choosing it with the keyboard, SHALL show the funds and their change in that month for all currencies.

#### Scenario: Two currencies
- **WHEN** a year has funds of about 12000 EUR and 50000 RUB
- **THEN** there are two graphs, one for each currency, and both use their full height

#### Scenario: Point at a month
- **WHEN** a user points at June in one of the graphs
- **THEN** June is marked in all graphs, with its funds and change in each currency

#### Scenario: Current year
- **WHEN** a user views the current year in August and later months have no entries
- **THEN** the lines end in August

#### Scenario: Account in the red
- **WHEN** the funds are -200.00 EUR at the end of a month
- **THEN** the line goes below a visible zero line

### Requirement: Income and costs by category
The dashboard SHALL list income and costs by category, per currency, with the total and a bar for comparison, largest first. Transfers MUST NOT be in these lists, also when they have a category. The sums SHALL equal the income and costs in the table.

#### Scenario: Costs of the year
- **WHEN** a year has 6000.00 EUR in "Groceries", 9360.00 EUR transferred to "Mortgage", and refunds of 100.00 EUR in "Groceries"
- **THEN** costs list "Groceries" with 5900.00 and a total of 5900.00 EUR

#### Scenario: More refunds than expenses
- **WHEN** a category has expenses of 20.00 EUR and refunds of 50.00 EUR
- **THEN** it is listed with -30.00 EUR and without a bar

### Requirement: Look at one month
The user SHALL be able to choose a month for the lists by category, from the list of months or in the table. The month SHALL then be marked in the table and in the graphs. Categories that have an amount only in other months of the year SHALL stay in the list, at the end.

#### Scenario: Expensive February
- **WHEN** a user chooses February in the table
- **THEN** the lists show the amounts of February, largest first, next to the monthly average of the year

#### Scenario: Back to the year
- **WHEN** the user then chooses the whole year
- **THEN** the lists show the amounts of the year

### Requirement: Average per month
The lists by category and by account SHALL show the average per month of the viewed year. It is the amount of the year divided by the number of its months from the first month with income, costs or repayments in the ledger to the current month. For a past year, it is to December.

#### Scenario: Year in progress
- **WHEN** the ledger started last year and "Groceries" has 4800.00 EUR from January to August, which is the current month
- **THEN** its average is 600.00 EUR

#### Scenario: First year
- **WHEN** the first income and costs are in November and "Groceries" has 1200.00 EUR at the end of December
- **THEN** its average is 600.00 EUR

#### Scenario: Entries dated ahead
- **WHEN** the current month is August and there is a cost dated in October
- **THEN** the average is over the months to October

### Requirement: Amounts on the dashboard
The dashboard SHALL show EUR and USD with two decimals and RUB in whole rubles. It SHALL round only what is shown, not what it calculates with.

#### Scenario: Kopecks
- **WHEN** two months have costs of 100.50 RUB each
- **THEN** each month shows 101 and the year shows 201 RUB

### Requirement: Dashboard on a phone
The dashboard SHALL work on a screen 360 pixels wide. Only the table of months and the table of investments and interest MAY scroll sideways within their frames, and the names of the months and of the accounts SHALL stay visible while they do.

#### Scenario: Scroll the table
- **WHEN** a user on a phone scrolls the table to the column with the funds
- **THEN** the name of each month is still visible, and the rest of the page does not move

#### Scenario: Scroll the investments
- **WHEN** a user on a phone scrolls the table of investments and interest to the column End
- **THEN** the name of each account is still visible, and the rest of the page does not move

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
Start SHALL be the balance at the end of the previous year, or the opening balance when the account was opened in the viewed year. In/out SHALL be the sum of the account's sides of transfers in the year. Interest, Dividends, Costs and Market change SHALL be the sums of its value updates of the year with that reason, Interest with the calculated interest. Result SHALL be the sum of these four. The section SHALL show the whole year, also when a month is chosen for the lists.

#### Scenario: Opened this year
- **WHEN** "Brokerage" was opened on 2026-03-01 with 2000.00 USD
- **THEN** its row for 2026 shows Start 2000.00

#### Scenario: Earlier value updates
- **WHEN** a value update of +800.00 was recorded before value updates had reasons
- **THEN** it is shown under Market change

#### Scenario: A month chosen
- **WHEN** the user chooses February for the lists by category
- **THEN** the section still shows the amounts of the whole year

#### Scenario: Calculated and recorded interest
- **WHEN** "Mortgage" had -120000.00 EUR at the end of 2025, received 12000.00 in 2026 with interest of 30%, and has a value update of -50.00 with the reason interest
- **THEN** its row for 2026 shows Start -120000.00, In/out +12000.00, Interest -3650.00, End -111650.00 and Result -3650.00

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

### Requirement: Repayments of the year
Money that a transfer moves from an on-budget account to a tracking account with regular repayments SHALL count as repayments, in the month and the currency of the on-budget account, and not as costs. When the viewed year has repayments, the table SHALL show them in a column of their own, and otherwise it MUST NOT have this column. Money from such an account SHALL count as transfers.

#### Scenario: A mortgage and an investment
- **WHEN** "Mortgage" has regular repayments and "Brokerage" does not, and in March 780.00 EUR goes to "Mortgage" and 500.00 EUR to "Brokerage" from a bank account
- **THEN** March shows repayments of -780.00 EUR and transfers of -500.00 EUR, and its costs do not change

#### Scenario: A larger loan
- **WHEN** the bank pays 10000.00 EUR from "Mortgage" to a bank account in April
- **THEN** April shows transfers of 10000.00 EUR, and its income and repayments do not change

#### Scenario: Year without repayments
- **WHEN** no money went to an account with regular repayments in the viewed year
- **THEN** the table has no column for repayments, and the dashboard has no list of them

### Requirement: Repayments by account
When the viewed year has repayments, the dashboard SHALL list them by account, per currency, with the total, the average per month and a bar for comparison, largest first, for the year or the chosen month like the lists by category. The sums SHALL equal the repayments in the table.

#### Scenario: Two debts
- **WHEN** a year has 9360.00 EUR paid to "Mortgage" and 2400.00 EUR to "Car credit", both with regular repayments
- **THEN** the list has "Mortgage" with 9360.00, then "Car credit" with 2400.00, and a total of 11760.00 EUR

### Requirement: Calculated interest and the cash flow
The calculated interest of repayments SHALL lower wealth through the debt. It SHALL NOT change income, costs, repayments, transfers or funds of the dashboard, nor anything in the budget: repayments SHALL show the whole amount that was paid.

#### Scenario: A payment with interest
- **WHEN** 1000.00 EUR is paid in March from a bank account to "Mortgage" with interest of 30%
- **THEN** March shows repayments of -1000.00 EUR and no costs from it, and debts now are 700.00 EUR smaller than before the payment
