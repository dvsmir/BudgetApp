# transaction-import Specification

## Purpose

Brings transactions from files into the app, so that history and bank statements do not have to be typed in. The app reads one CSV format of its own. Other files are converted into it first, by a person or by AI.

## Requirements

### Requirement: Import page
The web app SHALL have an Import page with its own address, opened by an Import button next to Add on the Transactions page. The page SHALL use the full width of the screen. On a phone, the table of rows SHALL scroll sideways and the rest of the page SHALL fit the screen.

#### Scenario: Open the Import page
- **WHEN** a user chooses Import on the Transactions page
- **THEN** the Import page opens in place of the Transactions page

#### Scenario: Back to the transactions
- **WHEN** a user on the Import page goes back
- **THEN** the Transactions page shows again, with the filters it had

### Requirement: CSV file
The system SHALL accept a UTF-8 text file, with or without a byte order mark, with values separated by commas and quoted with double quotes when needed. The first line SHALL name the columns. Empty lines are ignored. Every other line SHALL have as many values as the first line.

#### Scenario: Text with a comma
- **WHEN** a note is written as `"Rent, March"`
- **THEN** the note is `Rent, March`

#### Scenario: Missing value
- **WHEN** a line has one value less than the first line
- **THEN** the file is rejected with a message that names the line

### Requirement: Columns of a file
The columns Date, Account, Amount and Type are required. Category, Payee, Note, Tags and Group are optional and can be left out. Column names SHALL be matched ignoring letter case and surrounding spaces, in any order. The system SHALL reject a file with an unknown column name, a repeated column name or a missing required column.

#### Scenario: Columns in another order
- **WHEN** a file starts with `type,amount,account,date`
- **THEN** it is read like a file with the columns in the documented order

#### Scenario: Misspelled column
- **WHEN** a file has a column `Catgory`
- **THEN** the file is rejected with a message that names the unknown column

#### Scenario: Optional columns left out
- **WHEN** a file has only the columns Date, Account, Amount and Type, and every row is part of a transfer or a value update
- **THEN** the columns are accepted

### Requirement: Size of a file
The system SHALL reject a file without rows, with more than 50000 rows, or larger than 10 MB, with a message that says why.

#### Scenario: Ten years at once
- **WHEN** a file has 25000 rows and 2 MB
- **THEN** it is checked as usual

#### Scenario: Too many rows
- **WHEN** a file has 60000 rows
- **THEN** it is rejected with a message that a file can have at most 50000 rows

### Requirement: Values of a row
Each row SHALL be one line of a transaction, one side of a transfer, or one value update. Date SHALL be a calendar date written as `YYYY-MM-DD`. Account SHALL be the name of an existing account that is not archived, ignoring letter case, and the amount is in its currency. Amount SHALL be a number with a dot before at most two decimals, an optional minus sign, and no thousands separator or currency sign. Payee, note, category and tag names follow the same limits as in the forms.

#### Scenario: An expense
- **WHEN** a row is `2026-03-02,Joint EUR,-42.10,expense,Groceries,Albert Heijn,,,`
- **THEN** the preview shows an expense of 42.10 EUR in "Joint EUR" for "Groceries", paid to "Albert Heijn"

#### Scenario: Unknown account
- **WHEN** a row names the account "Joint EURO" and no account has that name
- **THEN** the row has an error in the column Account

#### Scenario: Thousands separator
- **WHEN** a row has the amount `-1,234.56` in a quoted value
- **THEN** the row has an error in the column Amount

#### Scenario: Whole rubles
- **WHEN** a row of a RUB account has the amount `27000`
- **THEN** the amount is 27000.00 RUB

### Requirement: Type of a row
Type SHALL be `income`, `expense`, `refund`, `transfer`, `value`, `interest`, `dividend`, `costs` or `change`, ignoring letter case. Expense amounts SHALL be below zero, income and refund amounts above zero, and transfer amounts not zero. Category SHALL be required for income, expense and refund rows, and is optional for a transfer. Tags are names separated by `;`, allowed only on expense and refund rows.

