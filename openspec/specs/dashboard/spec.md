# dashboard Specification

## Purpose

Shows what the household has, owes and is worth now, and how its wealth develops: why it changed in a year and in a month, what came in and went out and for what, and what is left, separately for each currency.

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
The dashboard SHALL show the current balances in three parts, whatever year is viewed: funds, shown as available, are all on-budget accounts, debts are tracking accounts below zero, and assets are tracking accounts above zero. Each part SHALL list its accounts and show one total per currency, each on its own line. Archived accounts are listed only while their balance is not zero.

#### Scenario: Three parts
- **WHEN** the household has 12000.00 EUR in two on-budget accounts, a mortgage of -120000.00 EUR and a house of 215000.00 EUR
- **THEN** funds are 12000.00 EUR, debts -120000.00 EUR and assets 215000.00 EUR

#### Scenario: Assets in two currencies
- **WHEN** there are assets of 18500.00 EUR and 4500000.00 RUB
- **THEN** both totals are shown, the one in RUB below the one in EUR, and nothing is converted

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
The dashboard SHALL show a table with a row for each month of the year and, per currency, income, costs, what is left, transfers and the funds at the end of the month. Left is income minus costs and minus repayments. The table SHALL start with the funds at the end of the previous year and end with the totals of the year. Each currency has its own line in a row.

#### Scenario: A month
- **WHEN** January starts with 1000.00 EUR and has income of 3000.00 EUR, expenses of 800.00 EUR and a refund of 50.00 EUR
- **THEN** its EUR line shows income 3000.00, costs -750.00, left 2250.00 and available 3250.00

#### Scenario: What is left of a month
- **WHEN** a month has income of 3000.00 EUR, costs of 1900.00 EUR and repayments of 780.00 EUR
- **THEN** 320.00 EUR is left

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
In the cash flow of a year, a currency SHALL appear only if it has entries in on-budget accounts in that year, or funds at its start. In a row of the table of months and in the cash flow of one month, it SHALL appear only if the month has such entries or funds at its end. In the wealth of a year or month, it SHALL appear only if an account has entries in that period or a balance other than zero at its start. Amounts in different currencies MUST NOT be added together or converted.

#### Scenario: Currency without entries
- **WHEN** the household never used dollars
- **THEN** USD is nowhere on the dashboard

#### Scenario: Dollars for a trip
- **WHEN** dollars were bought in March 2025, spent in June, and the rest was exchanged back in October
- **THEN** the USD line is in the rows from March to October 2025 and in the totals, and 2026 has no USD

#### Scenario: Quiet month
- **WHEN** 180.00 USD is left and August has no dollar entries
- **THEN** August has a USD line with funds of 180.00

#### Scenario: Dollars only in an investment
- **WHEN** the only account in dollars is the tracking account "Brokerage USD"
- **THEN** USD has a graph of wealth and is in why wealth changed, but not in the table of months or in the graphs of balance and available money

### Requirement: Graphs of the year
The dashboard SHALL show three graphs by month for the viewed year, each with its own plot per currency: the wealth at the end of each month, the balance with income, costs, repayments and what is left, and the funds at the end of each month. Each plot SHALL have its own scale. The scale of the balance and of the funds includes zero, and the scale of the wealth need not. Pointing at a month, or choosing it with the keyboard, SHALL mark it in all graphs and show its amounts there.

#### Scenario: Two currencies
- **WHEN** a year has funds of about 12000 EUR and 50000 RUB
- **THEN** the graph of available money has two plots, one for each currency, and both use their full height

#### Scenario: Point at a month
- **WHEN** a user points at June in one of the graphs
- **THEN** June is marked in all graphs, with its wealth, its available money and the change of both, and its income, costs, repayments and what is left, in each currency

#### Scenario: Stop pointing
- **WHEN** the user then moves the pointer away
- **THEN** the graphs mark the chosen month again

#### Scenario: Current year
- **WHEN** a user views the current year in August and later months have no entries
- **THEN** all graphs end in August

