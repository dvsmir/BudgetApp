# Spec Delta

## MODIFIED Requirements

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
