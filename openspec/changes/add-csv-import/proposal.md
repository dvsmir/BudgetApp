# Proposal

## Why

Years of the household's history are in a spreadsheet and in bank statements, and typing them in by hand is not realistic. Without that history, the dashboard and the balances cannot be checked against real life. Every source has its own layout, so the app gets one file format of its own. Any other export, from the spreadsheet or a bank, is converted into it outside the app, by hand or with AI, and later by connectors.

## What Changes

- Define the app's own CSV format for transactions. One row is one line of a transaction, with the columns Date, Account, Amount, Type, Category, Payee, Note, Tags and Group. The types are income, expense, refund, transfer and value. Rows with the same Group form a split transaction or the two sides of a transfer.
- Add an **Import** page, opened with a button next to **Add** on the Transactions page.
- Check a file completely before anything is saved. Show every row with its line number, every error with its line and column, a summary per account, the categories and tags that the import will create, and possible duplicates.
- Block the import while the file has errors. The file is corrected outside the app and chosen again. The page does not edit rows.
- Skip possible duplicates of existing transactions by default, with the choice to include each one.
- Save everything at once or nothing. Create missing categories and tags after the user has seen them in the preview.
- List the accounts that the file names but that do not exist, and offer to create each one on the Import page, with the currency, type and opening balance that the user chooses.
- Keep each import as a batch that either person can undo as a whole.
- Describe the format in a document that can be given to a person or an AI who converts other files.

### Out of scope

- Reading bank formats or the spreadsheet directly, such as bunq CSV, ABN AMRO Excel or MT940 files. They are converted to the app's format first.
- Guessing types, categories or payees, and connectors to banks.
- Creating accounts by themselves, or opening balances from a file. The file does not say an account's currency, type or opening balance, so the user gives them.
- Editing rows on the Import page.
- Exporting transactions in the same format.
- Matching imported rows to transactions that were typed by hand, beyond showing possible duplicates.

## Capabilities

### New Capabilities

- `transaction-import`: The CSV format of the app, checking and previewing a file, importing it as one batch, duplicates, and undoing an import.

### Modified Capabilities

None. Transactions, transfers and value updates from a file follow the existing rules of `transactions`, `transfers`, `accounts`, `categories` and `tags`. The new button on the Transactions page belongs to the import.

## Impact

- **Data**: A new table for imports, and a reference from each transaction to the import that created it. Existing data does not change.
- **API**: New requests under `/api/v1` to check a file, import it, list imports and undo one. These requests accept a larger body than the others.
- **Service**: Import uses the same checks as entering by hand, so a file cannot create anything that the forms could not.
- **Web app**: A new page `/import` and a button on the Transactions page.
- **Documentation**: A description of the format in `docs/`.
- **Dependencies**: The Rust crate `csv` for reading files in the service.
