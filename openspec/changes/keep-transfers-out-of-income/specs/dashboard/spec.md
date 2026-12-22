# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Exchange is neither income nor cost`
- TO: `### Requirement: Transfers are neither income nor cost`

## MODIFIED Requirements

### Requirement: Month by month
The dashboard SHALL show a table with a row for each month of the year and, per currency, income, costs, balance, transfers and the funds at the end of the month. Balance is income minus costs. The table SHALL start with the funds at the end of the previous year and end with the totals of the year. Each currency has its own line in a row.

#### Scenario: A month
- **WHEN** January starts with 1000.00 EUR and has income of 3000.00 EUR, expenses of 800.00 EUR and a refund of 50.00 EUR
- **THEN** its EUR line shows income 3000.00, costs -750.00, balance 2250.00 and funds 3250.00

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
A transfer MUST NOT count as income or costs, whatever the types and currencies of its two accounts, and also when it has a category. The effect of all transfers together on the funds of a currency in a month SHALL be shown as transfers.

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
- **WHEN** the tracking account "Family loan" lends 200000.00 RUB to an on-budget account in May, and 50000.00 RUB is repaid in June
- **THEN** transfers are 200000.00 RUB in May and -50000.00 RUB in June, and neither month has income or costs from it

### Requirement: Amounts add up
For every month and currency, the funds at the end SHALL equal the funds at the end of the previous month plus income, minus costs, plus transfers and opened accounts. The funds after all recorded months SHALL equal the sum of the balances of all on-budget accounts in that currency, including archived ones.

#### Scenario: Compare with the accounts
- **WHEN** no entry has a date after the current month
- **THEN** the funds of the current month equal the total of the funds shown above

### Requirement: Income and costs by category
The dashboard SHALL list income and costs by category, per currency, with the total and a bar for comparison, largest first. Transfers MUST NOT be in these lists, also when they have a category. The sums SHALL equal the income and costs in the table.

#### Scenario: Costs of the year
- **WHEN** a year has 6000.00 EUR in "Groceries", 9360.00 EUR transferred to "Mortgage", and refunds of 100.00 EUR in "Groceries"
- **THEN** costs list "Groceries" with 5900.00 and a total of 5900.00 EUR

#### Scenario: More refunds than expenses
- **WHEN** a category has expenses of 20.00 EUR and refunds of 50.00 EUR
- **THEN** it is listed with -30.00 EUR and without a bar
