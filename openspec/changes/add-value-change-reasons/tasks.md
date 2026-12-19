# Tasks

Apply after `add-mt940-import` and `edit-import-categories`.

## 1. Reasons in the ledger

- [ ] 1.1 Add the migration with `reason` on `transaction_lines` and `market` for existing value updates, and add the reason and dividend rules to `ledger::check_on`, and verify that an existing database migrates after its backup with the same balances, that its value updates are market changes, and that the database check finds a value update without a reason and a reason on another line
- [ ] 1.2 Turn `ledger::add_value_update` into one function for a stated value and a change, with reason, payee and note, and verify with API tests for each scenario in the modified "Update the value of a tracking account", "Reason of a value update" and "Enter the change of a value", and for a change of zero, both or neither of `value` and `change`, and too long payees and notes
- [ ] 1.3 Add `PATCH /accounts/{id}/value-updates/{entryId}` for reason, payee and note with the version check, and verify with API tests for each scenario in "Change a value update", including a dividend on a negative amount
- [ ] 1.4 Add `GET /accounts/{id}/value-updates`, newest first, and verify with API tests for a tracking account with several value updates and for an on-budget account
- [ ] 1.6 Add value updates with reasons, changes and edits to the randomised test, and verify after every step that balances equal the sum of all entries and that the database check finds nothing

## 2. Dashboard

- [ ] 2.1 Calculate the section Investments and interest in `dashboard.rs` and add `investments` to the dashboard's answer, and verify with API tests for each scenario in "Investments and interest" and "Columns of investments and interest", for an archived account with a balance, and for an account whose only line in the year is a transfer
- [ ] 2.2 Verify with tests for each scenario in "Investments and interest add up" and "Value updates stay outside the cash flow": End equals the balance at the end of the year for every account and year of the randomised test, and interest, a dividend, costs and a market change leave income, costs, funds, the lists by category, the budget and Ready to Assign of every currency exactly as without them
- [ ] 2.3 Show the section below "Month by month", with the account column fixed when the table scrolls on a phone, and verify with component tests for a year with savings, a brokerage and a mortgage, for a year without tracking accounts, for RUB in whole rubles, and that choosing a month does not change it

## 3. Import

- [ ] 3.1 Add the kinds `interest`, `dividend`, `costs` and `change`, with their type rules and `Unit::Change`, and a note on value rows, and verify with unit tests for each scenario in the modified "Type of a row" and "Value update in a file" and in "Value change in a file", and for a category, tags or a group on a change row
- [ ] 3.2 Reject change rows in on-budget accounts with a message per type, count them in `check::values` and in the summary, and save and undo them with the import, and verify with API tests for "Costs in a bank account", "Interest before a value", and an undo that removes them
- [ ] 3.3 Find possible duplicates of change rows without comparing reasons, and verify with API tests for each scenario in "Duplicates of change rows" and the modified "Skip or include duplicates"
- [ ] 3.4 Make entries of tracking accounts in MT940 change rows with reasons learned from the same account, and verify with API tests for each scenario in "Entries of a tracking account", "Reason from history" and "Duplicates of tracking entries", and that an on-budget statement is read as before
- [ ] 3.5 Add `reason` to the import's `changes` and `"reason"` to `categoryChoice`, and verify with API tests for a reason change, a dividend on money out, which is rejected, and a request without reasons, which checks as before
- [ ] 3.6 Generate `api/openapi.json` and the web app's types, and verify that the test that compares them passes

## 4. Web app

- [ ] 4.1 Give the value form the choices **New value** and **Change** with date, amount, reason, payee and note, and verify with component tests for a stated value, interest, costs, a dividend below zero, which shows the error, and a value equal to the balance
- [ ] 4.2 Show the list of value updates on the page of a tracking account, with **Edit** and **Delete**, and verify with component tests for each scenario in "Value updates of an account", and for an edit rejected because of a newer version
- [ ] 4.3 Show a reason select for change rows in the Import page's editor, with the same-payee offer, and verify with component tests for each scenario in "Reason on the Import page"

## 5. Documentation

- [ ] 5.1 Update `docs/import.md` with the four types, value changes in tracking accounts, the note on value rows, their duplicates and MT940 statements of tracking accounts, add a change row and a value row with a note to the example file that is a test fixture, and verify that the fixture passes the check with the rows the document describes

## 6. Integration check

- [ ] 6.1 Add a browser test against the built container that records interest and a stated value on a tracking account by hand, changes the reason of one, imports a made-up MT940 statement of that account with interest, costs and a transfer, sorts one row into dividend, and checks that the dashboard's section Investments and interest shows each amount in its column while income, costs and funds did not change
- [ ] 6.2 Check the account page, the value form and the dashboard section at 360, 1024 and 1440 pixels with several years of value updates and long account names, and look at the pictures

## Workflow follow-up

- Archive after `add-mt940-import` and `edit-import-categories` are archived, so that the deltas for `mt940-import` and `transaction-import` apply to main specs that already have their requirements.
