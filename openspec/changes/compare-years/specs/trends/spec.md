# Spec Delta

## ADDED Requirements

### Requirement: Income, costs and repayments by year
After pay by year, the page SHALL have the sections "Income by year", "Costs by year" and "Repayments by year", in this order. Each SHALL have a table for each currency with entries of its kind, and SHALL NOT be there without any. The tables SHALL have no links. No line SHALL separate these sections from each other or from pay by year.

#### Scenario: Order at the end of the page
- **WHEN** a household has income, costs and repayments
- **THEN** the page ends with pay, income, costs and repayments by year

#### Scenario: No repayments
- **WHEN** no money ever went to an account with regular repayments
- **THEN** the page ends with costs by year

### Requirement: Income by year
Income SHALL mean the same as on the dashboard: what arrived in on-budget accounts, by income category, without what was deducted before.

#### Scenario: Salary and bonus
- **WHEN** 36000.00 EUR of "Salary" and 1200.00 of "Bonus" arrived in 2025
- **THEN** 2025 has a row with each amount, and all income is 37200.00

### Requirement: Repayments by year
Repayments SHALL mean the same as on the dashboard: money from on-budget accounts to accounts with regular repayments, by account, with their whole amounts. Money from such an account and other transfers MUST NOT count.

#### Scenario: Two debts
- **WHEN** 9360.00 EUR went to "Mortgage" and 2400.00 to "Car credit" in 2025, both with regular repayments, and 500.00 to "Savings"
- **THEN** 2025 has 9360.00 and 2400.00, and all repayments are 11760.00

### Requirement: Costs by year
Costs SHALL mean the same as on the dashboard: expenses minus refunds, by category. Transfers MUST NOT count, also when they have a category or are regular repayments.

#### Scenario: Refunds and transfers
- **WHEN** a year has 6000.00 EUR of expenses and 100.00 of refunds in "Groceries", and 9360.00 EUR transferred to "Mortgage" with the category "Housing"
- **THEN** "Groceries" has 5900.00 in that year, and the transfer is not in the table of costs

#### Scenario: More refunds than expenses
- **WHEN** a category has expenses of 20.00 EUR and refunds of 50.00 EUR in a year
- **THEN** it has -30.00 in that year

#### Scenario: Costs in two currencies
- **WHEN** "Groceries" has 5900.00 EUR and 120000.00 RUB in 2025, and USD has only an opening balance
- **THEN** there is a table of EUR with 5900.00 and one of RUB with 120000, and none of USD

### Requirement: Years and rows of the tables
The columns SHALL be the years from the first one with income, costs or repayments in the currency to the last year of the page, the same in the three tables of a currency. The rows SHALL be the categories or accounts with an amount in any year, also archived ones, and the sum of all. A year without costs in a row SHALL be shown as empty and not left out.

#### Scenario: Category that is no longer used
- **WHEN** the archived category "Childcare" has costs only in 2022 and 2023
- **THEN** it has a row with amounts in 2022 and 2023 and no amount in later years

#### Scenario: Repayments start later
- **WHEN** a currency has income since 2022 and repayments since 2025
- **THEN** the table of repayments also starts with 2022, without amounts until 2025

#### Scenario: Year between
- **WHEN** a currency has costs in 2022 and 2024 but none in 2023
- **THEN** 2023 is a column without amounts between them

### Requirement: Groups of the costs
The rows of costs SHALL have the groups and the order that the user gave the expense categories, with a sum for each group, with categories without a group at the end. Each category SHALL count in the group it has now, in all years. A currency whose categories have no group SHALL have no sums of groups.

#### Scenario: Sum of a group
- **WHEN** the group "Food" has "Groceries" with 5900.00 EUR and "Going out" with 1300.00 EUR in 2025
- **THEN** the row "Food" has 7200.00 in 2025

#### Scenario: Category moves to another group
- **WHEN** a user moves "Going out" from "Food" to "Fun"
- **THEN** its costs of all years count in "Fun", and the sum of all costs does not change

