# Spec Delta

## ADDED Requirements

### Requirement: Interest percentages in the file
The configuration file MAY have the column `Interest`, with the interest percentages of a tracking account with regular repayments, each written as the percentage and its date, separated by semicolons. Saving SHALL write it. Loading SHALL replace the percentages of new and existing accounts when the file has the column, and MUST NOT change them when it does not.

#### Scenario: Save and load
- **WHEN** "Mortgage" has 30% from 2026-01-01 and 29.5% from 2027-01-01, and the configuration is saved and loaded into an empty app
- **THEN** its cell is `30% 2026-01-01; 29.5% 2027-01-01`, and "Mortgage" in the other app has the same percentages

#### Scenario: A file without the column
- **WHEN** "Mortgage" has a percentage, and a file names it but does not have the column
- **THEN** the percentage stays

#### Scenario: Not possible for the line
- **WHEN** a line of a category, an on-budget account or a tracking account without regular repayments has a percentage, or the cell cannot be read
- **THEN** nothing is loaded, and the page shows the error at that line in the column Interest
