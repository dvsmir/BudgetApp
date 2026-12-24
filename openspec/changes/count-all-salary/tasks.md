# Tasks

## 1. Service

- [ ] 1.1 Count all income of a salary, from any payer or none, and verify with an API test that has history without a payer, an earlier employer, another category and another currency
- [ ] 1.2 Verify that clients who pay directly are still left out for commissions, and that the randomised test and the limit of 200 ms with 50,000 entries still pass

## 2. Web app

- [ ] 2.1 Show what arrived without a payslip as net in the graph, its values and the table, and verify with the component tests for a whole year, half of the payslips and none
- [ ] 2.2 Verify in the browser tests that a first year without a payer is in Pay by year with the text about missing payslips, and that other income in the category of a salary is on the Deductions page

## 3. Documentation

- [ ] 3.1 Say in `docs/deductions.md` and `docs/development.md` which income counts and that net has income without a payslip, and verify that the names match the page
