# Tasks

## 1. The configuration file in the service

- [x] 1.1 Take `accounts::insert` out of `add_account`, so that an account with its number and opening balance is created in a given transaction, and verify that the API tests of accounts still pass
- [x] 1.2 Read and check the configuration file in a new module `configuration.rs`: columns by name, the four types, names, groups, amounts, dates, currencies, numbers after the plan, keywords and repeated lines, and verify with unit tests for each scenario in "The configuration file" and "Check the whole file first", an unknown column, a group on an income category, and a file of keywords from before
- [x] 1.3 Plan and apply a load in one transaction as designed, counting what is created and changed, and replace `/keywords/csv` with `GET`/`POST /configuration/csv`, and verify with API tests for each scenario in "Loading creates what is missing", "Loading updates what exists", "What the file does not name" and "The question before loading", two accounts that swap numbers, an archived category that stays archived, and the versions that change
- [x] 1.4 Save the configuration as designed, and verify with an API test for "Set up another app" that saves an app, loads the file into an empty app, and compares groups, categories, accounts, keywords and opening balances, and that loading the saved file again changes nothing
- [x] 1.5 Generate `api/openapi.json` and the web app's types, and verify that `npm run check` and the test that compares them pass

## 2. Web app

- [x] 2.1 Turn the section Keywords of the Categories page into Configuration, with **Save configuration**, **Load configuration**, the question with what is created and changed, and errors by line and column, and verify with component tests for each scenario in "The question before loading" and an error list

## 3. Documentation

- [x] 3.1 Describe the configuration file in `docs/configuration.md` with its columns, types, what loading creates, changes and leaves alone, and a made-up example, point to it from the section on keywords in `docs/import.md` and from `README.md`, and verify that an API test loads the example into an empty app without errors

## 4. Integration check

- [x] 4.1 Change the browser test of keywords to load a made-up configuration file into an empty app, check a statement with it, and import, and verify it passes against the built container with the other browser tests
- [x] 4.2 Look at the Categories page with the question and with errors at 360, 1024 and 1440 pixels, and look at the pictures

## Workflow follow-up

- Write the household's own configuration file outside the repository, in the ignored `docs/samples/`, from its file of keywords, with English names, groups and the accounts with their numbers.
- Archive after the user has reviewed and loaded the household's file.