#### Scenario: Account in the red
- **WHEN** the funds are -200.00 EUR at the end of a month
- **THEN** the line goes below a visible zero line

#### Scenario: Balance of a month
- **WHEN** March has income of 4200.00 EUR, costs of 2350.00 EUR and repayments of 1000.00 EUR
- **THEN** its bar of income goes up from zero, its bars of costs and repayments go down from zero one after the other, and the line of what is left is at 850.00

#### Scenario: More refunds than expenses in a month
- **WHEN** a month has costs of -30.00 EUR
- **THEN** it has no bar for costs, and pointing at it shows the amount

#### Scenario: House in the wealth
- **WHEN** wealth is between 168000.00 and 203000.00 EUR during the year
- **THEN** the scale of its graph may start above zero, and its ends are labelled

### Requirement: Income and costs by category
The dashboard SHALL list income and costs by category, per currency, with the total and a bar for comparison, largest first. It SHALL have these lists for the year and also for the chosen month, in the order income, costs, repayments. Transfers MUST NOT be in the lists of income and costs, also when they have a category. The sums SHALL equal the income and costs in the table.

#### Scenario: Costs of the year
- **WHEN** a year has 6000.00 EUR in "Groceries", 9360.00 EUR transferred to "Mortgage", and refunds of 100.00 EUR in "Groceries"
- **THEN** costs list "Groceries" with 5900.00 and a total of 5900.00 EUR

#### Scenario: More refunds than expenses
- **WHEN** a category has expenses of 20.00 EUR and refunds of 50.00 EUR
- **THEN** it is listed with -30.00 EUR and without a bar

#### Scenario: Year and month together
- **WHEN** a user chooses February
- **THEN** the lists of the year keep their amounts, and the lists of the month show February

### Requirement: Look at one month
The dashboard SHALL have a section for one month of the viewed year, with why wealth changed, the cash flow and the lists by category. The user SHALL be able to choose the month from the list of months or in the table, which SHALL lead to the section. The month SHALL be marked in the table and in the graphs. Categories that have an amount only in other months of the year SHALL stay in the lists of the month, at the end.

#### Scenario: Expensive February
- **WHEN** a user chooses February in the table
- **THEN** the section of the month comes into view, and its lists show the amounts of February, largest first, next to the monthly average of the year

#### Scenario: Back to the year
- **WHEN** February is chosen and the user looks at the lists of the year
- **THEN** they show the amounts of the year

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
The dashboard SHALL work on a screen 360 pixels wide. Only the table of months and the tables of wealth by account MAY scroll sideways within their frames, and the names of the months and of the accounts SHALL stay visible while they do.

#### Scenario: Scroll the table
- **WHEN** a user on a phone scrolls the table to the column with the available money
- **THEN** the name of each month is still visible, and the rest of the page does not move

#### Scenario: Scroll the investments
- **WHEN** a user on a phone scrolls the table of wealth by account to the column End
- **THEN** the name of each account is still visible, and the rest of the page does not move

### Requirement: Value updates stay outside the cash flow
Interest, dividends, costs and market changes in tracking accounts SHALL NOT change income, costs, what is left, funds or the lists by category of the dashboard, nor anything in the budget. They SHALL change the wealth, with their reason.

#### Scenario: Dividend on stocks
- **WHEN** a dividend of +40.00 USD is recorded in "Brokerage USD"
- **THEN** USD income, costs, what is left and funds of the month do not change, and its interest and dividends under why wealth changed rise by 40.00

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
When the viewed year has repayments, the dashboard SHALL list them by account, per currency, with the total, the average per month and a bar for comparison, largest first, for the year and for the chosen month like the lists by category. The sums SHALL equal the repayments in the table.

#### Scenario: Two debts
- **WHEN** a year has 9360.00 EUR paid to "Mortgage" and 2400.00 EUR to "Car credit", both with regular repayments
- **THEN** the list has "Mortgage" with 9360.00, then "Car credit" with 2400.00, and a total of 11760.00 EUR

