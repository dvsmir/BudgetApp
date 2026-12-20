# Spec Delta

## MODIFIED Requirements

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

### Requirement: Skip or include duplicates
Possible duplicates SHALL be skipped by default, and the user SHALL be able to include each one. Value rows are never duplicates, because a value equal to the balance records nothing.

#### Scenario: Import the same file twice
- **WHEN** a user imports a file a second time without including anything
- **THEN** no transaction, transfer or value update is added

#### Scenario: Include a duplicate
- **WHEN** a user includes a possible duplicate and imports
- **THEN** that transaction is imported as well

## ADDED Requirements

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
