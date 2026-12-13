# Spec Delta

## ADDED Requirements

### Requirement: Filter by currency
The system SHALL let a user filter entries and their totals by currency, alone or together with the other filters.

#### Scenario: Entries in rubles
- **WHEN** a user filters by RUB
- **THEN** the list shows only entries of RUB accounts, and the totals show only RUB

### Requirement: Find transfers by category
The category filter SHALL also find a transfer with that category, on each of its sides that is in an on-budget account. Such a transfer MUST NOT change the income and spending totals. It does not match a tag filter.

#### Scenario: Exchange from savings
- **WHEN** a user filters by "Savings", which has an expense of 50.00 EUR and an exchange of 1000.00 EUR for 95000.00 RUB
- **THEN** the list shows the expense and both sides of the exchange, and spending is 50.00 EUR

#### Scenario: Transfer to a loan
- **WHEN** a user filters by "Home", which is the category of a transfer from a bank account to a tracking account
- **THEN** the list shows the side in the bank account only

#### Scenario: Category and tag
- **WHEN** a user filters by "Savings" and the tag "Trip"
- **THEN** the list shows no transfers
