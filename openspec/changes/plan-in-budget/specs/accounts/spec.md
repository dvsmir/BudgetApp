# Spec Delta

## MODIFIED Requirements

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

### Requirement: Delete an unused account
The system SHALL let a user delete an account only when it has no entries besides its opening balance and no planned savings.

#### Scenario: Delete an account with entries
- **WHEN** a user tries to delete an account that has a transfer
- **THEN** the deletion is rejected with a message that suggests archiving

#### Scenario: Delete an account with planned savings
- **WHEN** a user tries to delete an account that has 300.00 EUR of savings planned and no entries
- **THEN** the deletion is rejected with a message that names the planned savings
