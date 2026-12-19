# accounts Specification

## Purpose

Represents every place where the household holds money or value, each in its own currency, and always shows how much is there.

## Requirements

### Requirement: Create an account
The system SHALL let a user create an account with a unique name, a currency (EUR, USD or RUB), a type (on-budget or tracking), and an opening balance with its date. The opening balance can be negative or zero.

#### Scenario: Create a bank account
- **WHEN** a user creates the on-budget EUR account "Main" with an opening balance of 3000.00
- **THEN** the account appears in the list with a balance of 3000.00 EUR

#### Scenario: Create a loan
- **WHEN** a user creates a tracking account with an opening balance of -120000.00
- **THEN** the account is created with that negative balance

#### Scenario: Unsupported currency
- **WHEN** a request creates an account in a currency other than EUR, USD or RUB
- **THEN** the request is rejected and no account is created

### Requirement: Account types
The system SHALL accept income, expenses and refunds only in on-budget accounts. The balance of a tracking account SHALL change only through its opening balance, transfers and value updates.

#### Scenario: Expense in a tracking account
- **WHEN** a request adds an expense to a tracking account
- **THEN** the request is rejected with a message that names the account type as the reason

### Requirement: Account balance
The system SHALL show each account's balance in the account's own currency. The balance SHALL equal the exact sum of the opening balance and all entries in the account.

#### Scenario: Balance after entries
- **WHEN** an account with an opening balance of 100.00 receives income of 50.10 and an expense of 20.05
- **THEN** its balance is 130.05

#### Scenario: Balance after a deletion
- **WHEN** the expense of 20.05 is deleted
- **THEN** the balance is 150.10

### Requirement: Opening balance is not income
The system SHALL NOT count an opening balance as income or spending. A user SHALL be able to correct the opening balance and its date later.

#### Scenario: Opening balance in totals
- **WHEN** an account is created this month with an opening balance of 3000.00 EUR
- **THEN** this month's EUR income and spending totals do not change

#### Scenario: Correct the opening balance
- **WHEN** a user changes the opening balance from 3000.00 to 3100.00
- **THEN** the account balance increases by 100.00 and the totals do not change

### Requirement: Update the value of a tracking account
The system SHALL let a user state the value of a tracking account on a date. The system SHALL record the difference from the balance at the end of that date as a value update, which MUST NOT count as income or spending.

#### Scenario: An asset gains value
- **WHEN** a brokerage account has a balance of 10000.00 USD and a user states that it is now worth 10800.00
- **THEN** the balance becomes 10800.00, a value update of +800.00 is listed, and USD income does not change

#### Scenario: Value has not changed
- **WHEN** a user states a value equal to the balance on that date
- **THEN** no value update is recorded

#### Scenario: On-budget account
- **WHEN** a request states the value of an on-budget account
- **THEN** the request is rejected

### Requirement: Remove a value update
The system SHALL let a user delete a value update, which restores the balance without it.

#### Scenario: Delete a mistaken value
- **WHEN** a user deletes a value update of +800.00
- **THEN** the account balance decreases by 800.00

### Requirement: Currency and type are fixed once used
The system SHALL reject a change to an account's currency or type when the account has any entry besides its opening balance. The name can always be changed.

#### Scenario: Change the currency of a used account
- **WHEN** a user tries to change a EUR account with one expense to USD
- **THEN** the change is rejected and the account stays in EUR

#### Scenario: Fix a new account
- **WHEN** a user changes the currency of an account that has only an opening balance
- **THEN** the change is saved and the opening amount is kept in the new currency

### Requirement: Archive an account
The system SHALL let a user archive an account and restore it. An archived account SHALL keep its entries and balance, and MUST NOT be available for new entries.

#### Scenario: Archive a closed bank account
- **WHEN** a user archives an account
- **THEN** it is no longer offered when adding entries, and its past entries remain in lists and totals

### Requirement: Delete an unused account
The system SHALL let a user delete an account only when it has no entries besides its opening balance.

#### Scenario: Delete an account with entries
- **WHEN** a user tries to delete an account that has a transfer
- **THEN** the deletion is rejected with a message that suggests archiving

### Requirement: Bank account number
An account SHALL have an optional bank account number of at most 34 letters and digits, set when it is created or changed later, also once it is used or archived. Spaces and dots SHALL be ignored and letters stored in capitals. No two accounts MAY have the same number. A Dutch IBAN and the number in its last ten digits, without leading zeros, SHALL count as the same number.

#### Scenario: IBAN of a bank account
- **WHEN** a user creates the account "Joint EUR" with the number "nl91 abna 0417 1643 00"
- **THEN** the account shows the number NL91ABNA0417164300

#### Scenario: Number taken
- **WHEN** "Joint EUR" has the number NL91ABNA0417164300 and a user gives another account the number 417164300
- **THEN** the change is rejected with a message that "Joint EUR" has that number

#### Scenario: Remove a number
- **WHEN** a user clears the number of an account
- **THEN** the account has no number, and its entries do not change

#### Scenario: Number with other characters
- **WHEN** a request gives an account the number "NL91-ABNA"
- **THEN** the request is rejected with a message that a number has only letters and digits
