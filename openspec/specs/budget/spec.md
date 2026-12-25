# budget Specification

## Purpose

Gives every unit of the household's money a job before it is spent, by month and category, so that both people can see what is still available. Each currency is planned separately.

## Requirements

### Requirement: Choose when budgeting starts
The system SHALL let a user choose the first budget month. Until then, the budget screen offers only this choice. Entries dated before the first budget month MUST NOT change the available amount of any category. They count only through the account balances.

#### Scenario: Start after using the ledger
- **WHEN** an account was opened with 1000.00 EUR, 200.00 EUR was spent on "Groceries" in November, and the user starts the budget in December
- **THEN** "Groceries" has 0.00 EUR available and 800.00 EUR is ready to assign

#### Scenario: Start earlier after all
- **WHEN** the user changes the first budget month from December to November
- **THEN** the November expense of 200.00 EUR counts, "Groceries" has -200.00 EUR available, and 1000.00 EUR is ready to assign

#### Scenario: Start later while money is assigned
- **WHEN** money is assigned in December and the user changes the first budget month to January
- **THEN** the change is rejected with a message that December has assignments

#### Scenario: Start later while something is planned
- **WHEN** income or savings are planned in December and the user changes the first budget month to January
- **THEN** the change is rejected with a message that December has plans

### Requirement: Assign money to categories
The system SHALL let a user set the amount assigned to an expense category for a month and a currency. The month MUST NOT be before the first budget month and can be in the future. The amount can be negative, which takes back money carried over from earlier months.

#### Scenario: Assign money
- **WHEN** 1000.00 EUR is ready to assign and the user assigns 400.00 EUR to "Groceries" for December
- **THEN** "Groceries" has 400.00 EUR available in December and 600.00 EUR is ready to assign

#### Scenario: Change an assignment
- **WHEN** the user then changes the assigned amount from 400.00 to 350.00
- **THEN** 50.00 EUR returns to Ready to Assign

#### Scenario: One category in two currencies
- **WHEN** the user assigns 300.00 EUR and 20000.00 RUB to "Savings" for the same month
- **THEN** both amounts are kept separately, each in the budget of its currency

#### Scenario: Income category
- **WHEN** a request assigns money to the income category "Salary"
- **THEN** the request is rejected

#### Scenario: Archived category
- **WHEN** a request assigns money to an archived category
- **THEN** the request is rejected

### Requirement: Available money of a category
The system SHALL show, for each category, month and currency, the amount from the previous month, the assigned amount, the activity and the available amount. Available is the sum of the other three. Activity is the sum of the category's refunds minus its expenses, and of money that categorised transfers moved into or out of on-budget accounts, dated in that month.

#### Scenario: Expense and refund
- **WHEN** "Household" has 200.00 EUR assigned in December, an expense line of 27.40 EUR and a refund of 15.00 EUR
- **THEN** its activity is -12.40 EUR and 187.60 EUR is available

#### Scenario: Money carries over
- **WHEN** "Household" has 187.60 EUR available at the end of December and the user assigns 100.00 EUR in January
- **THEN** January starts with 187.60 EUR from December and has 287.60 EUR available

#### Scenario: Change an old entry
- **WHEN** the user changes the December expense from 27.40 to 37.40 EUR while looking at the budget later
- **THEN** the available amounts of December and of all later months decrease by 10.00 EUR

### Requirement: Transfers with a category
A transfer with a category SHALL change the available amount of that category in the currency of each on-budget account it touches. It MUST NOT change Ready to Assign. The budget SHALL show moved money apart from spending.

#### Scenario: Savings change currency
- **WHEN** "Savings" has 1800.00 EUR available and the user exchanges 1000.00 EUR for 95000.00 RUB between on-budget accounts with the category "Savings"
- **THEN** "Savings" has 800.00 EUR and 95000.00 RUB available, Ready to Assign does not change in either currency, and neither amount is shown as spending

