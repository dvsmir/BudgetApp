# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