#### Scenario: Sign does not match the type
- **WHEN** a row has the type expense and the amount 42.10
- **THEN** the row has an error in the column Amount saying that an expense is below zero

#### Scenario: Expense without category
- **WHEN** an expense row has no category
- **THEN** the row has an error in the column Category

#### Scenario: Tag on income
- **WHEN** an income row has a tag
- **THEN** the row has an error in the column Tags

#### Scenario: Unknown type
- **WHEN** a row has the type `fee`
- **THEN** the row has an error in the column Type that lists the nine types

### Requirement: Split transaction in a file
Income, expense and refund rows with the same Group SHALL form one transaction with one line per row. They MUST have the same account and date, and at most one distinct payee. A single row without a Group is a transaction with one line. The note of a single row SHALL be the note of the transaction. In a split transaction, the note of each row SHALL be the note of its line.

#### Scenario: Two categories in one purchase
- **WHEN** two rows with Group S1 are -80.00 EUR for "Groceries" and -25.00 EUR for "Household", both at Lidl on 2026-03-04
- **THEN** one transaction of -105.00 EUR is imported with two lines

#### Scenario: Different dates in one group
- **WHEN** two expense rows with the same Group have different dates
- **THEN** both rows have an error in the column Group

### Requirement: Transfer in a file
Exactly two transfer rows with the same Group SHALL form one transfer, from the account with the amount below zero to the account with the amount above zero. They MUST be in two different accounts. In the same currency, both amounts MUST be equal apart from the sign. The dates MAY differ. A transfer row without a Group, or a Group with one, three or more transfer rows, or with transfer rows mixed with other types, is an error.

#### Scenario: Euros into rubles
- **WHEN** a row moves -300.00 from "Joint EUR" on 2026-03-09 and a row with the same Group adds 27000 to "Rubles cash" on 2026-03-10
- **THEN** one transfer is imported, and EUR and RUB income and spending do not change

#### Scenario: One side is missing
- **WHEN** a Group has only one transfer row
- **THEN** that row has an error in the column Group saying that a transfer needs two rows

### Requirement: Category and note of a transfer in a file
A transfer row MUST NOT have a payee or tags. The category and the note of the transfer SHALL be taken from its rows, and when both rows have one, they MUST be the same. A category is allowed only where a transfer entered in the app allows it.

#### Scenario: Different notes
- **WHEN** the two rows of a transfer have different notes
- **THEN** both rows have an error in the column Note

#### Scenario: Category on one row
- **WHEN** only the row leaving "Joint EUR" names the category "Travel" and the other row goes to a tracking account
- **THEN** the transfer is imported with the category "Travel"

#### Scenario: Payee on a transfer
- **WHEN** a transfer row has a payee
- **THEN** the row has an error in the column Payee

### Requirement: Value update in a file
A value row SHALL state what a tracking account is worth at the end of its date. On import, the system SHALL record the difference from the balance at the end of that date, including the rows of the same file, as a value update with the reason market change, as when a user states a value. A value row MUST be in a tracking account, MAY have a note, and MUST NOT have a category, payee, tags or group. When the value equals the balance, no value update is recorded.

#### Scenario: Brokerage at the end of a month
- **WHEN** a brokerage account has 10000.00 USD at the end of 2026-03-31 and a value row states 10800.00 for that date
- **THEN** a value update of +800.00 USD is recorded as a market change and USD income does not change

#### Scenario: On-budget account
- **WHEN** a value row names an on-budget account
- **THEN** the row has an error in the column Account

#### Scenario: Value with a note
- **WHEN** a value row has the note "Statement of March"
- **THEN** the value update is recorded with that note

### Requirement: Check before import
Choosing a file SHALL check it completely without saving anything. The page SHALL show the file name, the number of rows, the first and last date, every row with its line number in the file and its values, every error at its line and column with a message, the categories and tags the import will create, and the possible duplicates.

