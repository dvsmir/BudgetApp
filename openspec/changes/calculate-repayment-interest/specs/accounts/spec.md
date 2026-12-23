# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
