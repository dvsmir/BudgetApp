# Tasks

## 1. The setting

- [x] 1.1 Add the migration, the setting in the API of accounts and its rules, and verify with API tests for each scenario in "Regular repayments" and the database check
- [x] 1.2 Add the setting to the page of a tracking account, and verify with component tests that an on-budget account does not have it

## 2. Dashboard

- [x] 2.1 Calculate the column, the balance, the list and the averages, generate the API description, and verify with API tests for each changed scenario and the randomised test, with accounts that have the setting
- [x] 2.2 Show the column, the list and the new text below the table, and verify with component tests, also for a year without repayments, and with the browser test of the dashboard, also at a width of 360 pixels

## 3. Configuration file

- [x] 3.1 Read, check and save the column `Repayments`, and verify with API tests for each scenario, a file without the column, and a saved file that changes nothing when loaded again

## 4. Documentation

- [x] 4.1 Describe the column in `docs/configuration.md`, how to record a mortgage in `docs/import.md`, and the calculation in `docs/development.md`, and verify that the documented example still loads
