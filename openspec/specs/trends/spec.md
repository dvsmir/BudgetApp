# trends Specification

## Purpose

Shows how the household developed over all its years, mostly in graphs: what it earned and spent in all, how its wealth grew and why, how gross pay and what is deducted from it changed, and what the 30% ruling saved, separately for each currency.

## Requirements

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

### Requirement: Totals of the whole period
For each currency, the page SHALL show as single numbers what was earned, taxed and spent in all years. Earned SHALL be the income of the dashboard plus everything that pay details say was deducted before it arrived. Taxed SHALL be the taxes of these pay details. Spent SHALL be the costs of the dashboard: expenses minus refunds. Taxed is only there when there are pay details.

#### Scenario: Salary and other income
- **WHEN** in all years 411000.00 EUR of income arrived, pay details have 68000.00 of taxes and 16000.00 of other deductions, and costs are 330000.00
- **THEN** earned is 495000.00, taxed 68000.00 and spent 330000.00 EUR

#### Scenario: Currency without payslips
- **WHEN** 420000.00 RUB of income arrived, costs are 466000.00 RUB, and no pay details are in RUB
- **THEN** earned is 420000 and spent 466000 RUB, and nothing is shown as taxed

#### Scenario: Moved, borrowed and repaid money
- **WHEN** money goes to savings, comes from a loan or repays a mortgage
- **THEN** earned and spent do not change

#### Scenario: Interest and market changes
- **WHEN** a tracking account has interest, dividends or a market change
- **THEN** earned and spent do not change, and the growth has the amount

### Requirement: Totals add up
With the totals, the page SHALL show the other deductions and what is left. Earned minus taxed, other deductions and spent SHALL equal what is left, which SHALL equal the income less costs of all years in the table of growth. When a source has income without pay details, a text SHALL say that payslips are missing and that earned, taxed and the saving are therefore too low.

#### Scenario: Check the totals
- **WHEN** earned is 495000.00, taxed 68000.00, other deductions 16000.00 and spent 330000.00 EUR
- **THEN** 81000.00 EUR is left, and the years in the table of growth have together an income less costs of 81000.00

#### Scenario: Payslip added later
- **WHEN** a user saves a missing payslip with 1400.00 EUR of taxes and 200.00 of pension
- **THEN** earned rises by 1600.00, taxed by 1400.00 and other deductions by 200.00, and spent and what is left do not change

### Requirement: Only totals of years
Amounts of a year SHALL be totals of the whole year, or of its part until now, except in the view "Months average" of income, costs and repayments. The current year and later ones SHALL be marked "so far" in words in the graphs and tables. The page MUST NOT estimate what a year will become.

#### Scenario: Year in progress
- **WHEN** a user opens the page in August 2026
- **THEN** 2026 has its totals until now, is marked "so far", and other years have their whole totals

### Requirement: Currencies in trends
Every graph and table SHALL be for one currency, with its own scale. A currency SHALL appear in the wealth when any account has an entry in it, starting with the first year of these entries. Amounts in different currencies MUST NOT be added together or converted.

#### Scenario: Rubles since later
- **WHEN** there are entries in EUR since 2022 and in RUB since 2024
- **THEN** EUR has 2022 to 2026, RUB has 2024 to 2026, and the same year is at the same place in both graphs over time

#### Scenario: Currency without entries
- **WHEN** the household never used dollars
- **THEN** USD is nowhere on the page

### Requirement: Wealth over time
For each currency, a graph SHALL show the end of every month that has started, over all years: available money, assets and debts as areas, and wealth as a line. Available money is all on-budget accounts, and a tracking account is an asset or a debt by its balance at the end of that month. Wealth SHALL be the three together, and SHALL equal the wealth of that month on the dashboard.

#### Scenario: A house with a mortgage
- **WHEN** March 2024 ends with 12000.00 EUR in on-budget accounts, a house of 215000.00 and a mortgage of -120000.00
- **THEN** March 2024 has available 12000.00 and assets 215000.00 above zero, debts -120000.00 below zero, and wealth 107000.00 EUR

#### Scenario: Debt becomes an asset
- **WHEN** a tracking account has -50.00 EUR at the end of May and 100.00 EUR at the end of June
- **THEN** it is in the debts of May and in the assets of June

#### Scenario: On-budget accounts below zero
- **WHEN** the on-budget accounts together have -200.00 EUR at the end of a month
- **THEN** available money is below zero in that month, and is not called a debt

#### Scenario: The last month
- **WHEN** no entry has a date after the current month
- **THEN** the last month of the graph equals available, assets, debts and wealth now on the dashboard

### Requirement: Growth of a year
For each currency and year, the page SHALL show the growth: the change of wealth without opened accounts. Opening balances are money that was there before the app knew it, so they SHALL be shown apart. Growth plus opened accounts SHALL equal the change of wealth of that year on the dashboard.

#### Scenario: A usual year
- **WHEN** 2025 starts with a wealth of 90000.00 EUR and has income less costs of +9000.00, interest and dividends of +400.00, interest on debts of -3600.00 and market changes of +5200.00
- **THEN** its growth is +11000.00, and it ends with 101000.00 EUR

