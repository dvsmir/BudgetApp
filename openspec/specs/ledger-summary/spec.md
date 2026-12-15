# ledger-summary Specification

## Purpose

Answers how much the household really earned and spent, for a period, an account, a category or a project, without mixing currencies.

## Requirements

### Requirement: Income and spending totals
The system SHALL show total income and total spending for a date range. Income is the sum of income lines. Spending is the sum of expense lines minus the sum of refund lines. Transfers, opening balances and value updates MUST NOT be included.

#### Scenario: Month with every type of entry
- **WHEN** a month has, in EUR, income of 3000.00, expenses of 800.00, a refund of 50.00, 950.00 received from an exchange and a value update of 200.00
- **THEN** EUR income is 3000.00 and EUR spending is 750.00

#### Scenario: More refunds than expenses
- **WHEN** the chosen period has expenses of 20.00 and refunds of 50.00
- **THEN** spending is -30.00 and income does not change

### Requirement: Totals per currency
The system SHALL show separate totals for each currency. Amounts in different currencies MUST NOT be added together or converted.

#### Scenario: Spending in two currencies
- **WHEN** the chosen period has expenses of 100.00 EUR and 5000.00 RUB
- **THEN** the totals show 100.00 EUR and 5000.00 RUB separately

### Requirement: Filtered totals
The system SHALL apply the filters of the transaction list to the totals. With a category, tag or type filter, only the matching lines SHALL count, not the whole transaction. With a text search, all lines of the entries found SHALL count.

#### Scenario: Cost of a project
- **WHEN** a user filters by the tag "Renovation", which is on a 27.40 EUR line of an 87.40 EUR receipt and on an expense of 10000.00 RUB
- **THEN** spending is 27.40 EUR and 10000.00 RUB

#### Scenario: Income from one source
- **WHEN** a user filters by the income category "Interest" in a month with 3000.00 EUR in "Salary" and 12.00 EUR in "Interest"
- **THEN** EUR income is 12.00 and EUR spending is 0.00

#### Scenario: Line with two tags
- **WHEN** an expense line has two tags and the user views totals without a tag filter
- **THEN** the line is counted once

#### Scenario: Search for a shop
- **WHEN** a user searches for "Lidl" and finds one receipt of 87.40 EUR with three lines
- **THEN** EUR spending is 87.40

#### Scenario: Only refunds
- **WHEN** a user filters by refund in a month with expenses of 800.00 EUR and refunds of 50.00 EUR
- **THEN** EUR spending is -50.00