### Requirement: Calculated interest and the cash flow
The calculated interest of repayments SHALL lower wealth through the debt. It SHALL NOT change income, costs, repayments, transfers or funds of the dashboard, nor anything in the budget: repayments SHALL show the whole amount that was paid.

#### Scenario: A payment with interest
- **WHEN** 1000.00 EUR is paid in March from a bank account to "Mortgage" with interest of 30%
- **THEN** March shows repayments of -1000.00 EUR and no costs from it, and debts now are 700.00 EUR smaller than before the payment

### Requirement: Wealth now
Beside funds, debts and assets, the dashboard SHALL show the wealth now per currency: the funds and assets minus what is owed. It SHALL also show how much wealth changed in the current month and in the current year, whatever year is viewed. The wealth and each change SHALL have one line per currency.

#### Scenario: Two currencies in the wealth
- **WHEN** the household has wealth of 107000.00 EUR and 59000.00 RUB
- **THEN** the two amounts are below each other, and so are their changes in the month and in the year

#### Scenario: A house with a mortgage
- **WHEN** the household has funds of 12000.00 EUR, a mortgage of -120000.00 EUR and a house of 215000.00 EUR
- **THEN** its wealth is 107000.00 EUR

#### Scenario: Borrowed money
- **WHEN** the tracking account "Family loan" lends 100000.00 RUB to an on-budget account
- **THEN** available rises by 100000.00 RUB, debts are 100000.00 RUB larger, and wealth does not change

#### Scenario: Another year is viewed
- **WHEN** it is December 2026 and a user views 2025
- **THEN** wealth now still shows its change in December 2026 and in 2026

### Requirement: The month shown at first
One month SHALL always be chosen: at first the current month, or in another year the last month that has started. A month that has not started MUST NOT be chosen.

#### Scenario: Open the dashboard
- **WHEN** a user opens the dashboard in August
- **THEN** the section shows August of the current year and says that it is not over yet

#### Scenario: Open another year
- **WHEN** a user goes back to last year
- **THEN** the section shows its December

#### Scenario: Month that has not started
- **WHEN** a user views the current year in August and September has no entries
- **THEN** September cannot be chosen

### Requirement: Why wealth changed
For the viewed year and for the chosen month, the dashboard SHALL show per currency the wealth at the start and at the end, its change, and an amount for each reason: income less costs, interest and dividends, interest on debts, fees, market changes, exchanged, opened and on its way. A reason without an amount SHALL NOT be shown. Wealth at a time is the sum of the balances of all accounts then, archived ones included.

#### Scenario: A month
- **WHEN** March starts with a wealth of 100000.00 EUR and has income of 3000.00, costs of 1900.00, a payment of 1000.00 to "Mortgage" with calculated interest of 30%, and a market change of +200.00
- **THEN** it shows a change of +1000.00 from 100000.00 to 101000.00, with income less costs +1100.00, interest on debts -300.00 and market changes +200.00

#### Scenario: Payment to a loan without interest
- **WHEN** 500.00 EUR is transferred from a bank account to a loan
- **THEN** wealth does not change, and no reason has an amount from it

#### Scenario: Year in progress
- **WHEN** a user views the current year in August
- **THEN** its wealth at the end is the wealth at the end of August

### Requirement: Reasons of a change of wealth
Interest and dividends SHALL be interest above zero and dividends, and interest on debts SHALL be interest below zero, with the calculated interest of repayments. Fees SHALL be value updates with the reason costs. Exchanged SHALL be transfers between accounts of different currencies. Opened SHALL be opening balances. On its way SHALL be the rest of the transfers, which is not zero only when money leaves in one period and arrives in another.

#### Scenario: Savings and a mortgage
- **WHEN** a month has interest of +12.34 EUR on "Savings" and of -310.25 EUR on "Mortgage"
- **THEN** interest and dividends are +12.34 and interest on debts -310.25

#### Scenario: Exchange
- **WHEN** 950.00 EUR is exchanged for 90000.00 RUB in May
- **THEN** May shows -950.00 EUR and +90000.00 RUB as exchanged, and nothing is converted

