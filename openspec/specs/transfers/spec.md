# transfers Specification

## Purpose

Records money that moves between the household's own accounts, including currency exchange, so that it is never mistaken for money earned or spent.

## Requirements

### Requirement: Transfer between own accounts
The system SHALL record a transfer as one operation with two sides: an amount and date leaving one account, and an amount and date arriving in another. Both amounts SHALL be greater than zero, and each is in its own account's currency.

#### Scenario: Transfer in one currency
- **WHEN** a user transfers 500.00 EUR from "Main" to "Savings"
- **THEN** the balance of "Main" decreases by 500.00 and the balance of "Savings" increases by 500.00

#### Scenario: Money arrives later
- **WHEN** a user records a transfer that left on December 10 and arrived on December 12
- **THEN** each side is listed in its account on its own date

#### Scenario: Same account on both sides
- **WHEN** a request transfers money from an account to itself
- **THEN** the request is rejected

### Requirement: Transfers are never income or spending
The system MUST NOT count either side of a transfer as income or spending. This applies to every transfer, whatever the currencies and types of the two accounts. The income and costs of the dashboard are separate amounts: they also include transfers between on-budget and tracking accounts, but never an exchange or another transfer between on-budget accounts.

#### Scenario: Currency exchange
- **WHEN** a user exchanges 100000.00 RUB for 950.00 EUR
- **THEN** the RUB balance decreases by 100000.00, the EUR balance increases by 950.00, and income and spending do not change in either currency

#### Scenario: Money moved into an asset
- **WHEN** a user transfers 1000.00 USD from a bank account to a brokerage account
- **THEN** income and spending do not change

### Requirement: Amounts of a transfer
When both accounts have the same currency, the two amounts MUST be equal. When the currencies differ, the user SHALL enter both amounts.

#### Scenario: Different amounts in one currency
- **WHEN** a request transfers 500.00 EUR out of one account and 498.00 EUR into another
- **THEN** the request is rejected with a message that a fee must be added as a separate expense

#### Scenario: Exchange with a fee
- **WHEN** the bank charged 5.00 EUR for an exchange
- **THEN** the user records the exchange and a separate expense of 5.00 EUR, and only the 5.00 EUR counts as spending

### Requirement: Show the actual rate
The system SHALL show the rate of every exchange, calculated from its two amounts, with four decimal places and stated so that it is at least 1. The two entered amounts are never changed to fit a rate.

#### Scenario: Rate of an exchange
- **WHEN** a user opens an exchange of 100000.00 RUB for 950.00 EUR
- **THEN** it shows a rate of 105.2632 RUB per EUR

### Requirement: Category of a transfer
The system SHALL let a user state which expense category's money is moved when a transfer is an exchange between on-budget accounts, or when exactly one of the accounts is on-budget. The category is optional. It MUST be rejected for all other transfers.

#### Scenario: Savings change currency
- **WHEN** a user exchanges RUB for EUR between on-budget accounts and chooses the category "Savings"
- **THEN** the category is saved with the exchange, and spending in "Savings" does not change

#### Scenario: Exchange without a category
- **WHEN** a user records an exchange and leaves the category blank
- **THEN** the exchange is saved as money that is not assigned to a category

#### Scenario: Category on a plain transfer
- **WHEN** a request adds a category to a EUR transfer between two on-budget accounts
- **THEN** the request is rejected

### Requirement: Edit and delete as one operation
The system SHALL change or delete both sides of a transfer together. The system MUST NOT allow one side to be changed or deleted on its own.

#### Scenario: Delete a transfer
- **WHEN** a user deletes a transfer from the list of either account
- **THEN** both sides are removed and both balances are restored

#### Scenario: Change one side as a transaction
- **WHEN** a request edits or deletes one side of a transfer as if it were a normal transaction
- **THEN** the request is rejected and the transfer is unchanged