#### Scenario: First year in the app
- **WHEN** 2022 has opening balances of 215000.00 EUR for a house and -120000.00 for a mortgage, and income less costs of +4000.00
- **THEN** its growth is +4000.00, opened accounts are +95000.00, and it ends with 99000.00 EUR

#### Scenario: Wealth became smaller
- **WHEN** a year has a growth of -2500.00 EUR
- **THEN** its bar goes down from zero and the amount has a minus

### Requirement: Reasons of growth by year
Beside the growth, each reason with an amount in any year SHALL have a graph of its own, with one bar for each year: income less costs, interest and dividends, interest on debts, fees, market changes, exchanged and on its way. Each SHALL mean the same as under why wealth changed on the dashboard. The reasons of a year SHALL add up to its growth. Each graph has its own labelled scale, which includes zero.

#### Scenario: Interest on the mortgage falls
- **WHEN** interest on debts was -3900.00 in 2024, -3600.00 in 2025 and -3200.00 EUR in 2026
- **THEN** its graph has three bars below zero that become shorter

#### Scenario: Reason that never occurred
- **WHEN** no year has fees
- **THEN** there is no graph and no row of fees

#### Scenario: Exchange
- **WHEN** 950.00 EUR is exchanged for 90000.00 RUB in 2025
- **THEN** 2025 has -950.00 EUR and +90000.00 RUB as exchanged, which count in the growth of each currency

#### Scenario: Money arrives in the next year
- **WHEN** 500.00 EUR leaves a bank account on 2024-12-31 and arrives in "Savings" on 2025-01-02
- **THEN** -500.00 is on its way in 2024 and +500.00 in 2025

### Requirement: Table of growth
Below the graphs of growth, a table per currency SHALL have the years as columns and as rows the wealth at the start, each reason, the growth, opened accounts when a year has any, and the wealth at the end. In each column, the end SHALL equal the start plus growth and opened accounts, and each year SHALL start with the end of the year before.

#### Scenario: Read a year
- **WHEN** a user looks at the column 2025
- **THEN** its amounts equal those under why wealth changed in 2025 on the dashboard

#### Scenario: Open a year
- **WHEN** a user chooses 2025 in the head of the table
- **THEN** the dashboard of 2025 opens, and going back returns to the Trends page

### Requirement: Pay by year
For each source of the Deductions page, which is a category of income in one currency, a graph SHALL show for each year what the gross pay became: net, taxes, pension, commissions and other deductions. What arrived without pay details SHALL count as net, and SHALL be marked as without payslip, because its gross amount is not known. The amounts SHALL equal the totals of the source on the Deductions page of that year.

#### Scenario: Two years of a salary
- **WHEN** "Salary" has a gross pay of 60000.00 EUR in 2024 with 18000.00 of taxes and 3000.00 of pension, and all of its money has payslips
- **THEN** the bar of 2024 is 60000.00 high, with 39000.00 net, 18000.00 taxes and 3000.00 pension

#### Scenario: Payslips of half a year
- **WHEN** 39000.00 EUR of salary arrived in 2025, and only 19500.00 of it has payslips, with a gross pay of 30000.00
- **THEN** 2025 shows 39000.00 net, of which 19500.00 without payslip, and 10500.00 of deductions, so its bar is 49500.00 high, and a text says that its gross pay is not complete

#### Scenario: Year without any payslip
- **WHEN** 38000.00 EUR of the salary arrived in 2023 and no payslip is known
- **THEN** 2023 shows 38000.00 net, marked as without payslip, and no gross pay

#### Scenario: History without a payer
- **WHEN** a salary of 2026 has payslips, and 2022 has 40000.00 EUR in the same category without a payer
- **THEN** 2022 shows 40000.00 net, marked as without payslip, and the totals say that payslips are missing

#### Scenario: Taxes given back
- **WHEN** the taxes of a year are -300.00 EUR
- **THEN** they have no bar, and the table shows the amount

#### Scenario: No pay details at all
- **WHEN** no payment of any year is known to have deductions
- **THEN** the section says so and leads to the Deductions page

### Requirement: Share that is deducted
For each source and year with a gross pay above zero, the page SHALL show how much of the gross pay was taxes, and how much was deducted in all, in percent with one decimal. It SHALL count only payments with pay details.

#### Scenario: Whole year
- **WHEN** a year has a gross pay of 60000.00 EUR, taxes of 18000.00 and deductions of 21000.00
- **THEN** taxes are 30.0% and all deductions 35.0% of the gross pay

#### Scenario: Half of the payslips
- **WHEN** a year has a gross pay of 30000.00 EUR with deductions of 10500.00, and another 19500.00 without payslip
- **THEN** 35.0% was deducted

#### Scenario: Year without any payslip
- **WHEN** a year has no pay details
- **THEN** it has no share, and not 0%

### Requirement: Table of pay
Below its graph, each source SHALL have a table with the years as columns and as rows gross, taxes, pension, commissions, other deductions, net, how much of net is without payslip, and the two shares. Net SHALL be everything that arrived. A row without an amount in any year SHALL NOT be shown.