#### Scenario: Investment in another currency
- **WHEN** 500.00 EUR is transferred to "Brokerage USD", where 540.00 USD arrives
- **THEN** the month shows -500.00 EUR and +540.00 USD as exchanged

#### Scenario: First year in the app
- **WHEN** a house of 215000.00 EUR is opened in December 2026
- **THEN** December and 2026 show +215000.00 EUR as opened

#### Scenario: Money arrives in the next month
- **WHEN** 500.00 EUR leaves a bank account on January 31 and arrives in "Savings" on February 2
- **THEN** -500.00 EUR is on its way in January, +500.00 EUR in February, and nothing is on its way in the year

### Requirement: Wealth adds up
For every month and for the year, the wealth at the end SHALL equal the wealth at the start plus all reasons. A month SHALL start with the wealth at the end of the month before. The reasons of the year SHALL be the sums of its months. The wealth after all recorded entries SHALL equal the wealth now.

#### Scenario: Compare with now
- **WHEN** no entry has a date after the current month
- **THEN** the wealth at the end of the current month equals the wealth now

#### Scenario: Value stated ahead
- **WHEN** it is December and a value of "House" is stated for January of the next year
- **THEN** December does not change, and the next year can be viewed and has its market change in January

### Requirement: Wealth by account
Below why wealth changed, the dashboard SHALL be able to show the same period by account, per currency: one row for the available money of all on-budget accounts together, one for each tracking account with entries in the period or a balance other than zero at its start, archived ones included, and a total. A row SHALL show Start, In/out, Interest, Dividends, Fees, Market change and End, and Opened when an account was opened with a balance in the period.

#### Scenario: Savings in a year
- **WHEN** "Savings" had 5000.00 EUR at the end of 2025, and in 2026 received 1000.00 from "Joint EUR", earned interest of +148.20 and paid costs of -12.00
- **THEN** its row for 2026 shows Start 5000.00, In/out +1000.00, Interest +148.20, Fees -12.00 and End 6136.20

#### Scenario: Calculated and recorded interest
- **WHEN** "Mortgage" had -120000.00 EUR at the end of 2025, received 12000.00 in 2026 with interest of 30%, and has a value update of -50.00 with the reason interest
- **THEN** its row for 2026 shows Start -120000.00, In/out +12000.00, Interest -3650.00 and End -111650.00

#### Scenario: Opened this year
- **WHEN** "Brokerage" was opened on 2026-03-01 with 2000.00 USD
- **THEN** its row for 2026 shows Start 0.00 and Opened +2000.00

#### Scenario: One month
- **WHEN** a user chooses February
- **THEN** the table in the section of the month shows February, and the one of the year still shows the whole year

#### Scenario: Year without tracking accounts
- **WHEN** a year has no tracking account with entries or a balance
- **THEN** the table has only the available money and the total

### Requirement: Wealth by account adds up
In each row, End SHALL equal Start plus the other columns, and End SHALL equal the balance at the end of the period. In/out of available money SHALL be everything that changed it except opening balances. In/out of a tracking account SHALL be its sides of transfers. The total row SHALL be the sum of its rows in each column, and its Start and End SHALL equal those of why wealth changed.

#### Scenario: Compare with the account
- **WHEN** a user views the current year and no entry of "Brokerage" has a later date
- **THEN** End of "Brokerage" equals its balance shown under assets now

#### Scenario: Available money
- **WHEN** March has income of 4200.00 EUR, costs of 2350.00, repayments of 1000.00 and 500.00 moved to "Savings"
- **THEN** In/out of available money is +350.00 EUR in March

### Requirement: Cash flow of a month
For the chosen month, the dashboard SHALL show per currency its income, costs and repayments, then what is left, then each other movement of the funds, and last the change of the funds. The movements SHALL be money to or from each tracking account, money exchanged with on-budget accounts of another currency, opened on-budget accounts, and money on its way between on-budget accounts. The amounts SHALL equal the row of the month in the table.