#### Scenario: Nothing saved by a check
- **WHEN** a user checks a file and leaves the page
- **THEN** no transaction, category or tag has been added

#### Scenario: Error beside its column
- **WHEN** line 191 has no type
- **THEN** the row of line 191 shows the message beside the column Type

### Requirement: Summary per account
The check SHALL show, for each account in the file, the number of transactions, the totals per type, the balance now and the balance after the import.

#### Scenario: Balance after the import
- **WHEN** "Joint EUR" has a balance of 1000.00 and the file adds rows of +2500.00 and -42.10 to it
- **THEN** the summary of "Joint EUR" shows 1000.00 now and 3457.90 after the import

### Requirement: Choose which rows to show
The page SHALL let the user show all rows, or only rows with errors, possible duplicates, or new categories or tags, and limit the rows to one account.

#### Scenario: Look at the errors
- **WHEN** a file of 2000 rows has 3 rows with errors and the user shows only errors
- **THEN** the table lists those 3 rows, each with its line number

### Requirement: Errors block the import
The system SHALL NOT import a file while any row or the file has an error. The page SHALL NOT let the user change rows, apart from their categories and tags. The user corrects every other error outside the app and chooses the file again. For a statement, the message about errors SHALL say that rows without a category are sorted on the page.

#### Scenario: One wrong row
- **WHEN** one of 2000 rows has an error
- **THEN** the page offers no way to import, and says that the file must be corrected first

#### Scenario: Archived category fixed on the page
- **WHEN** the only error of a file is an archived category on one row, and the user chooses another category for that row
- **THEN** the file has no errors and can be imported

#### Scenario: Rows of a statement to sort
- **WHEN** 12 rows of a statement have no category
- **THEN** the message says that 12 rows have errors, lists their lines, and says to choose a category for each row without one

### Requirement: Accounts missing from the app
The import SHALL NOT create accounts by itself. When rows name an account that does not exist, the check SHALL list each such name once, with the number of its rows and its first date. An archived account is not missing.

#### Scenario: Missing account not created
- **WHEN** a file names an account that does not exist and the user does not create it
- **THEN** no account is created, and the rows of that account keep their error in the column Account

#### Scenario: Archived account named in a file
- **WHEN** a file names an archived account
- **THEN** the check does not list it as missing, and its rows have an error saying that the account is archived

### Requirement: Create a missing account
The Import page SHALL offer to create each missing account, with the name from the file and the currency, type and opening balance that the user chooses. The opening date SHALL start as the first date of its rows. After the account is created, the page SHALL check the file again without the user choosing it again.

#### Scenario: Create a missing account
- **WHEN** 187 rows of a file name the account "ABN", no account has that name, and the user creates it from the Import page as an on-budget EUR account with an opening balance of 0.00
- **THEN** the account "ABN" exists, the file is checked again, and its 187 rows have no error in the column Account

### Requirement: New categories and tags
When a row names a category that does not exist, the import SHALL create it as an income category for income rows, or as an expense category without a group for expense, refund and transfer rows. When a row names a tag that does not exist, the import SHALL create it. Names SHALL be matched ignoring letter case. The check SHALL list every category and tag that will be created. A row that names an archived category or tag SHALL have an error.

#### Scenario: Categories of the spreadsheet
- **WHEN** a file uses 33 category names and 30 of them do not exist
- **THEN** the check lists the 30 new categories with their types, and they are created only when the user imports

#### Scenario: Different letter case
- **WHEN** the category "Groceries" exists and a row names "groceries"
- **THEN** the row uses "Groceries" and no category is created

#### Scenario: Archived category
- **WHEN** a row names an archived category
- **THEN** the row has an error in the column Category saying that the category is archived

