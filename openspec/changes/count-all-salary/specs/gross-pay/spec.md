# Spec Delta

## MODIFIED Requirements

### Requirement: Payments on the Deductions page
The Deductions page SHALL cover only income of which something is deducted before it arrives: income that is connected to pay details, and all other income with the same payee, category and currency as such income, in any year. A category of which pay details have taxes is a salary, and all its income in that currency SHALL be on the page, from any payee or none. Other income, such as interest and payments that arrive in full, MUST NOT be on the page.

#### Scenario: Interest
- **WHEN** March has a salary with a payslip and 5.00 EUR of interest
- **THEN** only the salary is on the page

#### Scenario: Clients who pay directly
- **WHEN** one client pays 70.00 EUR directly, and another one pays through a service that keeps a commission
- **THEN** only the payment through the service is on the page

#### Scenario: Salary in history without a payer
- **WHEN** a salary of 2026 has a payslip, and 2023 has 3000.00 EUR in the same category without a payer
- **THEN** 2023 shows 3000.00 as arrived, without breakdown, and lists it as a payment without a payslip