#### Scenario: Pay off a loan
- **WHEN** the user transfers 600.00 EUR from a bank account to the tracking account "Mortgage" with the category "Home"
- **THEN** the available amount of "Home" decreases by 600.00 EUR and Ready to Assign does not change

### Requirement: Ready to Assign
The system SHALL show one Ready to Assign amount per currency, whatever month is viewed. It equals the balances of all on-budget accounts in that currency, including archived ones, minus the available amounts of all categories with all recorded months included. Tracking accounts MUST NOT count. Plans change it only as described in "Ready to Assign with plans".

#### Scenario: Income arrives
- **WHEN** the user adds income of 3000.00 EUR
- **THEN** EUR Ready to Assign increases by 3000.00

#### Scenario: Expense in a category
- **WHEN** the user adds an expense of 50.00 EUR in "Groceries" in a budget month
- **THEN** the available amount of "Groceries" decreases by 50.00 EUR and Ready to Assign does not change

#### Scenario: Exchange without a category
- **WHEN** the user exchanges 1000.00 EUR for 95000.00 RUB between on-budget accounts without a category
- **THEN** EUR Ready to Assign decreases by 1000.00, RUB Ready to Assign increases by 95000.00, and no category changes

#### Scenario: An asset gains value
- **WHEN** the user updates the value of a tracking account from 10000.00 to 10800.00 EUR
- **THEN** EUR Ready to Assign does not change

#### Scenario: Nothing is planned
- **WHEN** a currency has no plans from the current month on
- **THEN** its Ready to Assign is its balances minus the available amounts, in every month

### Requirement: Assign money to future months
Money assigned to a future month SHALL first use the income planned for that month. The rest SHALL leave Ready to Assign immediately. When viewing an earlier month, the system SHALL show how much is assigned in later months.

#### Scenario: Budget January in December
- **WHEN** 100.00 EUR is ready to assign and the user assigns 60.00 EUR to "Groceries" for January
- **THEN** 40.00 EUR is ready to assign in every month, and December shows 60.00 EUR assigned in later months and the same amount available for "Groceries" as before

#### Scenario: Budget January from planned income
- **WHEN** 100.00 EUR are ready to assign, 3000.00 EUR of income are planned for January, and the user assigns 60.00 EUR to "Groceries" for January
- **THEN** 100.00 EUR are still ready to assign, and December shows 60.00 EUR assigned in later months

### Requirement: Assigning more than there is
The system SHALL allow Ready to Assign to become negative and SHALL then show clearly that more money is assigned, or planned as savings, than the household has and still expects.

#### Scenario: Income is corrected
- **WHEN** 3000.00 EUR of income is fully assigned and the user corrects that income to 2900.00 EUR
- **THEN** EUR Ready to Assign is -100.00 with a message that 100.00 EUR too much is assigned, and no assignment changes

#### Scenario: Planned income does not come
- **WHEN** 500.00 EUR of planned income are fully assigned in March, nothing else is ready to assign, and April begins without that income
- **THEN** Ready to Assign is -500.00 with the message that 500.00 EUR too much is assigned, and no assignment changes

### Requirement: Overspent categories
A category with a negative available amount SHALL be marked as overspent and SHALL keep that amount in later months until it is covered. Next to Ready to Assign, the system SHALL show how much is overspent in the viewed month in that currency. The system MUST NOT change assignments by itself.

#### Scenario: Month ends with overspending
- **WHEN** "Going out" has -20.00 EUR available at the end of December
- **THEN** January starts with -20.00 EUR in "Going out", and Ready to Assign is the same as before

#### Scenario: Overspent in one currency only
- **WHEN** "Groceries" has 100.00 EUR and -2000.00 RUB available
- **THEN** it is shown as overspent by 2000.00 RUB in the RUB budget only

### Requirement: Move money
The system SHALL let a user move money in one month and currency between two categories, or between a category and Ready to Assign, as one operation. The amount MUST be greater than zero and not more than the source has. Ready to Assign as the source has what is left to assign in that month.