### Requirement: Possible duplicates
A transaction from the file SHALL be a possible duplicate when an existing transaction in the same account has the same date, the same total and the same payee, ignoring letter case and surrounding spaces. A transfer from the file SHALL be a possible duplicate when an existing transfer has the same accounts, dates and amounts. Each existing transaction or transfer SHALL match at most one in the file. Rows within the file are never duplicates of each other.

#### Scenario: The same file twice
- **WHEN** a user imports a file and then checks the same file again
- **THEN** every transaction and transfer of the file is a possible duplicate

#### Scenario: Two coffees, one already entered
- **WHEN** a file has two expenses of -3.50 EUR at the same café on the same day, and one such expense already exists
- **THEN** one of them is a possible duplicate and the other is not

### Requirement: Skip or include duplicates
Possible duplicates SHALL be skipped by default, and the user SHALL be able to include each one. Value rows are never duplicates, because a value equal to the balance records nothing.

#### Scenario: Import the same file twice
- **WHEN** a user imports a file a second time without including anything
- **THEN** no transaction, transfer or value update is added

#### Scenario: Include a duplicate
- **WHEN** a user includes a possible duplicate and imports
- **THEN** that transaction is imported as well

### Requirement: Import all at once
Importing SHALL save every transaction, transfer, value update, category and tag of the file at once, or nothing. The system SHALL check the file again when the user imports. When the result differs from what the user saw, because the data has changed meanwhile, the system SHALL import nothing and show the new check.

#### Scenario: Import a file
- **WHEN** a user imports a checked file of 2045 rows without errors
- **THEN** all of them are added, the account balances change accordingly, and the page says how many transactions were imported

#### Scenario: The other person added a duplicate meanwhile
- **WHEN** a user checks a file, the other person then enters one of its expenses by hand, and the user imports
- **THEN** nothing is imported and the page shows the new check with that row as a possible duplicate

### Requirement: Imported transactions are ordinary
Imported transactions SHALL be created by the user who imported them, and can be changed and deleted like any other transaction.

#### Scenario: Who added it
- **WHEN** Boris imports a file
- **THEN** the imported transactions show that Boris added them

#### Scenario: Correct an imported expense
- **WHEN** a user changes the category of an imported expense
- **THEN** the change is saved as for any other expense

### Requirement: List of imports
The Import page SHALL list earlier imports that were not undone, newest first, each with the file name, who imported it, when, and the number of transactions.

#### Scenario: After an import
- **WHEN** Anna imports "Transactions 2026.csv" with 2045 transactions
- **THEN** the list starts with that file, Anna, the time and 2045

### Requirement: Undo an import
A user SHALL be able to undo an import after confirming. Undoing SHALL delete its transactions, transfers and value updates, also when they were changed later, and the categories and tags that it created and that nothing uses any more, including budget assignments. The confirmation SHALL say how many of its transactions were changed after the import. An undone import SHALL leave the list.

#### Scenario: Undo the wrong file
- **WHEN** a user undoes an import of 2045 transactions that created 30 categories
- **THEN** the 2045 transactions are gone, the balances are as before, and the 30 categories are deleted

#### Scenario: A category in use
- **WHEN** an import created the category "Bikes", and later a user entered an expense for "Bikes" by hand
- **THEN** undoing the import keeps "Bikes"

#### Scenario: Changed after the import
- **WHEN** a user changed the category of 2 imported transactions and then chooses to undo the import
- **THEN** the confirmation says that 2 transactions were changed after the import

### Requirement: Description of the format
The project SHALL describe the CSV format in a document with every column, every rule and an example file, written so that a person or an AI can convert another export into it.

#### Scenario: Convert a bank statement
- **WHEN** a user gives the document and a bank statement to an AI and asks for the app's format
- **THEN** the document says everything needed to write a file that passes the check, apart from choosing the categories

### Requirement: Change the category of a row
The Import page SHALL let the user choose the category of an income, expense, refund or transfer row, for a file in any format. Money out SHALL offer expense categories. Money in SHALL offer the categories of its selected type: an income category makes the row income, and an expense category makes it a refund. A transfer SHALL offer expense categories only where a transfer allows one, and no category. Value rows SHALL NOT change.

