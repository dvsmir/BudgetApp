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
The system SHALL accept income, expenses and refunds only in on-budget accounts. The balance of a tracking account SHALL change only through its opening balance, transfers, value updates and the calculated interest of repayments.

#### Scenario: Expense in a tracking account
- **WHEN** a request adds an expense to a tracking account
- **THEN** the request is rejected with a message that names the account type as the reason

### Requirement: Account balance
The system SHALL show each account's balance in the account's own currency. The balance SHALL equal the exact sum of the opening balance, all entries in the account and the calculated interest of its repayments.

#### Scenario: Balance after entries
- **WHEN** an account with an opening balance of 100.00 receives income of 50.10 and an expense of 20.05
- **THEN** its balance is 130.05

#### Scenario: Balance after a deletion
- **WHEN** the expense of 20.05 is deleted
- **THEN** the balance is 150.10

#### Scenario: Balance of a loan with an interest percentage
- **WHEN** "Mortgage" has an opening balance of -120000.00, interest of 30% from 2026-01-01, and one payment of 1000.00 on 2026-01-02
- **THEN** its balance is -119300.00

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
The system SHALL reject a change to an account's currency or type when the account has any entry besides its opening balance, or planned savings. The name can always be changed.

#### Scenario: Change the currency of a used account
- **WHEN** a user tries to change a EUR account with one expense to USD
- **THEN** the change is rejected and the account stays in EUR

#### Scenario: Fix a new account
- **WHEN** a user changes the currency of an account that has only an opening balance
- **THEN** the change is saved and the opening amount is kept in the new currency

#### Scenario: Account with planned savings
- **WHEN** a user tries to change the type of a new account that has savings planned
- **THEN** the change is rejected and the plan is kept

### Requirement: Archive an account
The system SHALL let a user archive an account and restore it. An archived account SHALL keep its entries and balance, and MUST NOT be available for new entries.

#### Scenario: Archive a closed bank account
- **WHEN** a user archives an account
- **THEN** it is no longer offered when adding entries, and its past entries remain in lists and totals

### Requirement: Delete an unused account
The system SHALL let a user delete an account only when it has no entries besides its opening balance and no planned savings.

#### Scenario: Delete an account with entries
- **WHEN** a user tries to delete an account that has a transfer
- **THEN** the deletion is rejected with a message that suggests archiving

#### Scenario: Delete an account with planned savings
- **WHEN** a user tries to delete an account that has 300.00 EUR of savings planned and no entries
- **THEN** the deletion is rejected with a message that names the planned savings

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

### Requirement: Interest percentages of repayments
A tracking account with regular repayments SHALL have any number of interest percentages, each from 0 to 100 with at most two decimals and valid from a date. No two SHALL have the same date. A user SHALL be able to add, change and remove them at any time. They SHALL apply only while the account has regular repayments. Changing them MUST NOT change any entry.

#### Scenario: Enter a percentage
- **WHEN** a user enters 30% from 2026-01-01 for "Mortgage", which has payments since 2026-01-02
- **THEN** the percentage is saved, the payments stay the same, and the debt rises by 30% of these payments

#### Scenario: Not a valid percentage
- **WHEN** a request gives an account a percentage of 100.01, of -1 or of 33.333, or two percentages from the same date
- **THEN** the request is rejected and nothing changes

#### Scenario: An account without regular repayments
- **WHEN** a request gives percentages to an on-budget account, or to a tracking account without regular repayments
- **THEN** the request is rejected

#### Scenario: Regular repayments are turned off and on
- **WHEN** a user turns off regular repayments for "Mortgage" and later turns them on again
- **THEN** no interest is calculated while they are off, and afterwards the percentages apply as before

### Requirement: Calculated interest
For each transfer from an on-budget account to a tracking account with regular repayments, the system SHALL calculate interest as the percentage valid on the date the money arrives, of the amount that arrives, rounded to the nearest hundredth with halves away from zero. The interest SHALL lower the balance on that date. A date before the first percentage has no interest. The interest MUST NOT be saved or listed as an entry.

#### Scenario: Split of a payment
- **WHEN** 1000.00 EUR is paid to "Mortgage" with interest of 30%
- **THEN** the interest is 300.00, the debt falls by 700.00, and the bank account falls by 1000.00

#### Scenario: Another percentage in the next year
- **WHEN** "Mortgage" has 30% from 2026-01-01, a user adds 29.5% from 2027-01-01, and 1000.00 is paid in December 2026 and in January 2027
- **THEN** the interest is 300.00 in December and 295.00 in January

#### Scenario: Payment before the first percentage
- **WHEN** the first percentage is from 2026-01-01 and 1000.00 was paid on 2025-12-02
- **THEN** that payment has no interest and lowers the debt by 1000.00

#### Scenario: Rounding
- **WHEN** 1234.50 is paid with interest of 33.33%
- **THEN** the interest is 411.46

#### Scenario: A larger loan
- **WHEN** the bank pays 10000.00 from "Mortgage" to a bank account
- **THEN** no interest is calculated for it

#### Scenario: A payment is corrected
- **WHEN** a user changes a payment from 1000.00 to 900.00, or deletes it
- **THEN** its interest is 270.00, or there is none

### Requirement: State the value of a loan with calculated interest
When a user states the value of an account on a date, the system SHALL compare it with the balance including the calculated interest to the end of that date.

#### Scenario: Yearly correction
- **WHEN** the balance of "Mortgage" is -111600.00 with calculated interest, and a user states -111650.00 from the bank's overview with the reason interest
- **THEN** a value update of -50.00 is recorded as interest, and the balance is -111650.00

### Requirement: List of repayments
The page of a tracking account with regular repayments SHALL list the transfers from on-budget accounts to it, newest first, each with its date, the amount paid, the calculated interest and the amount repaid, and their totals per year.

#### Scenario: Payments of a mortgage
- **WHEN** a user opens the page of "Mortgage", which received 1000.00 on 2026-01-02 with interest of 30%
- **THEN** the list shows 1000.00 paid, 300.00 interest and 700.00 repaid on that date

### Requirement: Interest that counts twice
While a user edits interest percentages, the page SHALL say how many value updates with the reason interest the account has from the earliest percentage's date on, and their sum, and that they count in addition to the calculated interest. This MUST NOT prevent saving.

#### Scenario: Interest entered by hand before
- **WHEN** "Mortgage" has 12 value updates of interest in 2026, together -3600.00, and a user enters 30% from 2026-01-01
- **THEN** the page says that 12 value updates with together -3600.00 count in addition, and the user can still save

#### Scenario: No interest entered by hand
- **WHEN** the account has no value update with the reason interest from that date on
- **THEN** the page does not say anything about it
