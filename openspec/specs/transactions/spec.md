# transactions Specification

## Purpose

Records money coming into and going out of the household's on-budget accounts. A transaction mirrors one row of a bank statement, and its lines say what that money was for.

## Requirements

### Requirement: Transaction with lines
The system SHALL record a transaction with an account, a date, a total, an optional payee, an optional note and at least one line. Each line SHALL have a type (income, expense or refund), an amount, a category and an optional note. Amounts are in the account's currency.

#### Scenario: Simple expense
- **WHEN** a user adds an expense of 12.50 in a EUR account
- **THEN** one transaction with one expense line is saved and the account balance decreases by 12.50 EUR

#### Scenario: Purchase in a foreign currency
- **WHEN** a EUR card was charged 18.40 EUR for a purchase of 20 USD
- **THEN** the user records an expense of 18.40 EUR and can write the original 20 USD in the note

#### Scenario: No lines
- **WHEN** a request adds a transaction without lines
- **THEN** the request is rejected

### Requirement: Type is always explicit
Every line SHALL state its type. The system MUST NOT derive the type from the direction of the money or use a default when the type is missing. Transfers MUST NOT be accepted as transaction lines.

#### Scenario: Missing type
- **WHEN** a request adds a line without a type
- **THEN** the request is rejected

#### Scenario: Transfer sent as a transaction line
- **WHEN** a request adds a transaction line with the type transfer
- **THEN** the request is rejected

### Requirement: Type decides the direction
Line amounts SHALL be greater than zero. Income and refund lines SHALL increase the account balance, and expense lines SHALL decrease it.

#### Scenario: Refund
- **WHEN** a user adds a refund of 30.00 in the category "Clothes"
- **THEN** the account balance increases by 30.00, spending in "Clothes" decreases by 30.00, and income does not change

#### Scenario: Negative amount
- **WHEN** a request adds an expense line of -5.00
- **THEN** the request is rejected

### Requirement: Exact amounts
The system SHALL store and return amounts exactly, with two decimal places. The system MUST reject amounts with more than two decimal places instead of rounding them.

#### Scenario: Sum of small amounts
- **WHEN** a user adds expenses of 0.10 and 0.20
- **THEN** their total is exactly 0.30

#### Scenario: Large amount
- **WHEN** a user adds income of 25000000.55 in a RUB account
- **THEN** exactly 25000000.55 is stored and shown

#### Scenario: Too many decimals
- **WHEN** a request contains the amount 10.005
- **THEN** the request is rejected

### Requirement: Split a transaction
The system SHALL let a user split one transaction into several lines with different categories, tags and notes. The system MUST reject a transaction when its total differs from the sum of its lines, counting income and refunds as positive and expenses as negative.

#### Scenario: Receipt with several categories
- **WHEN** a user records one payment of 87.40 as 60.00 Groceries, 20.00 Household and 7.40 Pets
- **THEN** one transaction with a total of -87.40 and three expense lines is saved

#### Scenario: Lines do not add up
- **WHEN** a request has a total of -87.40 and expense lines that add up to 80.00
- **THEN** the request is rejected and nothing is saved

#### Scenario: Lines of different types
- **WHEN** a request has a total of 3150.00 with an income line of 3000.00 and a refund line of 150.00
- **THEN** the transaction is saved, income increases by 3000.00 and spending decreases by 150.00

### Requirement: Category of a line
Every line SHALL have exactly one category. Income lines MUST use an income category. Expense and refund lines MUST use an expense category. The system MUST reject a transaction when any of its lines breaks this rule.

#### Scenario: Income with a category
- **WHEN** a user adds income of 3000.00 with the income category "Salary"
- **THEN** the income is saved in "Salary"

#### Scenario: Missing category
- **WHEN** a request adds a transaction with two lines and one of them has no category
- **THEN** the request is rejected and nothing is saved

#### Scenario: Category from the wrong list
- **WHEN** a request adds a refund line with the income category "Salary"
- **THEN** the request is rejected

