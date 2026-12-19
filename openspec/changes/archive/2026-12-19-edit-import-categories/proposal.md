# Proposal

## Why

After an MT940 import, many rows land in "To sort", and a CSV from a spreadsheet often has a misspelled or archived category. Today the only fix is to edit the file outside the app, or to import and then correct each transaction one by one. Sorting a statement on the Import page, before anything is saved, is faster. It also keeps the import whole: undo removes the categories it created. And because later imports learn from past transactions, sorting once on the Import page teaches the next statement.

## What Changes

- On the Import page, the user can change the **category** of any income, expense, refund or transfer row, and the **tags** of any expense or refund row. This works for CSV and MT940 files alike. No other value of a row can be changed.
- For money in, choosing an income category makes the row income, and choosing an expense category makes it a refund. For money out, only expense categories are offered.
- A category or tag that does not exist can be typed in. Like the names of the file, it is created only when the user imports, it is listed as new in the check, and undoing the import removes it.
- After choosing a category for a row, the page **offers to apply it to the other rows of the file with the same payee** that the user has not changed, such as every "ALBERT HEIJN" row. Payees are compared as the MT940 learning compares them.
- Every change checks the file again, as including a duplicate does. Changed cells are marked, and a change can be undone back to the file's value. A category error, such as an archived category, can now be fixed on the page. Every other error still has to be corrected in the file.
- The page asks before it drops changes that are not imported, as the transaction forms do with typed text. Choosing another file drops them after the same question.
- Saving the rows of an MT940 file as CSV includes the changes.

### Out of scope

- Changing any other value of a row: date, account, amount, type apart from the income and refund choice above, payee, note or group. These still come from the file.
- Splitting a row into several categories, or joining rows, on the Import page.
- Keeping changes after the page is closed or the file is chosen again.
- Rules for payees that are stored apart from transactions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transaction-import`: "Errors block the import" changes, because the page may now change categories and tags. New requirements cover changing a category, changing tags, new names typed on the page, applying a category to the same payee, checking after a change, undoing a change, and asking before changes are dropped.

This change builds on `add-mt940-import`, which brings "To sort", the payee comparison and saving as CSV. It is applied and archived after that change.

## Impact

- **API**: `POST /imports/check` and `POST /imports` take an optional `changes` list, keyed by line, with a category (name and type) and tags (names). `CheckedRow` shows which cells were changed and the file's own values. The fingerprint covers the changes, because it covers the rows' values.
- **Service**: Changes are applied to the rows' values before the rows are parsed, so every rule of the check still applies. The service still keeps nothing between requests.
- **Web app**: Editable category and tag cells in the Import table, an offer to apply a category to the same payee, a question before changes are dropped, and pickers that pass names rather than creating categories and tags at once.
- **Documentation**: `docs/import.md` says that categories and tags can be changed on the page.
- **Data and dependencies**: None.
