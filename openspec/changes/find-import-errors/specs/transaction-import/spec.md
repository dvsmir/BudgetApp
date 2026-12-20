# Spec Delta

## ADDED Requirements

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