#### Scenario: Sort a card payment
- **WHEN** a row of -42.10 at "ALBERT HEIJN 1234" has no category and the user chooses "Groceries"
- **THEN** the row is an expense in "Groceries", and importing saves it so

#### Scenario: Money back
- **WHEN** a row of +35.00 from "ZALANDO" is income without a category and the user selects Refund and chooses the expense category "Clothes"
- **THEN** the row is a refund in "Clothes"

#### Scenario: Transfer between two budget accounts
- **WHEN** a row is a EUR transfer between two on-budget EUR accounts
- **THEN** the page offers no category for it

### Requirement: Change the tags of a row
The Import page SHALL let the user choose the tags of an expense or refund row. When a change of category makes a row income, its tags SHALL be removed.

#### Scenario: Tag a holiday purchase
- **WHEN** the user adds the tag "Holiday" to an expense row
- **THEN** importing saves the expense with the tag "Holiday"

#### Scenario: Refund becomes income
- **WHEN** a refund row has the tag "Kids" and the user chooses the income category "Gifts" for it
- **THEN** the row is income in "Gifts" without tags

### Requirement: New names on the Import page
On the Import page, the user SHALL be able to type the name of a category or tag that does not exist. The page SHALL NOT create it then. The check SHALL list it with the other new names, the import SHALL create it, and undoing the import SHALL delete it when nothing else uses it. A name that exists, ignoring letter case, SHALL be used instead of a new one.

#### Scenario: New category while sorting
- **WHEN** the user types the new expense category "Bikes" for a row and leaves the page without importing
- **THEN** no category "Bikes" exists

#### Scenario: Undo removes it
- **WHEN** the user imports with the new category "Bikes" and then undoes the import
- **THEN** "Bikes" is deleted, unless something else uses it

### Requirement: Same payee
After the user chooses a category for a row, the page SHALL offer to apply it to the other rows of the file with the same payee that the user has not changed and that can have that category. Payees SHALL be compared ignoring letter case, digits, punctuation and repeated spaces. The offer SHALL say how many rows it changes. Rows without a payee SHALL NOT be offered.

#### Scenario: Every visit to one shop
- **WHEN** a file has 12 rows with payees such as "ALBERT HEIJN 1234" and "ALBERT HEIJN 1391", all without a category, and the user chooses "Groceries" for one of them
- **THEN** the page offers to apply "Groceries" to the 11 other rows, and after the user accepts, all 12 are in "Groceries"

#### Scenario: A row changed by hand
- **WHEN** the user has chosen "Household" for one "ALBERT HEIJN" row and then applies "Groceries" to the same payee from another row
- **THEN** the row in "Household" keeps "Household"

#### Scenario: Income category and money out
- **WHEN** the user chooses the income category "Salary" for money in from "Acme B.V.", and the file also has money out to "Acme B.V."
- **THEN** the offer does not count or change the rows of money out

### Requirement: Check after a change
Each change of a category or tags SHALL check the file again, with the changes, without saving anything. The page SHALL keep showing the rows that the user was looking at. Importing SHALL import the file with the changes that the user saw, under the same rules for data that changed meanwhile.

#### Scenario: New name appears in the list
- **WHEN** the user chooses the new category "Bikes" for a row
- **THEN** the check lists "Bikes" as a new category

#### Scenario: The other person archived a category meanwhile
- **WHEN** the user chose "Sport" for a row, the other person then archives "Sport", and the user imports
- **THEN** nothing is imported and the page shows the new check, with an error at that row's category

### Requirement: Changed cells
The page SHALL mark each changed category and tags cell, and SHALL show the file's own value of it. The user SHALL be able to undo the change of a row, which brings back the file's value, and to undo all changes at once.

#### Scenario: Back to the file's value
- **WHEN** the user changed a row without a category to "Groceries" and undoes the change of that row
- **THEN** the row has no category again, with its error, and is not marked

