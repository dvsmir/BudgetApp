# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- `ledger.rs` holds every rule for transactions, transfers, opening balances and value updates. Its public functions open their own database transaction. Its checks, such as `check_transaction`, `check_transfer` and `insert_lines`, already work on a connection.
- `Amount::parse` reads exactly the amount form the file uses: a dot, at most two decimals, an optional minus, nothing else.
- Errors name a field, such as `lines[1].categoryId`. The web app shows them beside that field.
- Names of accounts, categories and tags have a `name_key` for matching without letter case.
- `sha2` is a dependency already. Requests have axum's default body limit of 2 MB.
- The browser calculates nothing with money. Pages that change data ask the service again.
- Delete buttons ask for confirmation with the shared `ConfirmButton`.
- The real files of the household are private. Tests, examples and documentation use made-up data only.

## Goals / Non-Goals

**Goals:**

- A file can create nothing that the forms could not.
- A check of 25000 rows takes less than 2 seconds, and the import less than 5 seconds.
- The service keeps nothing between the check and the import.

**Non-Goals:**

- Reading any other format.
- Changing rows in the browser.
- Background jobs or progress reports. A file this size is handled within one request.

## Decisions

### 1. The browser sends the whole file to every request

`POST /api/v1/imports/check` and `POST /api/v1/imports` both take `{ fileName, content, include }`. `content` is the text of the file. `include` lists the line numbers of possible duplicates to import anyway. The check answers with every row, its errors, the summary, the new categories and tags, the possible duplicates, and a `fingerprint`. The import repeats the whole check in its write transaction. It saves only when the result has the same fingerprint as the one the browser sends, and otherwise answers 409 with the new check.

The browser reads the file with `TextDecoder("utf-8", { fatal: true })`, so a file in another encoding is rejected before anything is sent. Including or skipping a duplicate checks again, because the balance after the import changes and the browser does not add up money.

These two requests accept bodies up to 16 MB, enough for a file of 10 MB with JSON escapes. All other requests keep the default.

*Alternatives:* Storing the uploaded file on the service between the two steps needs cleaning up, and breaks with a restart. Uploading as `multipart/form-data` adds a dependency and makes the API description harder to read, for no gain at this size.

### 2. Fingerprint

The fingerprint is a SHA-256 of the check's result in a fixed order: the rows that will be saved, with their resolved accounts, categories, tags and duplicate state, and the new categories and tags. It does not contain database ids that a new check would produce again anyway. Two checks of the same file on unchanged data give the same fingerprint, also after a restart.

### 3. Parse, then group, then resolve

The check works in four steps, each adding errors to rows instead of stopping:

1. **Read.** The `csv` crate reads the text, after a leading byte order mark is removed. Each record keeps its line number in the file, also when a quoted value spans lines. Empty lines are skipped. A file error, such as an unknown column, stops here.
2. **Values.** Each row is parsed on its own: date, amount, type, sign, required and forbidden columns, lengths.
3. **Groups.** Rows are grouped by Group into split transactions and transfers. Rows without a Group become their own transaction. Group errors are added to every row of the group.
4. **Names and money.** Accounts, categories and tags are loaded once and matched by `name_key`. Then duplicates are found, value rows are turned into differences, and the summary per account is added up.

Errors carry the column name of the file, so the web app shows them beside the right cell.

*Alternative:* Calling `ledger::add_transaction` per row would stop at the first error and needs thousands of queries. The check loads what it needs once and works in memory.

### 4. Saving in batches, guarded by the database check

The import runs in one write transaction. It checks the file again inside that transaction, so the check sees exactly the data that the rows are added to. Then it inserts the transfers, transactions, lines and line tags in statements of 1000 rows each, with ids chosen in advance. Before the commit it runs the ledger's database check (`ledger::check_on`) on the open transaction. If that finds anything, which means the import's own check missed a rule, the whole import is rolled back and the service answers with an error.

The import's check enforces every rule that the ledger's forms enforce. A test sends every error case of the ledger's forms as a file row and verifies that the check reports it.

*Alternative:* Calling the ledger's checks and inserts for each transaction, through variants that take an open connection. Measured on 25000 rows, this took 7 seconds even in an optimised build, against the 5 seconds allowed. Batches take under 1 second.

### 5. Possible duplicates

