# Spec Delta

## ADDED Requirements

### Requirement: Regular repayments in the file
The configuration file MAY have the column `Repayments`, with `yes` for a tracking account with regular repayments and nothing for any other line. Saving SHALL write it. Loading SHALL set it for new and existing accounts when the file has the column, and MUST NOT change it when the file does not.

#### Scenario: Turn it on for an existing account
- **WHEN** "Mortgage" exists without regular repayments, and a file has its line with `yes` in the column Repayments
- **THEN** loading turns the setting on, and the question before loading counts the account as changed

#### Scenario: A file without the column
- **WHEN** "Mortgage" has regular repayments, and a file names it but does not have the column
- **THEN** the setting stays on

#### Scenario: Another type
- **WHEN** a line of the type `account` or `expense` has `yes` in the column Repayments
- **THEN** nothing is loaded, and the page shows the error at that line in the column Repayments
