# Tasks

## 1. Bank account numbers

- [x] 1.1 Add `server/src/bank_number.rs` with `normalise` and `key` (Dutch IBAN to its ten digits without leading zeros, digits without leading zeros, otherwise the shown form), and verify with unit tests for spaces, dots, lower case, characters other than letters and digits, more than 34 characters, and an IBAN and its domestic number giving the same key
- [x] 1.2 Add the migration with `bank_number`, `bank_number_key` and the partial unique index, and verify that an existing database migrates after its backup and that its accounts have no number
- [x] 1.3 Add `bankNumber` to `Account`, `NewAccount` and `AccountChange` (an empty string removes it), with a field error that names the account that has the number, and verify with API tests for each scenario in "Bank account number", for setting the number on a used and on an archived account, and for two accounts saved at once with the same number
- [x] 1.4 Generate `api/openapi.json` and the web app's types, and verify that the test that compares them passes
- [x] 1.5 Add "Bank account number" to the account forms and show it in the account list, with its errors beside the field, and verify with component tests for creating, changing, clearing and a taken number

## 2. Reading MT940

- [x] 2.1 Add `server/src/import/mt940.rs`, which reads lines, tags, continuation lines, header lines, statements, balances and `:61:` entries without the database, and checks that each statement adds up, and verify with unit tests for each scenario in "Structure of a statement" and "Statement adds up", for `:60M:`/`:62M:`, a file in SWIFT blocks, CR LF and LF, and a file error for each missing or unreadable tag with its line
- [x] 2.2 Turn `:61:` into date and amount text, with `C`, `D`, `RC` and `RD`, an optional entry date and funds code, and verify with unit tests for each scenario in "Entry of a statement", for `1000,`, `335,5` and an amount with three decimals, which `file::parse` then reports at the column Amount
- [x] 2.3 Read ABN AMRO's `:86:` layouts (SEPA with known keys, `BEA`/`GEA`/`eCom` in the new and old layout, other text) into payee, note and IBAN, and verify with unit tests for each scenario in "Payee and note from ABN AMRO", for `IDEAL/WERO` with its slash, for a slash inside a description, for `USTD//` and `STRD/CUR/` codes, for SEPA text wrapped inside a word, for a card payment whose place goes on to a third line, and for card lines that are not padded
- [x] 2.4 Recognise the format by content in `import::run` and add `format` to `ImportCheck`, and verify with tests that an ABN AMRO file, a file in SWIFT blocks and every v5 CSV fixture are each read by the right reader, and that the 10 MB and 50000-row limits apply to MT940

## 3. From entries to rows

- [x] 3.1 Add `connect`, which finds the account of each statement by `bank_number_key` (a trailing currency code removed), writes the nine CSV values, and calls `file::parse`, and verify with API tests for each scenario in "Account of a statement", including an archived account and a tracking account with a card payment
- [x] 3.2 Add `bank_number` on `Row` for statements without an account, the error that names the number, and `number`, `currency` and `openingBalance` on `MissingAccount`, and verify with API tests for each scenario in "Statement without an app account", and that CSV checks still give null for these fields
- [x] 3.3 Learn types and categories by payee stem from the app's transactions, with "To sort" when nothing is usable, and verify with API tests for each scenario in "Category from history", "Categories that history skips" and "To sort", including an archived "To sort", a split transaction where the largest line decides, and a refund-only transaction, which money out does not learn from
- [x] 3.4 Find transfers between own accounts by IBAN, pair sides across statements within 5 days, add the other side when only one is in the file, and learn the transfer's category, and verify with API tests for each scenario in "Transfer between own accounts", "Both sides in one file" and "One side in the file", for two equal transfers on one day, and for an other account in another currency
- [x] 3.5 Add the duplicate rule for a transfer with an added side, and verify with API tests for each scenario in "Duplicate of a transfer with one side", that each existing transfer matches only one, and that a pair still uses the v5 rule
- [x] 3.6 Add the bank's closing balance to the summary, and verify with API tests for each scenario in "Closing balance of the bank", including skipped duplicates, which do not count, and two statements of one account where the latest one counts
- [x] 3.7 Import an MT940 file with `POST /imports` and undo it, and verify with API tests that the fingerprint is stable across two checks, that "To sort" and the added transfer sides are undone with the import, and that a statement of 3000 entries with 20000 transactions in the app is checked in under 2 seconds
- [x] 3.8 Add MT940 files to the randomised test, and verify after every step that balances equal the sum of all entries and that the database check finds nothing
- [x] 3.9 Generate `api/openapi.json` and the web app's types again, and verify that the test that compares them passes

## 4. Import page

- [x] 4.1 Accept `.sta`, `.940`, `.mt940` and `.txt`, and decode as Windows-1252 when UTF-8 fails and the text is MT940, and verify with component tests for each scenario in "MT940 file"
- [x] 4.2 Show a missing number with **Create account** (editable name, fixed currency, opening balance and date from the statement, the number) and **Use for an account** (accounts in that currency without a number), each checking the file again, and verify with component tests for each scenario in "Account for a missing number", and that an account in another currency or with a number is not offered
- [x] 4.3 Mark added transfer rows, key rows by their place, and show the bank's balance with "matches the bank" or the difference in the summary, and verify with component tests for an added row, a matching balance and a difference
- [x] 4.4 Add **Save as CSV** for MT940 checks, which leaves out skipped duplicates and quotes values as `docs/import.md` says, and verify with a component test for each scenario in "Save the rows as CSV" and an API test that the saved file of a fixture imports the same transactions as the MT940 file

## 5. Documentation

- [x] 5.1 Add the section "MT940 from ABN AMRO" to `docs/import.md` with a made-up statement that is also a test fixture, list the connector in the README, and verify that the fixture passes the check with the rows the document describes, covering "Description of MT940 import"

## 6. Integration check

- [x] 6.1 Add a browser test against the built container that imports a made-up ABN AMRO statement: create the account from the missing number, see "To sort" and a learned category, a transfer to a savings account with an added side, the bank's balance matching, import, import again with everything skipped, save as CSV, and undo
- [x] 6.2 Add the made-up fixture `server/tests/fixtures/abn-amro.sta` in the layout of an ABN AMRO export (CR LF, header lines before each statement, one statement per business day with the weekend in Monday's statement, every `:86:` layout of Context, wrapping inside words and a space lost on a wrap, amounts with 0, 1 and 2 decimals, transfers from the household's savings account), and verify with a unit test and an API test that all its statements add up, that every entry gets a payee, that no card number or reference of the bank is kept, that the bank's balance matches, and that the transfers from the savings account are found once that account has its number
- [x] 6.3 Check the Import page with an MT940 check at 360, 1024 and 1440 pixels, with missing numbers, added rows and the bank's balance, and look at the pictures

## Workflow follow-up

- Archive the change after the implementation is reviewed, and sync `mt940-import` and the `accounts` delta into `openspec/specs/`.
