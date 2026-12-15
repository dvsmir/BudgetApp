# Tasks

## 1. Data

- [x] 1.1 Add the migration with the table `imports` and `import_id` on transactions, categories and tags, extend the database check so that both sides of a transfer come from the same import, and verify that an existing database migrates with a backup first, that its entries belong to no import, and that the check finds a transfer split between imports

## 2. Check in the service

- [x] 2.1 Read a file with the `csv` crate, with a byte order mark, quoted values, empty lines and line numbers, and verify with tests for each scenario in "CSV file", "Columns of a file" and "Size of a file"
- [x] 2.2 Parse and check the values of each row, and verify with tests for each scenario in "Values of a row" and "Type of a row", and for every length limit of the forms
- [x] 2.3 Group rows into split transactions and transfers, and verify with tests for each scenario in "Split transaction in a file", "Transfer in a file" and "Category and note of a transfer in a file"
- [x] 2.4 Match accounts, categories and tags by name, list the new categories and tags, and verify with tests for each scenario in "New categories and tags" and for an archived account and tag
- [x] 2.5 Find possible duplicates, and verify with tests for each scenario in "Possible duplicates" and for a transfer whose sides have different dates
- [x] 2.6 Turn value rows into differences and add up the summary per account, and verify with tests for each scenario in "Value update in a file" and "Summary per account", including a value row after other rows of the same file on the same date
- [x] 2.7 Add `POST /imports/check` with the fingerprint and a body limit of 16 MB for the import requests, and verify that a check saves nothing, that the same file on the same data gives the same fingerprint, and that a 25000-row file is checked in less than 2 seconds
- [x] 2.8 List the missing accounts in the check, each name once with the number of its rows and its first date, without archived accounts, and verify with a test for each scenario in "Accounts missing from the app"

## 3. Import and undo in the service

- [x] 3.1 Let the ledger's database check run on an open transaction and share the rule for categories of transfers, without changing their behavior, and verify that all existing tests still pass
- [x] 3.2 Add `POST /imports`, which checks again, compares the fingerprint, and saves everything in one transaction in batches, with the database check before the commit, and verify with tests for each scenario in "Import all at once", "Skip or include duplicates", "Errors block the import" and "Imported transactions are ordinary", and that a 25000-row file is imported in less than 5 seconds
- [x] 3.3 Verify with a test that every error case of the ledger's forms is also reported by the import's check, so the two cannot disagree
- [x] 3.4 Add `GET /imports` and `DELETE /imports/{id}`, and verify with tests for each scenario in "List of imports" and "Undo an import", and for a category that got a budget assignment after the import
- [x] 3.5 Add imports and undos to the randomised test, and verify after every step that the balances equal the sum of all entries and that the database check finds nothing
- [x] 3.6 Generate the API description and the web app's types

## 4. Import page

- [x] 4.1 Add the Import button next to Add and the page at `/import`, and verify with component tests for each scenario in "Import page"
- [x] 4.2 Read the chosen file as UTF-8, show the file errors, the summary, the new categories and tags, and the rows in parts with errors beside their columns, and verify with component tests for a file in another encoding, a file error, each scenario in "Check before import" and "Choose which rows to show", and that the import cannot start while there are errors
- [x] 4.3 Let the user include possible duplicates, import, see the result and the new check after a 409, and verify with component tests for each case
- [x] 4.4 Show the list of imports with undo and its confirmation, and verify with component tests for the number of changed transactions and for the list after an undo

- [x] 4.5 Offer to create each missing account on the Import page and check the file again after it is created, and verify with component tests for each scenario in "Create a missing account" and for an archived account, which is not offered

## 5. Integration check

- [x] 5.1 Add a browser test against the built container that imports a made-up file with a split, a transfer between currencies, a refund with tags, a value row, a duplicate and new categories, checks the balances and the dashboard, imports it again without changes, and undoes it
- [x] 5.2 Check the page at 360, 1024 and 1440 pixels with a 2000-row file, long names and an error in the last line, and look at the pictures
- [x] 5.3 Write `docs/import.md` with every column, every rule and a made-up example file that is also a test fixture, and verify that the example passes the check
- [ ] 5.4 Convert one year of the household's spreadsheet into the format outside the app, import it into a copy of the real data, and verify the balances and a month the household knows
- [x] 5.5 Describe missing accounts in `docs/import.md`, and add creating a missing account to the browser test
