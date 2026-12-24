# Proposal

## Why

Pay by year shows only the years in which the salary names its employer. History from a spreadsheet has no payers, so those years are left out, although their salary is in the app. The totals on the Trends page then do not say that payslips are missing.

This serves none of the questions about wealth, costs and cash flow directly. It explains the income they start from, and changes none of their amounts.

## What Changes

- A category with taxes on a payslip is a salary. All its income in that currency is on the Deductions page and in Pay by year, from any payer or none.
- On the Trends page, a salary without a payslip counts as net pay, because it is what arrived. It stays marked as without payslip, and its gross pay and taxes stay unknown.
- The totals say that payslips are missing for these years too, because earned and taxed are then too low.
- Commissions keep their rule: only income from the same payer in the same category. Other clients of the category may pay in full.

### Out of scope

- An estimate of gross pay or taxes without a payslip.
- Changing transactions, such as adding the payer to history.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gross-pay`: which income is on the Deductions page
- `trends`: income without a payslip is part of net

## Impact

- Service: the rule in `deductions.rs`, which the Deductions page and the Trends page share. The API and the database stay as they are.
- Web app: the graph, its values and the table of Pay by year.
- Other income in the category of a salary, such as a benefit, is on the page too, as a payment without a payslip.
