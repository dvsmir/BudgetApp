# Design

## Context

The repository has no application code, so this change sets the structure that later changes build on. See proposal.md for motivation and specs/ for required behavior.

Constraints that shape the approach:

- Two users, normally one writing at a time. Data volume is small: thousands of entries per year.
- One container on a home network, with no internet access needed and no other services.
- The next change adds zero-based budgeting with a separate pool per currency. Importing from banks and a native mobile app come later.

## Goals / Non-Goals

**Goals:**

- Make it structurally impossible for a transfer to be counted as income or spending.
- Choose a data model that budgeting and bank imports can extend without changing existing tables.
- Keep one process, one database file and one language at run time.

**Non-Goals:**

- Fields or abstractions for connectors. Adding them later is a small migration.
- Handling many simultaneous users or large data volumes.
- Protecting a service that is exposed to the internet. That would need at least login throttling and a trusted certificate.

## Decisions

### 1. One Rust service that also serves the web files

```
browser --https :8443--> Rust service
                           /api/v1/*   JSON API
                           /*          static React files
                             |
                         /data/budget.sqlite
                         /data/tls/      generated certificate
                         /data/backups/
```

- `axum` for HTTP, `axum-server` with `rustls` for TLS, `sqlx` for SQLite and migrations, `tokio` for the backup timer.
- The image is built in stages: Node builds the web files, Rust builds the binary, and the final image has only the binary and the static files.
- Repository layout: `server/`, `web/`, `api/openapi.json`, `Dockerfile`, `docs/`.

*Alternative:* a Node server in front of Rust. Rejected because it adds a second run time, and server-side rendering has no value for two users.

### 2. REST with generated types

Rust types produce an OpenAPI document through `utoipa`. The binary has an `openapi` command that prints it, and the result is committed as `api/openapi.json`. The web client generates its TypeScript types from that file. A test fails when the committed file is out of date.

| Resource | Methods |
|---|---|
| `/login`, `/logout`, `/me` | POST, POST, GET |
| `/accounts`, `/accounts/{id}` | GET, POST, PATCH, DELETE |
| `/accounts/{id}/value-updates`, `.../{entryId}` | POST, DELETE |
| `/categories`, `/tags` and `/{id}` | GET, POST, PATCH, DELETE |
| `/transactions`, `/transactions/{id}` | GET, POST, PUT, DELETE |
| `/transfers`, `/transfers/{id}` | GET (one), POST, PUT, DELETE |
| `/summary` | GET, same filters as `/transactions` |

Transactions and transfers use PUT with the full record, because the lines only make sense as a complete set. Accounts, categories and tags use PATCH.

Errors use normal HTTP statuses with the body `{ code, message, field }`: 401 without a session, 404, 409 for conflicts (outdated version, name taken, record in use, one side of a transfer), and 422 for invalid input.

*Alternative:* GraphQL. Rejected because one client with few screens does not justify the extra machinery.

### 3. Transaction header and lines, with the type on the line

A `transactions` row is what a bank statement would show. Its `transaction_lines` say what the money was for. Every entry in an account uses these two tables, including transfer sides, opening balances and value updates.

```
accounts          id, name, currency, type, archived, version
categories        id, type, name, archived, version
tags              id, name, archived, version

transactions      id, account_id, date, amount, payee, note,
                  created_by, created_at, updated_at, version
transaction_lines id, transaction_id, position, kind, amount,
                  category_id?, transfer_id?, note
line_tags         line_id, tag_id
transfers         id, category_id?, note, created_by, version

users             id, name, password_hash
sessions          token_hash, user_id, last_used_at
```

`kind` is one of `income`, `expense`, `refund`, `transfer`, `opening`, `revaluation`.

- **Balance** is `SUM(transactions.amount)` for an account. It is never stored.
- **Income** is the sum of `income` lines. **Spending** is the negated sum of `expense` and `refund` lines. Transfers cannot leak in, because the query selects kinds and does not look at the sign.
- Type on the line costs nothing now and allows bank rows that mix types, such as a salary with a reimbursement.

Database constraints back up the service code:

- `STRICT` tables and foreign keys.
- `income` and `refund` amounts are above zero, `expense` amounts are below zero.
- `transfer_id` is set exactly when the kind is `transfer`.
- `category_id` is set exactly when the kind is `income`, `expense` or `refund`.

*Alternative:* a category directly on the transaction, with optional splits. Rejected because every query would need two paths.
*Alternative:* one transaction per category. Rejected because a future bank row would not match any of them.

### 4. One module writes the ledger

All changes to transactions, lines, tags on lines and transfers go through one `ledger` module, and each operation runs in one database transaction. SQLite cannot check across rows that lines add up to the total, or that a transfer has exactly two sides, so this module enforces both. It also checks that each line's category is from the matching list. A consistency check function verifies the same rules over the whole database, and tests run it after each scenario.

Future connectors call this module too, which keeps one set of rules. Because every line needs a category, a connector must supply one. It is expected to guess it, and the import change decides how guesses are reviewed.

### 5. Transfers own their two sides

Creating a transfer writes one `transfers` row and two `transactions`, each with a single `transfer` line pointing to it. `/transactions/{id}` refuses to change or delete such an entry and returns the transfer's id, so the client can open the right editor.

The category is stored on the `transfers` row and not on the lines, so it can never appear in spending by category. The budgeting change will use it to move available money between currencies.

