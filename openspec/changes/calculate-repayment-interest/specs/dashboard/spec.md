# Spec Delta

## MODIFIED Requirements

### Requirement: Columns of investments and interest
Start SHALL be the balance at the end of the previous year, or the opening balance when the account was opened in the viewed year. In/out SHALL be the sum of the account's sides of transfers in the year. Interest, Dividends, Costs and Market change SHALL be the sums of its value updates of the year with that reason, Interest with the calculated interest. Result SHALL be the sum of these four. The section SHALL show the whole year, also when a month is chosen for the lists.

#### Scenario: Opened this year
- **WHEN** "Brokerage" was opened on 2026-03-01 with 2000.00 USD
- **THEN** its row for 2026 shows Start 2000.00

#### Scenario: Earlier value updates
- **WHEN** a value update of +800.00 was recorded before value updates had reasons
- **THEN** it is shown under Market change

#### Scenario: A month chosen
- **WHEN** the user chooses February for the lists by category
- **THEN** the section still shows the amounts of the whole year

#### Scenario: Calculated and recorded interest
- **WHEN** "Mortgage" had -120000.00 EUR at the end of 2025, received 12000.00 in 2026 with interest of 30%, and has a value update of -50.00 with the reason interest
- **THEN** its row for 2026 shows Start -120000.00, In/out +12000.00, Interest -3650.00, End -111650.00 and Result -3650.00

## ADDED Requirements

### Requirement: Calculated interest and the cash flow
The calculated interest of repayments SHALL lower wealth through the debt. It SHALL NOT change income, costs, repayments, transfers or funds of the dashboard, nor anything in the budget: repayments SHALL show the whole amount that was paid.

#### Scenario: A payment with interest
- **WHEN** 1000.00 EUR is paid in March from a bank account to "Mortgage" with interest of 30%
- **THEN** March shows repayments of -1000.00 EUR and no costs from it, and debts now are 700.00 EUR smaller than before the payment
