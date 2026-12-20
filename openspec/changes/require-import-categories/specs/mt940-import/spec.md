# Spec Delta

## ADDED Requirements

### Requirement: Rows to sort
A row whose payee has no usable history, or that has no payee, SHALL be an expense without a category for money out, and income without a category for money in. The import MUST NOT create a category for such rows. When the row is imported, its missing category SHALL be an error in its column Category, which the user fixes by choosing a category on the Import page. A row skipped as a possible duplicate SHALL have no such error.

#### Scenario: New shop
- **WHEN** a row of money out has a payee that no transaction in the app has
- **THEN** the row is an expense without a category, with the error "Choose a category." in its column Category, and the file cannot be imported

#### Scenario: Sorted on the page
- **WHEN** the only error of a statement is a row of money out without a category, and the user chooses "Groceries" for it
- **THEN** the file has no errors, and importing saves the row as an expense in "Groceries"

#### Scenario: No category is created
- **WHEN** no category "To sort" exists and a statement has rows without history, which the user sorts and imports
- **THEN** the check lists no new category for them, and no category "To sort" is created

#### Scenario: An overlapping statement
- **WHEN** a statement has 3 rows without history that are skipped as possible duplicates of transactions entered by hand
- **THEN** those 3 rows have no error, and when the user includes one of them, it has the error until it gets a category

## MODIFIED Requirements

### Requirement: Categories that history skips
Learning SHALL skip a transaction whose category for the row's direction is archived or is "To sort", and use the latest one before it. Money out SHALL learn only from transactions with an expense line. Only transactions in the app count, not other rows of the file.

#### Scenario: Still to sort
- **WHEN** the latest transaction with the payee "Kruidvat" is in "To sort", left by an earlier import, and the one before it is in "Household"
- **THEN** a new row with the payee "Kruidvat" is in "Household"

#### Scenario: Archived category
- **WHEN** the only transaction with the payee "Gym" is in the archived category "Sport"
- **THEN** a row with the payee "Gym" has no category

### Requirement: Transfer between own accounts
An entry whose other party's IBAN is the bank account number of another app account SHALL be one side of a transfer to or from that account, not income or spending. Its category SHALL be that of the latest transfer between the same two accounts when the transfer allows one, and none otherwise. Its note SHALL be the entry's note.

#### Scenario: To the savings account
- **WHEN** "Joint EUR" pays 500.00 to the IBAN of the app account "Savings"
- **THEN** the row is a transfer from "Joint EUR" to "Savings", and income and spending do not change

#### Scenario: Unknown IBAN
- **WHEN** an entry pays an IBAN that no app account has
- **THEN** the row is an expense with a learned category, or without a category to choose

### Requirement: Description of MT940 import
The import document SHALL describe how an MT940 file is read: how accounts are found by number, how payees and notes are taken, how types and categories are chosen, how transfers between own accounts are found, and how rows without a category are sorted on the Import page before the import.

#### Scenario: Why a row is in To sort
- **WHEN** a user reads the document after a check and wonders why a row has no category
- **THEN** it says that rows without history have no category instead of going to a category "To sort", that each needs one before the file can be imported, and that sorting them teaches the next import

## REMOVED Requirements

### Requirement: To sort
**Reason**: Rows without history no longer go into a category of their own that the import creates. They get no category, and the user chooses one before importing.
**Migration**: An existing category "To sort" stays a normal category, which learning skips. Its transactions can be moved to other categories, and it can be archived.
