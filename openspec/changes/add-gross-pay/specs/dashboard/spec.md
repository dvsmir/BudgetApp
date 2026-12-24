# Spec Delta

## ADDED Requirements

### Requirement: From income to gross pay
The list of income of the year on the dashboard SHALL have a link to the Deductions page of the same year. The dashboard SHALL keep showing income as the money that arrived. Pay details MUST NOT change its income, costs, what is left, wealth or any other amount.

#### Scenario: Look behind the income
- **WHEN** a user views 2025 and chooses the link in the list of income
- **THEN** the Deductions page opens with 2025

#### Scenario: Salary with a payslip
- **WHEN** a salary of 3880.00 EUR has pay details with 1400.00 EUR of taxes
- **THEN** the dashboard shows income of 3880.00 EUR, and the taxes are not in the costs