### Requirement: Keep changes
While a file has changes that are not imported, the page SHALL ask before the user leaves it, chooses another file, or closes the tab, as the transaction forms do with typed text. A filter or the choice of rows to show MUST NOT drop the changes.

#### Scenario: Leave with changes
- **WHEN** the user changed 20 categories and goes back to the transactions
- **THEN** the page asks first, and after "Keep" the changes are still there

#### Scenario: Show only errors
- **WHEN** the user changed 20 categories and then shows only rows with errors
- **THEN** the changes are kept and the page does not ask

### Requirement: Changes in a saved CSV
When the user saves the rows of a file as CSV, the file SHALL have the changed categories and types, and the changed tags.

#### Scenario: Save after sorting
- **WHEN** the user sorted 30 rows of an MT940 file and saves it as CSV
- **THEN** the CSV file has those 30 rows with the chosen categories

### Requirement: Value change in a file
A row of the type `interest`, `dividend`, `costs` or `change` SHALL record a value update of its amount in a tracking account, with that reason, where `change` is a market change. Its amount MUST NOT be zero, and a dividend MUST be above zero. It MAY have a payee and a note, and MUST NOT have a category, tags or group. In an on-budget account, such a row SHALL be an error that suggests income or expense.

#### Scenario: Interest on savings
- **WHEN** a row is `2026-12-31,Savings,12.34,interest,,ABN AMRO,,,`
- **THEN** importing records interest of +12.34 on "Savings" from "ABN AMRO", and EUR income does not change

#### Scenario: Costs in a bank account
- **WHEN** a costs row names the on-budget account "Joint EUR"
- **THEN** the row has an error in the column Account saying that costs in an on-budget account are an expense

#### Scenario: Interest before a value
- **WHEN** a file has interest of +12.34 on "Savings" on 2026-12-31 and a value row of the same date
- **THEN** the value row's difference counts the interest, as it counts other rows of the file

### Requirement: Duplicates of change rows
A change row SHALL be a possible duplicate when an existing value update in the same account has the same date, amount and payee, ignoring letter case and surrounding spaces, whatever its reason. Each existing value update SHALL match at most one row of the file.

#### Scenario: Interest entered by hand
- **WHEN** a user recorded interest of +12.34 on "Savings" on 2026-12-31 by hand, and a file has an interest row of 12.34 for "Savings" on that date, both without a payee
- **THEN** that row is a possible duplicate

#### Scenario: Reason corrected since
- **WHEN** an imported interest of +40.00 from "Broker" was changed to a dividend, and a file has the same row as interest again
- **THEN** that row is a possible duplicate

### Requirement: Reason on the Import page
The Import page SHALL let the user choose the reason of an interest, dividend, costs or change row, as it lets the user choose a category. A dividend SHALL be offered only for amounts above zero. The same payee offer, the marking of changed cells, undoing a change and keeping changes SHALL work as for categories.

#### Scenario: Dividend imported as interest
- **WHEN** a row of +40.00 from "Broker" is interest and the user chooses dividend
- **THEN** importing records a dividend of +40.00

#### Scenario: Every payout of a broker
- **WHEN** a file has 12 interest rows of money in from "Broker" and the user chooses dividend for one of them
- **THEN** the page offers to apply dividend to the 11 other rows

### Requirement: Lines with errors in the message
When rows of a file have errors, the message about them at the top of the check SHALL list the line numbers of those rows, in the order of the file. With more than 10 such rows, it SHALL list the first 10 and say how many more there are. The list SHALL follow every new check.

#### Scenario: A few errors
- **WHEN** a file of 600 rows has errors on lines 12, 450 and 590
- **THEN** the message says that 3 rows have errors, on lines 12, 450 and 590

#### Scenario: Many errors
- **WHEN** a file has 40 rows with errors
- **THEN** the message lists the line numbers of the first 10 and says that there are 30 more