### Requirement: Add a category during entry
The entry screen SHALL offer only categories that match the chosen type, and SHALL let the user create a new one without losing what was already entered.

#### Scenario: First expense
- **WHEN** a user enters an expense while no expense category exists
- **THEN** the user can create one on the entry screen and save the expense with it

#### Scenario: Change the type during entry
- **WHEN** a user chooses an expense category and then changes the type to income
- **THEN** the category is cleared and only income categories are offered

### Requirement: Edit and delete a transaction
The system SHALL let a user change any detail of a transaction, including its lines, and delete it. Balances and totals SHALL reflect the change immediately.

#### Scenario: Split an existing expense
- **WHEN** a user changes a saved expense of 50.00 into two lines of 30.00 and 20.00
- **THEN** the transaction keeps its total and the account balance does not change

#### Scenario: Archived category on an old entry
- **WHEN** a user edits the note of an expense whose category was archived
- **THEN** the change is saved and the category is kept

### Requirement: Protect against overwriting newer data
The system SHALL reject a change or deletion that is based on an outdated copy of a record. This applies to accounts, categories, tags, transactions and transfers.

#### Scenario: Two open tabs
- **WHEN** a user edits a transaction in one tab and then saves an older copy of it from another tab
- **THEN** the second save is rejected, the first change is kept, and the user is told to reload

### Requirement: List and filter entries
The system SHALL list transactions, both sides of transfers, opening balances and value updates, newest date first. The user SHALL be able to filter by account, category, tag and date range, and to combine filters. Long lists SHALL load in parts without missing or repeating entries.

#### Scenario: Combine filters
- **WHEN** a user filters by the tag "Renovation" and the category "Household"
- **THEN** the list shows only transactions with at least one line that has both

#### Scenario: Long list
- **WHEN** the ledger has more entries than one part holds and the user keeps scrolling
- **THEN** every entry appears exactly once

### Requirement: Quick entry on a phone
The web app SHALL allow adding a transaction on a screen 360 pixels wide without horizontal scrolling. The entry screen SHALL start with today's date and a single line, and SHALL accept a comma or a point as the decimal separator.

#### Scenario: Add an expense in a shop
- **WHEN** a user opens the entry screen on a phone, enters "12,50", and chooses an account and a category
- **THEN** the user can save an expense of 12.50 dated today without filling in anything else

### Requirement: Split on screen
The entry screen SHALL offer a split action that adds lines and shows how much of the total is not yet covered. Saving MUST be unavailable until nothing remains. All lines of one transaction entered on this screen have the same type.

#### Scenario: Remaining amount
- **WHEN** a user enters a total of 87.40 and lines of 60.00 and 20.00
- **THEN** the screen shows 7.40 remaining and the transaction cannot be saved yet

### Requirement: Filter by currency
The system SHALL let a user filter entries and their totals by currency, alone or together with the other filters.

#### Scenario: Entries in rubles
- **WHEN** a user filters by RUB
- **THEN** the list shows only entries of RUB accounts, and the totals show only RUB

### Requirement: Find transfers by category
The category filter SHALL also find a transfer with that category, on each of its sides that is in an on-budget account. Such a transfer MUST NOT change the income and spending totals. It does not match a tag filter.

#### Scenario: Exchange from savings
- **WHEN** a user filters by "Savings", which has an expense of 50.00 EUR and an exchange of 1000.00 EUR for 95000.00 RUB
- **THEN** the list shows the expense and both sides of the exchange, and spending is 50.00 EUR

#### Scenario: Transfer to a loan
- **WHEN** a user filters by "Home", which is the category of a transfer from a bank account to a tracking account
- **THEN** the list shows the side in the bank account only

#### Scenario: Category and tag
- **WHEN** a user filters by "Savings" and the tag "Trip"
- **THEN** the list shows no transfers

### Requirement: Transactions page
The web app SHALL list all entries on a page named "Transactions", together with the filters, the totals and a button for adding one. On a screen at least 1024 pixels wide, each entry SHALL be a row with the date, the shop or person, the categories, the note, the tags, the account and the amount in columns of their own. The note SHALL have the widest column. Who added an entry SHALL be shown when the entry is opened, and not in its row.

