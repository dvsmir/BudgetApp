# Design

## Context

The check of a file reaches the page as one `ImportCheck`. Its `errors` is the number of rows with errors, and each `CheckedRow` has its `line` and its `errors`, each with a column and a message. That is all this change needs, so the server stays as it is.

In `ImportScreen.tsx`, `Checked` writes the message about errors and places `Rows` below the summary. `Rows` owns its own state: the Show filter (`show`), the Account filter (`account`), how many rows are shown (`limit`, which starts at 200 and grows by 200 with "Load more") and the open editor. The message and the table are siblings, so the message cannot reach that state today.

A row of the file can appear twice in the table: an added side of a transfer shares the line of its entry.

## Goals / Non-Goals

**Goals:**
- Getting from the message to any row with an error in one step, however long the file is and whichever filters are set.
- Error rows that can be told apart while scrolling, without reading every cell.

**Non-Goals:**
- A new way of showing rows. The existing Show filter does "Show only these".
- Moving the focus or the scroll on its own when a check arrives. Only the user's choice moves them.

## Decisions

### 1. The filters move up to `Checked`

`show`, `account` and `limit` move from `Rows` to `Checked`, and `Rows` gets them with their setters as props. The message then sets them directly. They stay in React state, not in the address: the page already keeps changes to rows only in memory, and a reload checks the file again anyway.

*Alternative:* a "go to line" request passed down to `Rows`, which then sets its own state. That needs an effect that reacts to a request object and must be reset afterwards, so it is harder to follow than plain shared state.

### 2. The lines come from the rows

The page builds the list of lines from `checked.rows`: the rows with at least one error, one line each in the order of the file, without the duplicates that added sides of transfers bring. It shows the first 10. When there are more, it adds "and N more", where N counts the rest. `checked.errors` still gives the number in the sentence. Because the list is derived from the check, it changes with every new check, for example after the user fixes an archived category, without any state of its own.

### 3. Going to a line

A line number in the message is a button that looks like a link. It does not change the address, and it acts on the page instead of opening something. Choosing line N does this:

1. If the current Show or Account filter hides the row, set Show to all rows and Account to all accounts.
2. Find the index of the first row with line N among the rows now shown, and raise `limit` to at least that index plus one. `limit` keeps its steps of 200, so "Load more" goes on from there.
3. After the render, bring the row header of line N into view (centred) and put the focus on it. The row header gets `tabIndex={-1}` and an id made from its line, so it can take the focus without joining the tab order.

Step 3 runs from an effect keyed on a target line, which is cleared once the row has the focus. That way a later check that rebuilds the table does not scroll again.

The open editor stays open. If the editor of another row is open, it is closed, so that the row with the error is not pushed away by a large editor above it.

### 4. "Show only these"

The button sets Show to rows with errors and Account to all accounts, and sets `limit` back to 200, as the filters do when changed by hand. It is shown only when the table does not already show exactly that.

### 5. Marking a row with an error

The row already has `data-status="error"`. The CSS gives it a red edge on its left side, as a `box-shadow` inset on the row header. The row header becomes sticky, as the first column of the dashboard tables is, so the line number and its mark stay visible when the table scrolls sideways on a phone. The line number turns red and bold. For a screen reader, the row header is named "450, has an error" with `aria-label`, so a list of row headers says which rows have errors. A visually hidden part says the same in the text of the row; it is hidden from the accessibility tree, because Chrome would otherwise name the header "450 , has an error". Each bad cell stays marked as it is now, with its message.

A possible duplicate keeps its own look. A row that has an error and is also a duplicate looks like a row with an error, as `data-status` already decides.

## Risks / Trade-offs

- [Raising `limit` to line 1900 of a 2000-row file renders up to 2000 rows at once] → The table already does this after 9 clicks on "Load more", and a check of 2000 rows is in the spec. The browser test uses a file long enough to need a jump past the first 200 rows.
- [Moving the filters out of `Rows` touches code that the sorting of categories also uses] → Only the place of the state changes, not its use. The existing component and browser tests of the Import page cover the filters and the editor.
- [Taking the focus away from the message could confuse a keyboard user] → The focus moves only when the user picks a line, and it moves to the header of the row they chose, which reads its line and its error.
