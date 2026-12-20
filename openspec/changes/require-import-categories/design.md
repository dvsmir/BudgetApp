# Design

## Context

An MT940 statement becomes rows of the CSV format in `connect::connect`, which fills in the category from history or "To sort" (`TO_SORT`) and parses each row with `file::parse`, the same parser as a CSV file. `change::apply` then rewrites the values of changed rows and parses them again, `file::group` makes units, and `check::check` resolves names, finds possible duplicates and decides which units are saved.

`file::parse` gives an income, expense or refund row without a category the error "Enter a category." at once. Possible duplicates are only found later, in `check::check`, so a parse error cannot depend on whether a row is skipped.

On the Import page, an empty Category cell of an editable row already reads as a button "Choose", named "Category of line N: none".

## Goals / Non-Goals

**Goals:**
- No row of a statement is saved without a category, and the import never creates one.
- Skipped duplicates, such as the overlap of two statements, need no sorting.

**Non-Goals:**
- Changing the rule for CSV files. A CSV row without a category keeps the error "Enter a category." from parsing, also when it is a skipped duplicate: a CSV file is written by hand or by a tool, and its author can fill in every category.

## Decisions

### 1. A row to sort is marked, and its error waits for the duplicates

`connect` leaves the category of a row without usable history empty, and sets a new field `Row::to_sort`. Right after `file::parse`, it drops the parse error "Enter a category." from such a row, since that row has a reason to be empty. `change::apply` keeps `to_sort` when it parses a changed row again, and drops the same error if the change gives no category, for example a change of only the tags.

After possible duplicates are known, `check::check` gives every row with `to_sort` and no category, in a unit that is saved, the error "Choose a category." in the column Category. The number of rows with errors, the line numbers of the message and the blocking of the import then work as for any other error.

*Alternative:* keep "To sort" as a category name in the rows and refuse to import rows in it. The check would then list "To sort" as a new category the import never creates, and the page would show a category that is not one. An empty cell says what it is.

*Alternative:* a new kind of blocking, apart from errors. The page would need a second count, message and filter, while "rows with errors" already leads to them.

### 2. The message about errors of a statement

For a statement, the message ends with: "Choose a category for each row without one, and create the missing accounts below, or save the rows as CSV, correct them and choose that file." The part about accounts stays only when accounts are missing. Each error still says what it is beside its cell.

### 3. Learning keeps skipping "To sort"

`TO_SORT` stays as the name that learning skips (decision of `Categories that history skips`), so that transactions an earlier version put into "To sort" do not teach the next import. Nothing else treats the name as special: an existing "To sort" can be chosen, renamed and archived like any category.

### 4. Saving as CSV

A row without a category is written with an empty Category, so the saved file has the error "Enter a category." for it, as a CSV should.

## Risks / Trade-offs

- [The first statement of a household without history has many rows to sort] → The offer for the same payee sorts every visit to a shop at once, the message lists the lines, and `add-import-rules` sorts most of them before the user sees them.
- [Tests and fixtures expect "To sort"] → They change in the same tasks as the behaviour they test, including the randomised test of imports.
- [A row to sort that the user later includes as a duplicate gets an error the user did not see before] → The check after including it shows the error at once, and the message lists its line.
