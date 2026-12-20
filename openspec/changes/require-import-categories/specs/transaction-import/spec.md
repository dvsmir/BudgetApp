# Spec Delta

## MODIFIED Requirements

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

### Requirement: Change the category of a row
The Import page SHALL let the user choose the category of an income, expense, refund or transfer row, for a file in any format. Money out SHALL offer expense categories. Money in SHALL offer income and expense categories: an income category makes the row income, and an expense category makes it a refund. A transfer SHALL offer expense categories only where a transfer allows one, and no category. Value rows SHALL NOT change.

#### Scenario: Sort a card payment
- **WHEN** a row of -42.10 at "ALBERT HEIJN 1234" has no category and the user chooses "Groceries"
- **THEN** the row is an expense in "Groceries", and importing saves it so

#### Scenario: Money back
- **WHEN** a row of +35.00 from "ZALANDO" is income without a category and the user chooses the expense category "Clothes"
- **THEN** the row is a refund in "Clothes"

#### Scenario: Transfer between two budget accounts
- **WHEN** a row is a EUR transfer between two on-budget EUR accounts
- **THEN** the page offers no category for it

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

### Requirement: Changed cells
The page SHALL mark each changed category and tags cell, and SHALL show the file's own value of it. The user SHALL be able to undo the change of a row, which brings back the file's value, and to undo all changes at once.

#### Scenario: Back to the file's value
- **WHEN** the user changed a row without a category to "Groceries" and undoes the change of that row
- **THEN** the row has no category again, with its error, and is not marked