#### Scenario: Read the list on a computer
- **WHEN** a user opens the Transactions page on a computer
- **THEN** amounts are aligned in one column, the note and the tags of each entry are in their own columns, and the rows do not say who added the entries

#### Scenario: Who added a transaction
- **WHEN** Boris opens an expense that Anna added
- **THEN** the opened expense says that Anna added it

#### Scenario: Receipt with several categories
- **WHEN** an entry has three lines
- **THEN** its row shows the category and the amount of each line

#### Scenario: Opening balance
- **WHEN** a user chooses an opening balance or a value update in the list
- **THEN** the page of its account opens

### Requirement: Add from the Transactions page
The Transactions page SHALL have an Add button that is visible without scrolling when the page opens. It opens the form for an expense, income, refund or transfer. The page SHALL keep its filter while the form is open.

#### Scenario: Add on a computer
- **WHEN** a user filters by the account "Main", chooses Add and saves an expense of 12.50 EUR in "Main"
- **THEN** the expense appears in the list, the totals include it, and the filter is still "Main"

#### Scenario: Saved entry does not match the filter
- **WHEN** a user filters by the account "Main" and saves an expense in the account "Cash"
- **THEN** the page confirms what was saved, and the list still shows only "Main"

### Requirement: Add several in a row
After adding income, an expense or a refund, the user SHALL be able to continue with the next one without opening the form again. The type, the account and the date stay, everything else is empty, and the amount is ready to be typed. The page SHALL confirm what was saved. Saving and closing the form SHALL also be possible.

#### Scenario: Enter a stack of receipts
- **WHEN** a user saves an expense of 12.50 EUR dated December 3 in "Main" and continues with the next one
- **THEN** the page confirms 12.50 EUR, and the form has December 3 and "Main", with no amount, category, tags, shop or note

#### Scenario: Keyboard only
- **WHEN** a user fills in the form and presses Enter
- **THEN** the expense is saved and the next amount can be typed immediately

#### Scenario: Open the form again
- **WHEN** a user closes the form and opens it later
- **THEN** it starts with today's date

### Requirement: Keep typed text
The web app SHALL ask before it drops text that was typed in the form of a transaction or a transfer and not saved. A change of the filter MUST NOT drop it.

#### Scenario: Open another transaction
- **WHEN** a user has typed an amount and chooses another transaction in the list
- **THEN** the app asks first, and after "Keep" the form is unchanged

#### Scenario: Nothing typed
- **WHEN** a user opens the form and closes it without typing
- **THEN** it closes without a question

#### Scenario: Check an earlier payment
- **WHEN** a user has typed an amount and then searches the list for an earlier payment
- **THEN** the list shows the search result and the form is unchanged

### Requirement: Find by text
The system SHALL let a user filter entries by text. An entry matches when its shop or person, one of its notes, or the name of its account, of one of its categories or of one of its tags contains the text. A transfer also matches by the name of the other account. Upper and lower case MUST NOT matter in any language.

#### Scenario: Russian text
- **WHEN** a user searches for "пятёр"
- **THEN** an expense at "Пятёрочка" is found

#### Scenario: Characters with a special meaning
- **WHEN** a user searches for "100%" or "a.b"
- **THEN** only entries that contain exactly these characters are found

#### Scenario: Older entries
- **WHEN** the only match is several years old and the list has not loaded that far
- **THEN** it is found

#### Scenario: Together with other filters
- **WHEN** a user searches for "lidl" in December
- **THEN** the list shows only matches dated in December

### Requirement: Filter by type
The system SHALL let a user filter entries by expense, income, refund or transfer, alone or together with the other filters. Together with a category or a tag, the same line MUST meet all of them.

#### Scenario: Only refunds
- **WHEN** a user filters by refund
- **THEN** the list shows only transactions that have a refund line

#### Scenario: Only transfers
- **WHEN** a user filters by transfer
- **THEN** the list shows both sides of every transfer, and income and spending are zero
