# Spec Delta

## ADDED Requirements

### Requirement: Calculated interest in the check
The balances that the check of a file shows, and the balance that a value row is compared with, SHALL include the calculated interest of repayments, both of those in the app and of those that the file adds. The interest SHALL NOT be a row of the file or count as a transaction.

#### Scenario: A payment in a statement
- **WHEN** "Mortgage" has a balance of -120000.00 and interest of 30%, and a statement of "Joint EUR" has a payment of 1000.00 to it
- **THEN** the check shows a balance of -119300.00 for "Mortgage" after the import, the balance of "Joint EUR" falls by 1000.00, and the balance of "Mortgage" is -119300.00 after importing

#### Scenario: Value row after a payment
- **WHEN** a file has a payment of 1000.00 to that "Mortgage" and a value row of -119310.00 on a later date
- **THEN** importing records a value update of -10.00

#### Scenario: A skipped duplicate
- **WHEN** the payment is skipped as a possible duplicate
- **THEN** its interest is counted once, for the payment that the app has