#### Scenario: Cover an overspent category
- **WHEN** "Going out" has -20.00 EUR and "Household" has 187.60 EUR available, and the user covers "Going out" from "Household"
- **THEN** "Going out" has 0.00 EUR and "Household" 167.60 EUR available, and Ready to Assign does not change

#### Scenario: Return money
- **WHEN** the user moves 50.00 EUR from "Household" to Ready to Assign
- **THEN** the available amount of "Household" decreases by 50.00 EUR and Ready to Assign increases by 50.00 EUR

#### Scenario: More than there is
- **WHEN** the user tries to move 200.00 EUR out of a category that has 167.60 EUR available
- **THEN** the move is rejected, the message states how much is available, and nothing changes

#### Scenario: Move planned income
- **WHEN** 0.00 EUR are ready to assign, 1500.00 EUR are left to assign in January, and the user moves 200.00 EUR from Ready to Assign to "Travel" in January
- **THEN** "Travel" has 200.00 EUR more, and 1300.00 EUR are left to assign in January

### Requirement: Copy the previous month
The system SHALL let a user copy the positive assignments of the previous month for the viewed currency. With them, it SHALL copy planned income and planned savings. It MUST skip archived categories and accounts, accounts that got regular repayments, and everything that already has such an amount in the viewed month. The user SHALL see the totals of assignments, income and savings before copying.

#### Scenario: Start a new month
- **WHEN** December has 400.00 EUR for "Groceries" and 200.00 EUR for "Household", January has 450.00 EUR for "Groceries", and the user copies December to January
- **THEN** the screen announces 200.00 EUR, January then has 450.00 EUR for "Groceries" and 200.00 EUR for "Household", and Ready to Assign decreases by 200.00 EUR

#### Scenario: First budget month
- **WHEN** the user views the first budget month
- **THEN** copying is not offered

#### Scenario: Copy plans
- **WHEN** December has 3000.00 EUR planned for "Salary" and 300.00 EUR for the account "Savings", January has nothing, and the user copies December to January
- **THEN** the screen announces both amounts, and January then has the same plans

### Requirement: Budget screen
The web app SHALL show the budget of one month and one currency at a time, with categories in their groups and order, and group totals. It SHALL offer every currency that has an on-budget account, show the Ready to Assign amount of each, and work on a screen 360 pixels wide without horizontal scrolling.

#### Scenario: Open the app
- **WHEN** a user opens the app in a month after budgeting started and chooses the budget in the menu
- **THEN** it shows the budget of the current month

#### Scenario: Problem in another currency
- **WHEN** a user views the EUR budget while too much is assigned in RUB
- **THEN** the negative RUB amount is visible without switching to the RUB budget

#### Scenario: Few categories in one currency
- **WHEN** only two of twenty categories are used in RUB and the user chooses to hide unused categories
- **THEN** the RUB budget lists those two, and the choice is remembered on that device

### Requirement: Show what is left when entering an expense
When a user chooses a category for an expense line, the entry screen SHALL show the amount that is available in that category, in the currency of the account and the month of the expense. The amount does not include unsaved changes. It MUST NOT prevent saving. Before the first budget month, nothing is shown.

#### Scenario: Check in a shop
- **WHEN** "Groceries" has 340.00 EUR available this month and the user chooses it for an expense from a EUR account
- **THEN** the screen shows that 340.00 EUR is available

#### Scenario: Other account
- **WHEN** the user then changes the account to one in RUB, and "Groceries" has no money in RUB
- **THEN** the screen shows that 0.00 RUB is available

#### Scenario: Not enough money
- **WHEN** the user enters an expense of 400.00 EUR in a category that has 340.00 EUR available
- **THEN** the expense can be saved, and the category then has -60.00 EUR available

### Requirement: Archived categories in the budget
The budget of a month SHALL include an archived category when it has an amount other than zero in that month and currency.

