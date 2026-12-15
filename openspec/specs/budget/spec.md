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
The system SHALL show one Ready to Assign amount per currency, whatever month is viewed. It equals the balances of all on-budget accounts in that currency, including archived ones, minus the available amounts of all categories with all recorded months included. Tracking accounts MUST NOT count.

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

### Requirement: Assign money to future months
Money assigned to a future month SHALL leave Ready to Assign immediately. When viewing an earlier month, the system SHALL show how much is assigned in later months.

#### Scenario: Budget January in December
- **WHEN** 100.00 EUR is ready to assign and the user assigns 60.00 EUR to "Groceries" for January
- **THEN** 40.00 EUR is ready to assign in every month, and December shows 60.00 EUR assigned in later months and the same amount available for "Groceries" as before

### Requirement: Assigning more than there is
The system SHALL allow Ready to Assign to become negative and SHALL then show clearly that more money is assigned than the household has.

#### Scenario: Income is corrected
- **WHEN** 3000.00 EUR of income is fully assigned and the user corrects that income to 2900.00 EUR
- **THEN** EUR Ready to Assign is -100.00 with a message that 100.00 EUR too much is assigned, and no assignment changes

### Requirement: Overspent categories
A category with a negative available amount SHALL be marked as overspent and SHALL keep that amount in later months until it is covered. Next to Ready to Assign, the system SHALL show how much is overspent in the viewed month in that currency. The system MUST NOT change assignments by itself.

#### Scenario: Month ends with overspending
- **WHEN** "Going out" has -20.00 EUR available at the end of December
- **THEN** January starts with -20.00 EUR in "Going out", and Ready to Assign is the same as before

#### Scenario: Overspent in one currency only
- **WHEN** "Groceries" has 100.00 EUR and -2000.00 RUB available
- **THEN** it is shown as overspent by 2000.00 RUB in the RUB budget only

### Requirement: Move money
The system SHALL let a user move money in one month and currency between two categories, or between a category and Ready to Assign, as one operation. The amount MUST be greater than zero and not more than the source has.

#### Scenario: Cover an overspent category
- **WHEN** "Going out" has -20.00 EUR and "Household" has 187.60 EUR available, and the user covers "Going out" from "Household"
- **THEN** "Going out" has 0.00 EUR and "Household" 167.60 EUR available, and Ready to Assign does not change

#### Scenario: Return money
- **WHEN** the user moves 50.00 EUR from "Household" to Ready to Assign
- **THEN** the available amount of "Household" decreases by 50.00 EUR and Ready to Assign increases by 50.00 EUR

#### Scenario: More than there is
- **WHEN** the user tries to move 200.00 EUR out of a category that has 167.60 EUR available
- **THEN** the move is rejected, the message states how much is available, and nothing changes

### Requirement: Copy the previous month
The system SHALL let a user copy the positive assignments of the previous month for the viewed currency. It MUST skip archived categories and categories that already have an assignment in the viewed month. The user SHALL see the total before copying.

#### Scenario: Start a new month
- **WHEN** December has 400.00 EUR for "Groceries" and 200.00 EUR for "Household", January has 450.00 EUR for "Groceries", and the user copies December to January
- **THEN** the screen announces 200.00 EUR, January then has 450.00 EUR for "Groceries" and 200.00 EUR for "Household", and Ready to Assign decreases by 200.00 EUR

#### Scenario: First budget month
- **WHEN** the user views the first budget month
- **THEN** copying is not offered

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
The system SHALL reject a change to an assignment or to the first budget month when the value was changed since the user loaded it.

#### Scenario: Both people assign at the same time
- **WHEN** two users see 400.00 EUR assigned to "Groceries", one saves 450.00, and the other then saves 380.00
- **THEN** the second change is rejected, 450.00 is kept, and the second user is told to reload

### Requirement: Type assigned amounts in the table
On a screen at least 1024 pixels wide, the budget SHALL let a user type the assigned amount of a category directly in its row. The amount is saved when the user presses Enter or leaves the field, and Enter goes to the next category. Escape SHALL restore the saved amount. The existing rules for assignments apply.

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

### Requirement: Category beside the table
On a screen at least 1024 pixels wide, choosing a category in the budget SHALL show it beside the table: how its available amount is made up, a link to its entries, and moving money to or from it.

#### Scenario: Cover an overspent category
- **WHEN** a user chooses the overspent category "Going out" and covers it from "Household"
- **THEN** both rows and Ready to Assign show the new amounts, and "Going out" stays open beside the table

#### Scenario: Phone
- **WHEN** a user opens the budget on a phone
- **THEN** assigning and moving money open below the category, as before
