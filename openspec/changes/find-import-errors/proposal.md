# Proposal

## Why

In a long file with a few errors, the errors are hard to find on the Import page. The page says "3 rows have errors" at the top. The only way to those rows is the Show filter below the summary, and its default is all rows. The table shows 200 rows at a time, so an error on line 450 of a 600-row file is not in the page at all: scrolling does not reach it, and neither does the browser's search. Inside the table, only the bad cell is marked, so an error row looks almost like any other row.

## What Changes

- The message about errors at the top of the check lists the **line numbers** of the rows with errors, such as "3 rows have errors: lines 12, 450 and 803." With more than 10 such rows, it lists the first 10 and says how many more there are.
- Each line number in the message is a link to its row. Following it shows the rows up to that line if they are not shown yet, scrolls to the row and puts the focus on it. If the Show or Account filter would hide the row, both go back to all rows first, so a link never leads to nothing.
- Next to the line numbers, a button **"Show only these"** sets the Show filter to rows with errors and the Account filter to all accounts.
- **A row with an error is marked as a whole**, not only in its bad cell: its line number is marked as an error and the row has a mark along its edge. A screen reader reads its line number as having an error.
- This works the same for CSV files and MT940 statements, and keeps up with every new check, for example after the user fixes an archived category on the page.

### Out of scope

- Buttons for the next and the previous error in the table.
- Showing an error row together with the rows around it while the filter shows only errors.
- Changing which errors exist or how they are found. Every error already names its line and column.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transaction-import`: new requirements for the line numbers in the message about errors, going from a line number to its row, showing only the rows with errors from the message, and marking a whole row with an error. "Choose which rows to show" stays as it is.

## Impact

- Web app only: `web/src/screens/ImportScreen.tsx` (the message about errors, the rows table, its filters and its limit of 200 rows) and `web/src/styles.css`.
- No change to the server, the API or the database.
- Component tests of the Import page, and a browser test with a long file against the built container.