#### Scenario: Look at an old month
- **WHEN** "Renovation" was archived in March and the user views January, in which it had spending
- **THEN** January lists "Renovation" with its amounts, and April, in which it has none, does not list it

### Requirement: See the entries behind an amount
The budget SHALL link the activity of a category to the entries it consists of.

#### Scenario: Open the activity
- **WHEN** a user opens the December EUR activity of "Savings", which consists of an expense and an exchange
- **THEN** the entry list shows that expense and the EUR side of that exchange, and nothing else

### Requirement: Protect newer assignments
The system SHALL reject a change to an assignment, a planned amount or the first budget month when the value was changed since the user loaded it.

#### Scenario: Both people assign at the same time
- **WHEN** two users see 400.00 EUR assigned to "Groceries", one saves 450.00, and the other then saves 380.00
- **THEN** the second change is rejected, 450.00 is kept, and the second user is told to reload

#### Scenario: Both people plan at the same time
- **WHEN** two users see 3000.00 EUR planned for "Salary", one saves 3100.00, and the other then saves 3200.00
- **THEN** the second change is rejected and 3100.00 is kept

### Requirement: Type assigned amounts in the table
On a screen at least 1024 pixels wide, the budget SHALL let a user type the assigned amount of a category, and the planned amount of an income category or a savings account, directly in its row. The amount is saved when the user presses Enter or leaves the field, and Enter goes to the next category. Escape SHALL restore the saved amount. The existing rules for assignments and plans apply.

#### Scenario: Plan a month with the keyboard
- **WHEN** a user types 400 for "Groceries", presses Enter, and types 120 for the next category and presses Enter
- **THEN** both amounts are saved, and Ready to Assign is 520.00 lower

#### Scenario: Not an amount
- **WHEN** a user types "4oo" and leaves the field
- **THEN** nothing is saved, the typed text stays, and a message at the field says what is wrong

#### Scenario: The other person was faster
- **WHEN** the assigned amount was changed by the other user after the page was loaded
- **THEN** the typed amount is not saved, and a message at the field offers to load the newer amount

#### Scenario: Leave without a change
- **WHEN** a user goes through the fields without changing anything
- **THEN** nothing is saved

#### Scenario: Plan income and costs in one go
- **WHEN** a user types 3000 for "Salary", which is the last income category, presses Enter, and types 400 for the first expense category and presses Enter
- **THEN** both amounts are saved

### Requirement: Category beside the table
On a screen at least 1024 pixels wide, choosing a category in the budget SHALL show it beside the table: how its available amount is made up, a link to its entries, and moving money to or from it.

#### Scenario: Cover an overspent category
- **WHEN** a user chooses the overspent category "Going out" and covers it from "Household"
- **THEN** both rows and Ready to Assign show the new amounts, and "Going out" stays open beside the table

#### Scenario: Phone
- **WHEN** a user opens the budget on a phone
- **THEN** assigning and moving money open below the category, as before

### Requirement: Plan income
The system SHALL let a user set the income planned for an income category in a month and a currency. The amount MUST NOT be negative, the month MUST NOT be before the first budget month, and it can be in the future. The category MUST NOT be archived. A plan is not money: it MUST NOT change a balance, wealth, income, costs or the cash flow.

#### Scenario: Plan a salary
- **WHEN** a user plans 3000.00 EUR for "Salary" in March
- **THEN** March shows 3000.00 EUR planned and 0.00 EUR received, and the dashboard and all balances stay the same

#### Scenario: Expense category
- **WHEN** a request plans income for the expense category "Groceries"
- **THEN** the request is rejected

### Requirement: Income still expected
Received is the income of a category in on-budget accounts of the currency, dated in the month. What is still expected SHALL be the planned amount minus what was received, but not less than zero and not more than planned. In a month before the current one, nothing SHALL be expected.

#### Scenario: Salary arrives
- **WHEN** 3000.00 EUR are planned for "Salary" this month and an income of 2900.00 EUR is added
- **THEN** 100.00 EUR are still expected

