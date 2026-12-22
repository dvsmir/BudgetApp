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
The system SHALL let a user state the value of a tracking account on a date. The system SHALL record the difference from the balance at the end of that date as a value update, which MUST NOT count as income or spending. The value update SHALL have a reason, which starts as market change, and MAY have a payee and a note.

#### Scenario: An asset gains value
- **WHEN** a brokerage account has a balance of 10000.00 USD and a user states that it is now worth 10800.00
- **THEN** the balance becomes 10800.00, a value update of +800.00 is listed as a market change, and USD income does not change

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

### Requirement: Reason of a value update
Every value update SHALL have one of the reasons interest, dividend, costs and market change. The amount of a value update MUST NOT be zero, and a dividend MUST be above zero. Value updates recorded before reasons existed SHALL be market changes.

#### Scenario: Interest on a loan
- **WHEN** a user records interest of -310.25 EUR on the tracking account "Mortgage"
- **THEN** the balance of "Mortgage" falls by 310.25, and EUR spending does not change

#### Scenario: Negative dividend
- **WHEN** a request records a dividend of -5.00
- **THEN** the request is rejected with a message that a dividend is above zero

#### Scenario: Earlier value updates
- **WHEN** the app is upgraded with a value update of +800.00 recorded before
- **THEN** that value update is a market change

### Requirement: Enter the change of a value
The system SHALL let a user record a value update by its amount instead of the new value, with a date, a reason, and an optional payee and note. The balance SHALL change by that amount.

#### Scenario: Interest on savings
- **WHEN** a user records interest of +12.34 EUR with the payee "ABN AMRO" on the tracking account "Savings" on 2026-12-31
- **THEN** the balance of "Savings" rises by 12.34, the value update is listed as interest from "ABN AMRO", and EUR income does not change

#### Scenario: Costs of a broker
- **WHEN** a user records costs of -2.50 USD on the tracking account "Brokerage USD"
- **THEN** the balance falls by 2.50 and the value update is listed as costs

### Requirement: Change a value update
The system SHALL let a user change the reason, the payee and the note of a value update. Its amount and date SHALL NOT change. A different amount or date is a new value update after the old one is deleted. A change MUST be rejected when someone changed or deleted the value update meanwhile.

#### Scenario: Dividend recorded as interest
- **WHEN** a user changes the reason of a value update of +40.00 from interest to dividend
- **THEN** the value update is a dividend and the balance does not change

#### Scenario: Changed by the other person
- **WHEN** two users open the same value update, one changes its note, and then the other changes its reason
- **THEN** the second change is rejected with a message to reload

### Requirement: Value updates of an account
The page of a tracking account SHALL list its value updates, newest first, with their date, amount, reason, payee and note, and SHALL let the user change or delete each one there. The totals per reason are on the dashboard.

#### Scenario: Correct a reason
- **WHEN** a user opens the page of "Brokerage", finds a value update of +40.00 listed as interest, and changes it to dividend
- **THEN** the list shows it as a dividend, and the Dividends of "Brokerage" on the dashboard rise by 40.00

### Requirement: Regular repayments
A tracking account SHALL have a setting that says whether money paid to it is a regular repayment. It SHALL be off for a new account unless the user turns it on, and a user SHALL be able to change it at any time. An on-budget account MUST NOT have it. Changing it MUST NOT change any entry or balance.

#### Scenario: A mortgage
- **WHEN** a user turns on regular repayments for the tracking account "Mortgage", which has payments of earlier months
- **THEN** the setting is saved, the payments and the balance stay the same, and the dashboard counts these payments as repayments

#### Scenario: An on-budget account
- **WHEN** a request turns on regular repayments for an on-budget account
- **THEN** the request is rejected

#### Scenario: The type changes
- **WHEN** a user changes an unused tracking account with regular repayments to on-budget
- **THEN** the change is saved, and the account no longer has the setting
