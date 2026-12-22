# Spec Delta

## MODIFIED Requirements

### Requirement: Transfers are never income or spending
The system MUST NOT count either side of a transfer as income or spending, on the dashboard and everywhere else. This applies to every transfer, whatever the currencies and types of the two accounts, with or without a category.

#### Scenario: Currency exchange
- **WHEN** a user exchanges 100000.00 RUB for 950.00 EUR
- **THEN** the RUB balance decreases by 100000.00, the EUR balance increases by 950.00, and income and spending do not change in either currency

#### Scenario: Money moved into an asset
- **WHEN** a user transfers 1000.00 USD from a bank account to a brokerage account
- **THEN** income and spending do not change