#### Scenario: More than planned
- **WHEN** 3000.00 EUR are planned and 3200.00 EUR are received
- **THEN** nothing is still expected, and all 3200.00 EUR can be assigned

#### Scenario: Income that never came
- **WHEN** 500.00 EUR were planned for "Bonus" in March, nothing was received, and April begins
- **THEN** the 500.00 EUR no longer count, and March still shows what was planned and received

### Requirement: Plan savings
The system SHALL let a user set how much to move to a savings account in a month, in the currency of the money that leaves. Savings accounts are tracking accounts without regular repayments that are not archived. The amount MUST NOT be negative, and the month MUST NOT be before the first budget month. A plan MUST NOT make a transfer or change a balance, wealth or the cash flow.

#### Scenario: Plan a monthly amount
- **WHEN** 1000.00 EUR are ready to assign and a user plans 300.00 EUR for the account "Savings" this month
- **THEN** 700.00 EUR are ready to assign, and no balance changes

#### Scenario: Loan with regular repayments
- **WHEN** a request plans savings for "Mortgage", which has regular repayments
- **THEN** the request is rejected

#### Scenario: The account is archived later
- **WHEN** an account with savings planned for the next month is archived
- **THEN** that plan no longer counts, and the money can be assigned again

### Requirement: Savings still to move
Moved is what transfers without a category took from on-budget accounts of the currency to the savings account, by the date on which the money left. Money that comes back MUST NOT lower it. What is still to move SHALL be the planned amount minus what was moved, but not less than zero. In a month before the current one, nothing SHALL be still to move.

#### Scenario: Make the transfer
- **WHEN** 300.00 EUR are planned for "Savings", 700.00 EUR are ready to assign, and the user transfers 300.00 EUR there
- **THEN** nothing is still to move, and 700.00 EUR are still ready to assign

#### Scenario: Move a part
- **WHEN** 300.00 EUR are planned and 200.00 EUR were moved
- **THEN** 100.00 EUR are still to move

#### Scenario: Take money back
- **WHEN** 300.00 EUR were planned and moved, and the user then transfers 500.00 EUR from "Savings" to the bank account
- **THEN** nothing is still to move

#### Scenario: Transfer with a category
- **WHEN** 300.00 EUR are planned and the user transfers 300.00 EUR to "Savings" with the category "Holiday"
- **THEN** the money comes from "Holiday", and 300.00 EUR are still to move

#### Scenario: The month ends
- **WHEN** 100.00 EUR were still to move at the end of March
- **THEN** the 100.00 EUR can be assigned again from April on

### Requirement: Reminder to move savings
While something is still to move in the current month, the row of the savings account SHALL say how much, with a link to a new transfer that already has this account and this amount. Nothing SHALL be saved until the user saves the transfer. In a later month, the row SHALL say how much is planned without this link.

#### Scenario: Follow the reminder
- **WHEN** the row of "Savings" says that 300.00 EUR are still to move, and the user follows the link, chooses the bank account and saves
- **THEN** the transfer is saved, and the reminder is gone when the user looks at the budget again

#### Scenario: Leave the form
- **WHEN** the user follows the link and closes the form
- **THEN** no transfer exists, and the reminder stays

### Requirement: Left to Assign
The system SHALL calculate for each month and currency what is left to assign when all plans come true: Ready to Assign without any plans, plus income still expected and minus savings still to move from the current month to that month, plus what is assigned to months after it. The page SHALL show it when it differs from Ready to Assign. A month before the current one SHALL have the amount of the current month.

#### Scenario: Prepare a coming month
- **WHEN** it is December, 1000.00 EUR are ready to assign, 3000.00 EUR of income are planned for March, and 2800.00 EUR are assigned in March
- **THEN** 1200.00 EUR are left to assign in March, and 1000.00 EUR in December, January and February

