# Spec Delta

## ADDED Requirements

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
