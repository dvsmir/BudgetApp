# Spec Delta

## MODIFIED Requirements

### Requirement: Errors block the import
The system SHALL NOT import a file while any row or the file has an error. The page SHALL NOT let the user change rows, apart from their categories and tags. The user corrects every other error outside the app and chooses the file again.

#### Scenario: One wrong row
- **WHEN** one of 2000 rows has an error
- **THEN** the page offers no way to import, and says that the file must be corrected first

#### Scenario: Archived category fixed on the page
- **WHEN** the only error of a file is an archived category on one row, and the user chooses another category for that row
- **THEN** the file has no errors and can be imported

## ADDED Requirements

### Requirement: Change the category of a row
The Import page SHALL let the user choose the category of an income, expense, refund or transfer row, for a file in any format. Money out SHALL offer expense categories. Money in SHALL offer income and expense categories: an income category makes the row income, and an expense category makes it a refund. A transfer SHALL offer expense categories only where a transfer allows one, and no category. Value rows SHALL NOT change.

#### Scenario: Sort a card payment
- **WHEN** a row of -42.10 at "ALBERT HEIJN 1234" is in "To sort" and the user chooses "Groceries"
- **THEN** the row is an expense in "Groceries", and importing saves it so

#### Scenario: Money back
- **WHEN** a row of +35.00 from "ZALANDO" is income in "To sort" and the user chooses the expense category "Clothes"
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
- **WHEN** a file has 12 rows with payees such as "ALBERT HEIJN 1234" and "ALBERT HEIJN 1391", all in "To sort", and the user chooses "Groceries" for one of them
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
- **WHEN** the user changed a row from "To sort" to "Groceries" and undoes the change of that row
- **THEN** the row is in "To sort" again and is not marked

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
