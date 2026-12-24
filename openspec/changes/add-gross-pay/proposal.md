# Proposal

## Why

The app knows only the money that reaches the bank. A salary is much higher before taxes, and a payment service keeps its commission before it pays out, so the household cannot see what it really earns or how much of that goes to taxes, pension and commissions.

This serves none of the questions about wealth, costs and cash flow. It explains the income they start from, and changes none of their amounts.

## What Changes

- A new **Deductions** page in the main menu shows for each month and year the gross amounts, the taxes and other deductions, and what arrived. Each source, such as a salary or a side project, has its own table, and each kind of pay, tax and commission a row of its own. The page covers only payments of which something is deducted before they arrive. A month without a payslip shows only what arrived.
- **Payslips** are read from their PDF. The app shows every line in a group (pay, allowance, taxes, pension, other) for the user to check before it is saved. It supports the layout of one payroll service. Lines it does not know are left for the user, and the next payslip of that employer uses the same groups.
- **Commissions** and other amounts that were kept before the money arrived are entered by hand, with the service commission and the conversion commission apart, for one deposit or for several of the same month, such as a monthly overview of a payment service.
- These pay details belong to one or more income transactions that are already in the app. A payslip that comes before its salary waits for it.
- The dashboard and the budget keep showing what arrived. The list of income on the dashboard links to the new page.
- The PDF itself is not kept.

## Capabilities

### New Capabilities
- `gross-pay`: pay details with gross amounts and deductions, how they belong to income, and the Deductions page
- `payslip-reading`: reading a payslip from a PDF, its checks, and the group of each line

### Modified Capabilities
- `web-app`: the Deductions page is in the main menu
- `dashboard`: the list of income leads to the Deductions page, and pay details change no amount

## Impact

- Service: a migration with three new tables, new modules for pay details and for reading payslips, new API paths, and the library `pdf-extract`.
- Web app: the Deductions page with its forms, and links from the dashboard and from an income transaction.
- Existing transactions, balances, the budget and the configuration file do not change. The daily backup includes the pay details.