#### Scenario: An error fixed on the page
- **WHEN** a file has errors on lines 12 and 450, and the user chooses another category for line 12 in place of an archived one
- **THEN** the new check lists only line 450

### Requirement: Go to a row with an error
Each line number in the message about errors SHALL lead to its row in the table. The page SHALL show the rows up to that line if they are not shown yet, bring the row into view and put the focus on it. If the chosen rows or the chosen account would hide the row, the page SHALL show all rows of all accounts first.

#### Scenario: An error beyond the rows shown
- **WHEN** a file of 600 rows shows its first 200 rows, and the user follows line 450 in the message
- **THEN** the row of line 450 is in view and has the focus, with its error beside its column

#### Scenario: An error hidden by the filters
- **WHEN** the table shows only possible duplicates of "Joint EUR", and the user follows line 12 of a row of "Savings" with an error
- **THEN** the table shows all rows of all accounts, and the row of line 12 is in view and has the focus

### Requirement: Show only the rows with errors from the message
The message about errors SHALL offer to show only the rows with errors. Doing so SHALL show only rows with errors, of all accounts.

#### Scenario: Show only these
- **WHEN** a file of 2000 rows has 3 rows with errors, the table shows the rows of one account, and the user chooses to show only the rows with errors from the message
- **THEN** the table lists those 3 rows, of every account

### Requirement: A row with an error stands out
In the table of rows, a row with an error SHALL be marked as a whole, and its line number SHALL be marked as having an error, also for a screen reader. The cell of each error SHALL stay marked, with its message.

#### Scenario: Scrolling through a long file
- **WHEN** the user scrolls through the rows and line 191 has no type
- **THEN** the row of line 191 is marked as a row with an error, its line number reads as having an error, and the message is beside the column Type

### Requirement: Calculated interest in the check
The balances that the check of a file shows, and the balance that a value row is compared with, SHALL include the calculated interest of repayments, both of those in the app and of those that the file adds. The interest SHALL NOT be a row of the file or count as a transaction.

#### Scenario: A payment in a statement
- **WHEN** "Mortgage" has a balance of -120000.00 and interest of 30%, and a statement of "Joint EUR" has a payment of 1000.00 to it
- **THEN** the check shows a balance of -119300.00 for "Mortgage" after the import, the balance of "Joint EUR" falls by 1000.00, and the balance of "Mortgage" is -119300.00 after importing

#### Scenario: Value row after a payment
- **WHEN** a file has a payment of 1000.00 to that "Mortgage" and a value row of -119310.00 on a later date
- **THEN** importing records a value update of -10.00

#### Scenario: A skipped duplicate
- **WHEN** the payment is skipped as a possible duplicate
- **THEN** its interest is counted once, for the payment that the app has

### Requirement: Income or refund for money in
For a row of money in, the Import page SHALL let the user select income or refund, starting with the type of the row. Income SHALL offer only income categories, and refund only expense categories. A new category typed for the row SHALL have the type that is offered. Selecting a type SHALL NOT change the row until a category is chosen.

#### Scenario: Income offers income categories
- **WHEN** the user opens the category of an income row, and the app has the income category "Salary" and the expense category "Groceries"
- **THEN** Income is selected, "Salary" is offered and "Groceries" is not

#### Scenario: Refund offers expense categories
- **WHEN** the user opens the category of a refund row
- **THEN** Refund is selected and only expense categories are offered

#### Scenario: Select a type without choosing a category
- **WHEN** an income row is in "Salary", and the user selects Refund and closes the editor
- **THEN** the row is still income in "Salary"

#### Scenario: New category for a refund
- **WHEN** the user selects Refund for a row of money in and types the new category "Bikes"
- **THEN** the row is a refund in "Bikes", and the check lists "Bikes" as a new expense category

#### Scenario: Undo a change of the type
- **WHEN** the user has made an income row a refund in "Clothes" and undoes the change
- **THEN** the row is income again, and the editor selects Income and offers only income categories