The rate is calculated from the two amounts when it is shown and is not stored.

### 6. Money

| Layer | Form |
|---|---|
| SQLite | `INTEGER`, hundredths of the currency unit |
| Rust | `Money { minor: i64, currency }`. Adding different currencies is an error |
| JSON | Decimal string with two decimals, such as `"1234.56"`. Never a JSON number |
| Screen | Formatted for the browser's language |

- EUR, USD and RUB all have two decimals. The currency comes from the account and is not repeated on entries.
- Amounts are limited to 999,999,999,999.99 in either direction, so sums stay far from the `i64` limit.
- Line amounts are positive in the API. `amount` on a transaction is signed, like a bank row, and must equal the signed sum of the lines. The server applies the signs.
- The server calculates every stored or reported number. The only calculation in the browser is the remaining amount while splitting. It uses whole hundredths in one tested helper, and the server checks the result again.
- In a form, spaces are ignored and one comma or point is the decimal separator. Anything else, including `1.234`, is shown as an error and not guessed.

*Alternative:* hundredths as integers in JSON. Rejected because each client would have to convert, and `19.99 * 100` is not exact in JavaScript.

### 7. Tags on lines

Tags link to lines and not to transactions, so part of a receipt can belong to a project. With a tag filter, totals select lines that have the tag (`EXISTS`) and do not join, so a line with several tags is not counted twice. Totals of two tags can overlap and must not be added together.

*Alternative:* projects as categories. Rejected because a project such as a renovation includes spending from many categories.

### 8. Version check on changes

Accounts, categories, tags, transactions and transfers have a `version` number. Every change or deletion sends the version the client has read. The update runs with `WHERE id = ? AND version = ?`, and no affected row means 409.

SQLite runs in WAL mode with one connection for writing and a small pool for reading.

### 9. Login

- Passwords are hashed with Argon2id.
- A session token is 256 random bits in a cookie with `HttpOnly`, `Secure` and `SameSite=Strict`. The database keeps only its SHA-256 hash.
- `last_used_at` is updated at most once an hour. A session ends after 30 days without use.
- Requests that change data must have the JSON content type. Together with `SameSite=Strict`, this blocks requests forged by other sites.
- Operator commands: `user add <name>` and `user set-password <name>`. Both ask for the password and do not accept it as an argument, so it does not end up in the shell history.

A bearer token for the mobile app can use the same session table later.

### 10. TLS inside the service

Settings are environment variables: `BUDGET_TLS_NAMES` (host names and IP addresses), and optionally `BUDGET_TLS_CERT` and `BUDGET_TLS_KEY`.

- Without a provided certificate, `rcgen` creates one in `/data/tls/` that is valid for 800 days. Apple devices reject manually trusted certificates that are valid for more than 825 days.
- A provided certificate is read from its own path, so the service never overwrites it.

*Alternative:* a proxy that handles TLS. Rejected because it would be a second service. It can still be placed in front later.

### 11. Backups

A timer checks every hour and makes a backup when the latest one is at least 23 hours old. `VACUUM INTO` writes a consistent copy under a temporary name, and the file is renamed when complete, so a broken copy is never counted. The oldest files above 30 are deleted afterwards.

The service also makes a backup before it applies a database migration.

### 12. Web client

React with Vite and TypeScript, `openapi-fetch` for typed requests, TanStack Query for loading data, and React Router for navigation. After each change the client reloads the affected data and does not calculate new balances itself.

Screens: login, accounts, entries (with filters and totals), add or edit a transaction, add or edit a transfer, categories, and tags. Layouts are designed for 360 pixels first and widen for a computer.

### 13. Income and expense categories in one table

Both lists use one `categories` table with a fixed `type` of `income` or `expense`, and names are unique per type. One table gives both lists the same API and screens. Refunds use expense categories because they reduce that spending.

Income categories are for reporting. They do not hold budgeted money: in the budgeting change, all income goes to Ready to Assign.

*Alternative:* one list for both types. Rejected because "Salary" would be offered for expenses and would appear in the budget.
*Alternative:* optional categories with a list of uncategorised entries. Rejected because such entries would leave gaps in the totals and the budget.

## Risks / Trade-offs

- [Users get used to the browser's certificate warning] → Document how to install the certificate on each device, after which there is no warning.
- [Backups are on the same disk as the database] → Document copying `/data/backups` to another machine. The app cannot solve this alone.
- [The rule that lines equal the total is enforced in code, not by the database] → Only the ledger module writes these tables, and the consistency check covers it in tests.
- [A value update stores a difference, so adding an older entry later changes the resulting value] → Accepted. The user can state the value again.
- [Balances include entries dated in the future] → Accepted. There are no scheduled entries in this version.
- [One category per transfer may be too little when an exchange uses money from several categories] → The user can record several exchanges. Revisit in the budgeting change.

## Migration Plan

- **First release:** start the container with an empty data folder. The service creates the database. The operator then creates the two users.
- **Upgrades:** migrations run at start, after an automatic backup.
- **Rollback:** stop the service, restore the backup made before the migration, and start the previous image. Entries added after the upgrade are lost, so check a new version soon after upgrading.

## Open Questions

- How should budgeting treat the category of a transfer into a tracking account, for example as spending from that category's available money? The category is recorded either way, so this can be decided in the budgeting change.
