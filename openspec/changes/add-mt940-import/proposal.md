# Proposal

## Why

The household's current bank, ABN AMRO, exports statements as MT940 files. Converting each export into the app's CSV by hand or with AI is slow, and every month brings a new one. v5 left bank formats to "later, by connectors". This is the first connector. It reads MT940 directly, so a monthly statement goes in with one file and no conversion step.

## What Changes

- Accounts get an optional **bank account number**: an IBAN, or the bank's own account number. It is unique, and it can be set when an account is created or later.
- The Import page also accepts **MT940 files**. The service recognises the format by the content, and the check, preview, duplicates, all-or-nothing import, list of imports and undo all work as they do for CSV.
- Each statement in the file is matched to an account by its number (`:25:`). The statement's currency must be the account's currency.
- Each entry (`:61:` with its `:86:`) becomes one row in the app's columns: date, amount with its sign, type, category, payee and note. The payee, the note and the other party's IBAN are taken from ABN AMRO's layouts of `:86:`: SEPA transfers, direct debits and iDEAL payments (`/TRTP/…/NAME/…/REMI/…`), card payments (`BEA`, `GEA`, `eCom`), and other text such as bank costs. Each statement must add up from its opening to its closing balance, or the file is rejected. Other banks' MT940 is read with the general rule for other text.
- **Categories come from history.** A row gets the category of the latest transaction in the app with the same payee, ignoring letter case, numbers and punctuation, so "ALBERT HEIJN 1234" and "Albert Heijn 5678" count as the same payee. Money in for a payee whose last transaction was an expense becomes a refund. When the payee has no history, the row goes to the category **To sort**: an expense category for money out and an income category for money in. The import creates **To sort** when it does not exist.
- **Transfers between own accounts.** When the other party's IBAN is the number of another account in the app, the entry becomes a transfer. When the file has both sides, they are paired. When it has one, the other side is added in the other account on the same date.
- When a statement names a number that no account has, the page offers to create the account with that number, with the currency and opening balance from the statement already filled in, or to give the number to an existing account. Then the file is checked again.
- The summary per account also shows the bank's closing balance from the file, so the user can see whether the app's balance agrees with the bank.
- The page can save the converted rows as a CSV file in the app's format. The user can change categories there and import that file instead.
- The import description in `docs/import.md` gets a section on MT940.

### Out of scope

- Other files from ABN AMRO (TXT, Excel, CAMT.053), and MT940 layouts of other banks beyond the general rule.
- Downloading statements from the bank, or any connection to a bank.
- Changing rows or choosing categories on the Import page. Until `edit-import-categories` adds that, the CSV download is the way to change them before importing.
- Rules that the user writes for categories, and learning from anything but past transactions.
- Statements of tracking accounts beyond transfers. Interest and costs in a tracking account are errors, as in CSV, and value updates from the statement's balance are not made. This needs fixing, and it comes in a separate change.
- Cash withdrawals as transfers to a cash account. They are expenses, with a category learned like any other.

## Capabilities

### New Capabilities

- `mt940-import`: Reading MT940 statements, matching them to accounts by number, turning entries into rows with payees, types and categories learned from history, transfers between own accounts, accounts that are missing, the bank's closing balance, and saving the rows as CSV.

### Modified Capabilities

- `accounts`: A new requirement for an account's bank account number: optional, unique, written as an IBAN or the bank's own number, and changeable at any time.

`transaction-import` keeps its requirements. They hold for the rows that an MT940 file becomes, apart from how accounts are found and listed as missing, which `mt940-import` states for MT940.

## Impact

- **Data**: A migration adds an optional, unique bank account number to accounts. Existing data does not change.
- **API**: Accounts get the field `bankNumber` in answers, new accounts and changes. The check of an import gains the file's format, the bank's closing balance per account, and for a missing account its number, currency and opening balance. The requests and their limits stay the same.
- **Service**: A new MT940 reader and a step that turns its entries into rows before the existing check. The check finds accounts by number for MT940 rows and learns categories from past transactions.
- **Web app**: The number on the account forms and in the account list. On the Import page: MT940 files can be chosen, a file in Windows-1252 is accepted when it is MT940, missing accounts are offered by number, the closing balance is shown, and the rows can be saved as CSV.
- **Documentation**: `docs/import.md` and the README.
- **Dependencies**: None.
