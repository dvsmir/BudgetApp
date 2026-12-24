# Spec Delta

## MODIFIED Requirements

### Requirement: Pay by year
For each source of the Deductions page, which is a category of income in one currency, a graph SHALL show for each year what the gross pay became: net, taxes, pension, commissions and other deductions. What arrived without pay details SHALL count as net, and SHALL be marked as without payslip, because its gross amount is not known. The amounts SHALL equal the totals of the source on the Deductions page of that year.

#### Scenario: Two years of a salary
- **WHEN** "Salary" has a gross pay of 60000.00 EUR in 2024 with 18000.00 of taxes and 3000.00 of pension, and all of its money has payslips
- **THEN** the bar of 2024 is 60000.00 high, with 39000.00 net, 18000.00 taxes and 3000.00 pension

#### Scenario: Payslips of half a year
- **WHEN** 39000.00 EUR of salary arrived in 2025, and only 19500.00 of it has payslips, with a gross pay of 30000.00
- **THEN** 2025 shows 39000.00 net, of which 19500.00 without payslip, and 10500.00 of deductions, so its bar is 49500.00 high, and a text says that its gross pay is not complete

#### Scenario: Year without any payslip
- **WHEN** 38000.00 EUR of the salary arrived in 2023 and no payslip is known
- **THEN** 2023 shows 38000.00 net, marked as without payslip, and no gross pay

#### Scenario: History without a payer
- **WHEN** a salary of 2026 has payslips, and 2022 has 40000.00 EUR in the same category without a payer
- **THEN** 2022 shows 40000.00 net, marked as without payslip, and the totals say that payslips are missing

#### Scenario: Taxes given back
- **WHEN** the taxes of a year are -300.00 EUR
- **THEN** they have no bar, and the table shows the amount

#### Scenario: No pay details at all
- **WHEN** no payment of any year is known to have deductions
- **THEN** the section says so and leads to the Deductions page

### Requirement: Table of pay
Below its graph, each source SHALL have a table with the years as columns and as rows gross, taxes, pension, commissions, other deductions, net, how much of net is without payslip, and the two shares. Net SHALL be everything that arrived. A row without an amount in any year SHALL NOT be shown.

#### Scenario: Open a year
- **WHEN** a user chooses 2024 in the head of the table
- **THEN** the Deductions page of 2024 opens
