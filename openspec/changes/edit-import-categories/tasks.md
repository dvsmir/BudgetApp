# Tasks

Apply after `add-mt940-import`: these tasks use its "To sort", payee stem, added transfer rows and CSV download.

## 1. Changes in the service

- [x] 1.1 Add the optional `changes` list (line, category name and type or null, tags) to `ImportFile` and `NewImport`, and answer a line that is not a row, an added MT940 row or a value row with a field error on `changes[i].line`, and verify with API tests for each case and that a request without `changes` checks exactly as before
- [x] 1.2 Apply changes to `values` (Category, Tags, and Type for money in) and parse the row again, keep the file's values as `original`, and verify with API tests for each scenario in "Change the category of a row", "Change the tags of a row" and the modified "Errors block the import", and that a change breaking a rule, such as tags on income, gets the same error as in a file
- [x] 1.3 Verify with API tests for each scenario in "New names on the Import page": a new name is listed and created only by the import, an existing name in other letter case is used, and undo deletes the new one unless something else uses it
- [x] 1.4 Add `original`, `payeeKey` and `categoryChoice` to `CheckedRow`, and verify with API tests for an MT940 transfer between on-budget accounts in one currency (no choice), a transfer to a tracking account, money in, money out and a value row
- [x] 1.5 Verify with API tests for each scenario in "Check after a change": the fingerprint changes with a change and is the same for the same changes, and a category archived meanwhile gives a 409 with the new check
- [x] 1.6 Add changes to the randomised test of imports, and verify after every step that balances equal the sum of all entries and that the database check finds nothing
- [x] 1.7 Generate `api/openapi.json` and the web app's types, and verify that the test that compares them passes

## 2. Import page

- [x] 2.1 Give `CategoryPicker` and `TagPicker` a mode in which **New** gives back the typed name, with money in listing an Income group and then the expense groups, and verify with component tests for both modes, and that the forms still create names at once
- [x] 2.2 Open an editor below a row from its Category or Tags cell, send the change and check again, one check at a time with the newest state, and keep rows, scroll and editor while checking, and verify with component tests for each scenario in "Change the category of a row" and "Change the tags of a row", for three quick changes giving two requests, and for an older answer that is dropped
- [x] 2.3 Offer to apply a category to the other rows with the same `payeeKey`, and verify with component tests for each scenario in "Same payee", and for a payee without other rows, where nothing is offered
- [x] 2.4 Mark changed cells with the file's value, and add **Undo change** and **Undo all changes**, and verify with component tests for each scenario in "Changed cells"
- [x] 2.5 Ask before changes are dropped by leaving, closing the tab or choosing another file, release after an import, and verify with component tests for each scenario in "Keep changes"
- [x] 2.6 Verify with a component test for each scenario in "Changes in a saved CSV", and with an API test that the saved CSV of a sorted MT940 fixture imports the same transactions as the sorted MT940 file

## 3. Documentation

- [x] 3.1 Add "Changing categories on the Import page" to `docs/import.md`, and in the MT940 section replace "change categories in the CSV" with a pointer to it, and verify that every rule in the section is covered by a scenario in this change's spec

## 4. Integration check

- [x] 4.1 Add a browser test against the built container that checks a made-up ABN AMRO statement, sorts one card payment and applies it to the same payee, turns money in into a refund, types a new category, undoes one change, imports, checks the transactions and categories, and undoes the import
- [x] 4.2 Check the editor at 360, 1024 and 1440 pixels on a statement with long payees and many tags, and look at the pictures

## Workflow follow-up

- Archive after `add-mt940-import` is archived, so that the `transaction-import` delta applies to a main spec that already has MT940's requirements.