#### Scenario: Open a year
- **WHEN** a user chooses 2024 in the head of the table
- **THEN** the Deductions page of 2024 opens

### Requirement: Saving of the 30% ruling
When payslips have a tax-free part under the Dutch 30% ruling, the totals SHALL have a single number for the income tax it saved in all years. The saving is the tax that would have been due if that part had been taxed, minus the tax that was withheld. It SHALL be rounded to 100 EUR and called an estimate in words. It MUST NOT be shown by year or anywhere else.

#### Scenario: One year
- **WHEN** the only payslips are of all months of 2024 and have together 28800.00 EUR tax-free and 18609.46 of taxes
- **THEN** the totals say that about 15400 EUR was saved

#### Scenario: Several years
- **WHEN** there are payslips with a tax-free part in several years
- **THEN** each year is calculated with its own tax rates, and only their sum is shown

#### Scenario: No ruling
- **WHEN** no payslip has a tax-free part under the ruling
- **THEN** the page does not mention the ruling

#### Scenario: Ruling ends
- **WHEN** the payslips have a tax-free part until May 2026 and none after it
- **THEN** the estimate has the payslips until May, and the taxes of the later payslips do not count in it

### Requirement: Tax rates of the estimate
The estimate SHALL use the income tax rates, the general tax credit and the labour tax credit of the Netherlands of that year, for someone below the pension age. A year whose rates the app does not know SHALL NOT be in the estimate, and the page SHALL name it. It MUST NOT use the rates of another year.

#### Scenario: Credits that shrink with income
- **WHEN** a higher taxed income would also lower the labour tax credit
- **THEN** the lost credit is part of the saving

#### Scenario: New year
- **WHEN** there are payslips of 2028 and the app knows the rates until 2027
- **THEN** the number has the years until 2027, and a text says that 2028 is not in it

### Requirement: Payslips that the estimate counts
Only payslips that count on the Deductions page SHALL be in the estimate. With payslips of only a part of the year, it SHALL be for those months, as if the other months were like them. It MUST NOT estimate what was tax-free without a payslip.

#### Scenario: Half of the payslips
- **WHEN** the only payslips are of six months of 2023, with together 13650.00 EUR tax-free and 8896.95 of taxes
- **THEN** the totals say that about 7200 EUR was saved, and that payslips are missing

#### Scenario: Year without payslips
- **WHEN** 2022 has salary but no payslip
- **THEN** nothing of 2022 is in the number, and a text says that payslips are missing

#### Scenario: Two employers
- **WHEN** a source has payslips of two employers in one year
- **THEN** the saving is estimated for each of them, and the number has both

### Requirement: The estimate changes nothing
The estimated saving MUST NOT count in earned, taxed, spent, gross pay, net, deductions, income, costs, the cash flow, growth or wealth. It is already part of the net pay that arrived.

#### Scenario: Compare
- **WHEN** the estimated saving is 15400 EUR
- **THEN** the gross pay, deductions and net of each year equal those of the Deductions page, and the growth equals the dashboard

### Requirement: Read the graphs
Pointing at a month in wealth over time, or at a year in another graph, or choosing it with the keyboard, SHALL mark it in all graphs of that section and show its name and exact amounts there. Otherwise the last one SHALL be marked. Colors MUST NOT be the only sign: each part of a graph SHALL be named beside its amount.

#### Scenario: Point at a year
- **WHEN** a user points at 2024 in the graph of interest on debts
- **THEN** 2024 is marked in the graphs of growth and of every reason, with the amounts of 2024

#### Scenario: Stop pointing
- **WHEN** the user then moves the pointer away
- **THEN** the last year is marked again

#### Scenario: Keyboard
- **WHEN** a user moves to wealth over time with the keyboard and presses the left arrow
- **THEN** the month before is marked, and a screen reader is told its name and amounts

### Requirement: Amounts on the Trends page
The page SHALL show EUR and USD with two decimals and RUB in whole rubles, and round only what is shown. Nothing on it SHALL change income, costs, the cash flow, wealth or any other amount in the app.

#### Scenario: Change an old entry
- **WHEN** a user changes an expense of March 2023 from 20.00 to 30.00 EUR
- **THEN** the growth of 2023 and the wealth of March 2023 and every later month are 10.00 EUR lower

### Requirement: Trends page on every screen
The page SHALL work from 360 pixels wide. Only its tables MAY scroll sideways within their frames, and the names of the rows SHALL stay visible while they do. A table that does not fit SHALL show its last columns first. On wide screens it SHALL use the width of the window up to 2400 pixels, with the graphs of the reasons beside each other.

#### Scenario: Phone
- **WHEN** a user opens the page with ten years on a screen 360 pixels wide
- **THEN** all graphs show all years within the width, the tables show the latest year, and the page itself does not scroll sideways

#### Scenario: Wide monitor
- **WHEN** a user opens the page in a window 1920 pixels wide
- **THEN** it fills the width except for its margins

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