### Requirement: Totals of the years
At first, the tables SHALL show the totals of the years, and a last column with the total of all years. The rows SHALL add up to their groups and to the sum of all. The sum of a year SHALL equal the income, costs or repayments of its dashboard, and the costs of all years SHALL equal what was spent in the totals of the page. A text SHALL say that the current year is better compared per month.

#### Scenario: Check the sums
- **WHEN** the dashboard has costs of 41000.00 EUR in 2025, and the totals say that 330000.00 EUR was spent
- **THEN** all costs are 41000.00 in 2025, and 330000.00 in all years

### Requirement: Averages of the years
Each of the three sections SHALL have a switch that changes all of their tables between the totals and the average per month. The average SHALL be the one of the dashboard: the amount of the year divided by its months from the first month with income, costs or repayments in the ledger to the current month, or to December for a past year.

#### Scenario: One switch for all
- **WHEN** the user chooses the averages at the costs
- **THEN** income and repayments also show averages

#### Scenario: Year in progress
- **WHEN** it is August 2026, and "Groceries" has 6000.00 EUR in 2025 and 4800.00 EUR in 2026
- **THEN** per month it has 500.00 in 2025 and 600.00 in 2026

#### Scenario: First year is not complete
- **WHEN** the first income and costs are in November 2022 and "Groceries" has 1200.00 EUR until the end of December
- **THEN** per month it has 600.00 in 2022

### Requirement: Change of an average
In the view "Months average", the last column SHALL show for each row how the average of the current year differs from that of the year before, with a sign. The view of totals MUST NOT show such a change, because the current year is not over. When the table does not have the year before, there SHALL be no such column.

#### Scenario: Groceries became more expensive
- **WHEN** "Groceries" has 500.00 EUR per month in 2025 and 600.00 in 2026, which is the current year
- **THEN** its change is +100.00

#### Scenario: Entries dated ahead
- **WHEN** it is December 2026 and there is an expense of January 2027
- **THEN** the change is still from 2025 to 2026

#### Scenario: First year
- **WHEN** the income, costs and repayments of a currency start in the current year
- **THEN** its tables have no column for the change

## MODIFIED Requirements

### Requirement: Trends page
The web app SHALL have a Trends page about all years from the first entry to the current year, or to the year of the latest entry if that is later. It SHALL always cover all of them, without a choice of years, and its titles SHALL name no years. It SHALL have the sections totals, wealth over time, growth by year, pay by year, income by year, costs by year, and repayments by year, in this order.

#### Scenario: Several years
- **WHEN** it is December 2026, the first entry is of January 2022, and a user opens the Trends page
- **THEN** it shows 2022 to 2026 without choosing anything, under the title "Trends"

#### Scenario: Year without entries
- **WHEN** a currency has entries in 2022 and 2024 but none in 2023
- **THEN** 2023 is shown between them, with the wealth unchanged and no growth

#### Scenario: Only one year
- **WHEN** all entries are of the current year
- **THEN** the page shows that year, and says that more years will appear beside it

#### Scenario: No account yet
- **WHEN** a user opens the page while no account exists
- **THEN** it leads to adding the first account

### Requirement: Only totals of years
Amounts of a year SHALL be totals of the whole year, or of its part until now, except in the view "Months average" of income, costs and repayments. The current year and later ones SHALL be marked "so far" in words in the graphs and tables. The page MUST NOT estimate what a year will become.

#### Scenario: Year in progress
- **WHEN** a user opens the page in August 2026
- **THEN** 2026 has its totals until now, is marked "so far", and other years have their whole totals

### Requirement: Trends page on every screen
The page SHALL work from 360 pixels wide. Only its tables MAY scroll sideways within their frames, and the names of the rows SHALL stay visible while they do. A table that does not fit SHALL show its last columns first. On wide screens it SHALL use the width of the window up to 2400 pixels, with the graphs of the reasons beside each other.

#### Scenario: Phone
- **WHEN** a user opens the page with ten years on a screen 360 pixels wide
- **THEN** all graphs show all years within the width, the tables show the latest year, and the page itself does not scroll sideways

#### Scenario: Wide monitor
- **WHEN** a user opens the page in a window 1920 pixels wide
- **THEN** it fills the width except for its margins