#### Scenario: Save a part
- **WHEN** March has income of 4200.00 EUR, costs of 2350.00, repayments of 1000.00, and 500.00 transferred to "Savings"
- **THEN** it shows 850.00 left, -500.00 to "Savings", and available money changed by +350.00

#### Scenario: Buy rubles
- **WHEN** 950.00 EUR is exchanged for 90000.00 RUB between on-budget accounts in May
- **THEN** after what is left, May shows -950.00 EUR and 90000.00 RUB as exchanged

### Requirement: Borrowed money in the cash flow
Money from or to a tracking account that is below zero at the start or the end of the month SHALL be shown as borrowed or paid back, with the name of the account, unless it counts as a repayment. Borrowed money MUST NOT count as income or in what is left. When the loan is in the same currency, why wealth changed SHALL say how much was borrowed and that it does not change wealth. Otherwise the money is shown there as exchanged.

#### Scenario: Borrow from family
- **WHEN** December has income of 18000.00 RUB and costs of 6000.00 RUB, and "Family loan", which had no balance, lends 100000.00 RUB to an on-budget account
- **THEN** 12000.00 RUB is left, 100000.00 RUB is shown as borrowed from "Family loan", available money changed by +112000.00 RUB, and wealth by +12000.00 RUB

#### Scenario: Borrow in another currency
- **WHEN** a loan in RUB lends 90000.00 RUB, which arrive as 950.00 EUR in an on-budget account
- **THEN** 950.00 EUR is shown as borrowed, wealth changed by +950.00 EUR and -90000.00 RUB as exchanged, and nothing says that borrowing does not change wealth

#### Scenario: Pay back without regular repayments
- **WHEN** 50000.00 RUB is transferred to "Family loan", which has no regular repayments
- **THEN** -50000.00 RUB is shown as paid back after what is left, and what is left does not change

#### Scenario: Pay the last part
- **WHEN** "Family loan" starts the month with -20000.00 RUB and receives 20000.00 RUB
- **THEN** the money is shown as paid back

#### Scenario: A larger mortgage
- **WHEN** the bank pays 10000.00 EUR from "Mortgage", which has regular repayments, to a bank account
- **THEN** 10000.00 EUR is shown as borrowed from "Mortgage"

### Requirement: Interest within repayments
When the repayments that left in the chosen month have calculated interest, its cash flow SHALL say how much of them is interest and how much was paid off. It MUST NOT do so when one of the repayments went to an account in another currency, because amounts are never converted.

#### Scenario: Mortgage payment
- **WHEN** 1000.00 EUR is paid to "Mortgage" with interest of 30%
- **THEN** the repayments are -1000.00 EUR, of which 300.00 is interest and 700.00 was paid off

#### Scenario: Payment arrives in the next month
- **WHEN** that payment leaves on March 31 and arrives on April 1
- **THEN** March shows the repayment with its interest, and the interest on debts under why wealth changed is in April

#### Scenario: Interest entered by hand
- **WHEN** "Mortgage" has no interest percentage
- **THEN** the repayments are shown without interest

### Requirement: Use of wide screens
The dashboard SHALL use the width of the window up to 2400 pixels. When there is room, parts of a section SHALL be beside each other, in the same order as on a narrow screen.

#### Scenario: Wide monitor
- **WHEN** a user opens the dashboard in a window 1920 pixels wide
- **THEN** it fills the width except for its margins, and the three graphs are beside each other

### Requirement: From income to gross pay
The list of income of the year on the dashboard SHALL have a link to the Deductions page of the same year. The dashboard SHALL keep showing income as the money that arrived. Pay details MUST NOT change its income, costs, what is left, wealth or any other amount.

#### Scenario: Look behind the income
- **WHEN** a user views 2025 and chooses the link in the list of income
- **THEN** the Deductions page opens with 2025

#### Scenario: Salary with a payslip
- **WHEN** a salary of 3880.00 EUR has pay details with 1400.00 EUR of taxes
- **THEN** the dashboard shows income of 3880.00 EUR, and the taxes are not in the costs
