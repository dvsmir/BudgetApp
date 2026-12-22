# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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

### Requirement: Amounts add up
For every month and currency, the funds at the end SHALL equal the funds at the end of the previous month plus income, minus costs, minus repayments, plus transfers and opened accounts. The funds after all recorded months SHALL equal the sum of the balances of all on-budget accounts in that currency, including archived ones.

#### Scenario: Compare with the accounts
- **WHEN** no entry has a date after the current month
- **THEN** the funds of the current month equal the total of the funds shown above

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
