# Proposal

## Why

An MT940 row whose payee has no usable history goes into "To sort", which the import creates as a category of its own. The import then goes through, and the rows that were never looked at count as spending and income in a category that means nothing. Every row should get a real category before it is saved. One the app cannot find, the user chooses on the Import page, where sorting rows is already possible.

## What Changes

- **BREAKING** A row of an MT940 statement that history cannot sort, or that has no payee, gets **no category** instead of "To sort". Money out is an expense and money in is income, as before, both without a category. The import no longer creates a "To sort" category.
- A row without a category has an error in its column Category, so the file cannot be imported until the user chooses a category for every such row on the Import page. The message about errors and its line numbers lead to these rows, and choosing a category for one row still offers it to the other rows of the same payee.
- The message about errors of a statement names the two ways to fix it: choosing categories on the page, and creating missing accounts.
- A row that is skipped as a possible duplicate needs no category, because it is not imported. Including it makes its missing category an error.
- A transfer to an IBAN that no app account has stays an expense, with a learned category or none, like any other row.
- Learning keeps skipping transactions in a category named "To sort", so that a category left by an earlier import does not teach the next one.
- `docs/import.md` describes rows to sort instead of "To sort".

### Out of scope

- Rules that sort rows by text in the payee or the note. They come in a change of their own, `add-import-rules`.
- Changing the existing "To sort" category or its transactions. The user can rename, sort or archive it like any other category.
- A choice of a category for many rows at once beyond the existing offer for the same payee.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mt940-import`: "To sort" is replaced by rows without a category that block the import until sorted, in the requirements on learning, transfers to unknown IBANs and the description of the import.
- `transaction-import`: a missing category of an included row is an error that blocks the import and is fixed on the Import page, and the scenarios of sorting start from a row without a category.

## Impact

- Server: `server/src/import/connect.rs` (no category instead of "To sort") and `server/src/import/check.rs` (the error, and none for skipped duplicates). No change to the database or the API's shape.
- Web app: the message about errors of a statement in `web/src/screens/ImportScreen.tsx`, and an empty Category cell that reads as a button to choose one.
- Tests that expect "To sort": API tests of MT940 imports and changes, the randomised test, component tests and browser tests of the Import page.
- `docs/import.md`: the section "Type and category: To sort".