#### Scenario: Planned income of this month
- **WHEN** 1000.00 EUR are ready to assign, 3000.00 EUR of income are planned for this month, and the user assigns 2500.00 EUR
- **THEN** 1500.00 EUR are left to assign

### Requirement: Reserve money for later months
What a later month needs beyond its own planned income SHALL be subtracted from what is left to assign in all months before it, so that no money is assigned twice.

#### Scenario: A coming month needs more than it gets
- **WHEN** it is December, 1000.00 EUR are ready to assign, 3000.00 EUR of income are planned for March, and 3500.00 EUR are assigned in March
- **THEN** 500.00 EUR are left to assign in every month from December to March

### Requirement: Ready to Assign with plans
Ready to Assign SHALL stay an amount of money that is there. Savings still to move SHALL lower it. Planned income MUST NOT raise it, but assignments that income still expected covers MUST NOT lower it either. When assignments use more than there is and planned income covers the rest, it SHALL be zero, and the system SHALL show how much waits for planned income.

#### Scenario: Planned income is no money yet
- **WHEN** 1000.00 EUR are ready to assign and the user plans 3000.00 EUR of income for this month
- **THEN** 1000.00 EUR are ready to assign

#### Scenario: Assign planned income
- **WHEN** the user then assigns 2500.00 EUR this month
- **THEN** 0.00 EUR are ready to assign, and 1500.00 EUR wait for planned income

#### Scenario: The planned income arrives
- **WHEN** the income of 3000.00 EUR is then added
- **THEN** 1500.00 EUR are ready to assign, and nothing waits

### Requirement: Income and savings in the budget
The budget of a month and currency SHALL show the income categories with planned and received amounts above the expense categories, and the savings accounts with planned and moved amounts below them, each section with its totals. Received and moved amounts SHALL lead to their entries.

#### Scenario: Open a month
- **WHEN** "Salary" has 3000.00 EUR planned and 2900.00 EUR received, and a user opens that month
- **THEN** the income section shows both amounts, and the received amount leads to that income

#### Scenario: Phone
- **WHEN** a user opens the budget on a screen 360 pixels wide
- **THEN** planned amounts are set in a form below the row, and nothing scrolls horizontally

### Requirement: Which plan rows are listed
A savings account SHALL be listed in the budget of its own currency, and in another one when money of that currency was moved there in the last 12 complete months, or is planned or was moved in the viewed month. Hiding unused categories SHALL also hide rows without a planned amount, an actual amount and an average. An archived category or account SHALL be listed only in a month in which it has an amount.

#### Scenario: A flat and a savings account
- **WHEN** nothing was ever planned for or moved to the tracking account "Flat" and the user hides what is unused
- **THEN** "Flat" is not listed, and "Savings", which gets a transfer each month, is

### Requirement: Average as a hint
Where a user types a planned or assigned amount, the system SHALL show the average per month of that row over the last 12 complete months before the current one, whatever month is viewed. When the first month with income, costs or repayments in the ledger is later, the average SHALL start with it.

#### Scenario: Usual costs
- **WHEN** "Groceries" had costs of 4800.00 EUR in the last 12 complete months
- **THEN** its field shows an average of 400.00 EUR

#### Scenario: Use the average
- **WHEN** the user chooses the average of 400.00 EUR
- **THEN** the field has 400.00, and it is saved in the same way as a typed amount

#### Scenario: Short history
- **WHEN** the ledger starts in October, it is December, and "Groceries" had 700.00 EUR of costs in October and November
- **THEN** the average is 350.00 EUR

### Requirement: What an average is made of
The average of an expense category SHALL be what expenses minus refunds and categorised transfers took, that of an income category what was received, and that of a savings account what was moved. Months before the first budget month SHALL count. An average that is not above zero, or without a complete month, MUST NOT be shown.

#### Scenario: Mortgage paid from a category
- **WHEN** "Housing" had 980.00 EUR moved to "Mortgage" by a categorised transfer in each of the last 12 complete months, and no other entries
- **THEN** its average is 980.00 EUR
