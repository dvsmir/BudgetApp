# Spec Delta

## ADDED Requirements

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
