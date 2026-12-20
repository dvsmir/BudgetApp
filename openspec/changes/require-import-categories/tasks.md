# Tasks

## 1. Rows to sort in the service

- [x] 1.1 Leave the category of a statement row without usable history empty, mark it `to_sort`, drop its parse error "Enter a category.", and keep both through `change::apply`, and verify with unit tests of `connect` and `change` for money out, money in, a change of only the tags, and a row with history
- [x] 1.2 Give each row with `to_sort` and no category in a saved unit the error "Choose a category." after duplicates are known, and verify with API tests for each scenario in "Rows to sort", the modified "Categories that history skips" and "Transfer between own accounts", and that a CSV row without a category still has "Enter a category."
- [x] 1.3 Update the API tests, the MT940 fixtures and the randomised test of imports that expect "To sort", sorting the rows through `changes` where an import is needed, and verify that `cargo test`, clippy and fmt pass and that the database check finds nothing after every step of the randomised test

## 2. Import page

- [x] 2.1 Say in the message about errors of a statement to choose a category for each row without one, naming missing accounts only when there are any, and verify with component tests for the scenario "Rows of a statement to sort" and for a statement with a missing account
- [x] 2.2 Update the component tests and browser tests of the Import page that start from "To sort", and verify with a component test for each modified scenario in "Change the category of a row", "Same payee" and "Changed cells"

## 3. Documentation

- [x] 3.1 Replace the section "Type and category: To sort" of `docs/import.md` with rows to sort, and describe the new message, and verify that each sentence is covered by a scenario of this change, and that the browser test reading the documented example still passes

## 4. Integration check

- [x] 4.1 Add to a browser test against the built container a made-up statement with rows without history and one possible duplicate without history, check that the import waits until every included row has a category, sort them with the offer for the same payee, import, and check that no category "To sort" exists
