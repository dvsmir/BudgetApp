# Tasks

## 1. Percentages and calculated interest

- [x] 1.1 Add the migration with the table `repayment_interest` and the view `ledger_lines`, and verify with tests of the constraints and the view for each scenario in "Calculated interest", and that an upgraded database has the same balances as before
- [x] 1.2 Add `interest` to the API of accounts with its rules, read the balance of accounts and the stated value from the view, and verify with API tests for each scenario in "Interest percentages of repayments", "Account balance" and "State the value of a loan with calculated interest"
- [x] 1.3 Add `GET /accounts/{id}/repayments`, generate the API description, and verify with an API test for "List of repayments"

## 2. Dashboard

- [x] 2.1 Read debts, assets and "Investments and interest" from the view, and verify with API tests for the scenarios "Calculated and recorded interest" and "A payment with interest", and that the budget and the table of months do not change when a percentage is entered

## 3. Import

- [x] 3.1 Count the interest of planned payments in the balances of the check, the comparison with the bank and value rows, and verify with API tests for each scenario in "Calculated interest in the check" and a test that compares the Rust function with the view
- [x] 3.2 Give accounts of the randomised test percentages that change over time, and verify that the balances of the accounts, the dashboard and the check equal its model after every step

## 4. Page of the account

- [x] 4.1 Add the fields for percentages and the notice about interest that counts twice, and verify with component tests for each scenario in "Interest that counts twice", for an invalid percentage, and that an account without regular repayments has no fields
- [x] 4.2 Add the list of repayments with totals per year, and verify with a component test
- [x] 4.3 Describe the percentage as the recommended way in "A mortgage or a credit" of `docs/import.md`, with the yearly correction, extra repayments and interest entered by hand before, and the view in `docs/development.md`, and verify that the example in the text has the amounts of a scenario

## 5. Configuration file

- [x] 5.1 Read, check and save the column `Interest` and describe it in `docs/configuration.md`, and verify with API tests for each scenario in "Interest percentages in the file", that a saved file changes nothing when loaded again, and that the documented example loads

## 6. Integration check

- [x] 6.1 Add to a browser test against the built container: enter a percentage for a mortgage with a payment, compare the debt on the dashboard and the list of repayments, import a statement with another payment, and check that the page of the account fits at 1440, 1024 and 360 pixels

## Workflow follow-up

- After the household's app is updated: with the user's approval, enter the percentage for the mortgage, delete the estimated interest value updates it replaces, and compare the debt with the bank.