The check loads the transactions of the file's accounts between its first and last date, with the date, the total and the payee key of each, and the transfers between those accounts with both sides. A file transaction matches an existing one with the same account, date, total and payee key. A file transfer matches an existing transfer with the same accounts, dates and amounts. Matching goes in line order, and each existing record is used at most once, so two equal coffees in the file can match only as many existing ones as there are.

### 6. Value rows

For each account with value rows, the check adds up the balance at the end of each date: existing entries up to that date plus the file's rows that will be saved, in date order. A value row becomes the difference from that balance. A difference of zero records nothing, as in the form.

### 7. Imports are recorded

A migration adds:

```sql
CREATE TABLE imports (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    file_name    TEXT NOT NULL,
    created_by   INTEGER NOT NULL REFERENCES users (id),
    created_at   INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

ALTER TABLE transactions ADD COLUMN import_id INTEGER REFERENCES imports (id);
ALTER TABLE categories   ADD COLUMN import_id INTEGER REFERENCES imports (id);
ALTER TABLE tags         ADD COLUMN import_id INTEGER REFERENCES imports (id);
CREATE INDEX transactions_import ON transactions (import_id);
```

The number of transactions in the list is counted when the list is requested, each transfer once, so that it stays right when someone deletes an imported transaction. The database check makes sure that both sides of a transfer come from the same import, or neither does, so that undo never leaves half a transfer.

Undo, `DELETE /api/v1/imports/{id}`, runs in one write transaction:

1. Delete the import's transactions, and the transfers that have no side left.
2. Delete the categories and tags with this `import_id` that no line, transfer, budget assignment or tag link uses any more.
3. Delete the import.

`GET /api/v1/imports` lists imports with `changed`: the number of its transactions whose version, or the version of their transfer, is above 1. The confirmation shows it.

*Alternative:* Deleting an import's records in the browser, one request each, would leave half an import after an error, and would take thousands of requests.

### 8. Web app

- `/import` is a page of its own, outside the Transactions layout. The Import button is a link next to Add, and carries the current filters, so that going back restores them.
- The rows are shown in parts as the user scrolls, like the list of transactions, so that 25000 rows do not slow the page. The table has the file's columns plus the line number. A cell with an error is marked, and its message is beside it.
- After an import, the page shows how many transactions were imported, with a link to the transactions, and the list of imports starts with the new one.
- Undo uses the shared `ConfirmButton`, with the number of changed transactions in the question.
- The check lists missing accounts in `missingAccounts`: each name as first written in the file, the number of its rows and its first date. The service finds them while it matches names, so the page does not have to read error messages. Archived accounts are not in the list.
- Above the rows, the page shows each missing account with **Create account**. That opens a small form on the page itself: the name from the file, which cannot be changed there, currency, type, opening balance (0.00 by default) and opening date (the first date of its rows). It saves with the existing `POST /api/v1/accounts`, and then checks the file again with the same included duplicates. The file stays in the page, so the user does not choose it again. A misspelled name is corrected in the file instead, so the form does not let the name differ from the file.

  *Alternative:* Creating accounts during the import, as for categories. The file does not say the currency, type or opening balance, and a misspelled name would quietly add an account that changes balances, the dashboard and the budget.

### 9. Documentation

`docs/import.md` describes the format with every column, every rule, the error messages a converter is likely to meet, and a made-up example file. The same example is a test fixture, so that the document cannot drift from what the service accepts.

## Risks / Trade-offs

- [The import's check misses a rule of the ledger] → The database check runs before the commit and rolls the whole import back. A test runs every error case of the ledger's forms through the import's check.
- [A file of 50000 rows makes a large response] → The rows go as short arrays of text, and the page renders them in parts. The limits keep the worst case near 15 MB.
- [Undo deletes transactions that were changed after the import] → The confirmation says how many. The spec chose this over keeping changed ones, which would leave a partial import.
- [The other person changes data between check and import] → The fingerprint catches it and the user sees the new check.
- [Real household data in the repository] → Tests and documentation use made-up files only. Real exports stay outside the repository.

## Migration Plan

1. The migration only adds a table, columns and an index. Existing rows get `NULL` and are not part of any import.
2. As for every structure change, the service makes a backup before migrating, and the operations guide's way back applies. The previous version does not start with the newer database, so going back needs the backup.

## Open Questions

- Whether to show the rows of a large file without errors folded by account. This can wait until the household has imported a few years.
