# Tasks

## 1. Project skeleton

- [ ] 1.1 Create the Rust service in `server/` with settings from environment variables and a data folder, and verify `cargo test` and `cargo clippy` pass
- [ ] 1.2 Open SQLite in WAL mode with one writing connection, a reading pool and migrations at start, and verify with a test that a new data folder gets a migrated database
- [ ] 1.3 Add the API error format and OpenAPI generation with the `openapi` command, commit `api/openapi.json`, and verify with a test that fails when the file is out of date
- [ ] 1.4 Create the React + Vite client in `web/` with types generated from `api/openapi.json`, and verify `npm run build` and the type check pass
- [ ] 1.5 Serve the built web files from the service, with unknown paths opening the app, and verify with tests for a file, an app path and an unknown API path (404 as JSON)
- [ ] 1.6 Write `docs/development.md` with the commands to run, test and regenerate types, and verify each command runs as written

## 2. HTTPS and container

- [ ] 2.1 Serve only HTTPS and create, reuse and renew the self-signed certificate, and verify with tests for first start, restart, changed names and near expiry
- [ ] 2.2 Support a certificate provided by the operator, and verify with tests that a valid one is used and a missing or invalid one stops the start with a clear message
- [ ] 2.3 Write the multi-stage `Dockerfile`, and verify that the built image opens the app over HTTPS and contains no Node
- [ ] 2.4 Write `docs/operations.md` with how to start the container, its settings, and how to install the certificate on a computer, iPhone and Android phone, and verify the start commands run as written

## 3. Users and login

- [ ] 3.1 Add the users and sessions tables and the `user add` and `user set-password` commands, and verify with tests for a new user, a taken name, and sessions ending after a password reset
- [ ] 3.2 Add login, logout and `/me` with the session cookie, and verify with tests for success, identical failure messages, logout, a service restart and 30 days without use
- [ ] 3.3 Require a session for all other API paths and the JSON content type for changes, and verify with a test that calls every path in the OpenAPI document without a session
- [ ] 3.4 Build the login screen and logout, and verify in a browser that an ended session leads back to login
- [ ] 3.5 Add creating users and resetting passwords to `docs/operations.md`, and verify the commands in a running container

## 4. Ledger core

- [ ] 4.1 Implement `Money` with exact parsing and formatting, and verify with tests for too many decimals, the amount limit, negative values and adding different currencies
- [ ] 4.2 Add the tables for accounts, categories, tags, transactions, lines, line tags and transfers with their constraints, and verify with tests that the database rejects a wrong sign, an income, expense or refund line without a category, a category on other kinds, and a transfer line without a transfer
- [ ] 4.3 Implement the `ledger` module for writing entries in one database transaction and the consistency check for line totals, category types and transfer sides, and verify with tests that a failed write leaves nothing behind and that the check finds broken data
- [ ] 4.4 Implement the shared version check for changes and deletions, and verify with a test that an outdated version returns 409 and changes nothing

## 5. Accounts, categories and tags API

- [ ] 5.1 Implement creating, listing, changing, archiving and deleting accounts, with balances and opening balances, and verify with tests for each scenario in `specs/accounts/spec.md` on these topics
- [ ] 5.2 Implement value updates for tracking accounts, and verify with tests for a gain, a loss, no change, a past date, deletion and an on-budget account
- [ ] 5.3 Implement income and expense categories, and verify with tests for each scenario in `specs/categories/spec.md`
- [ ] 5.4 Implement maintaining, archiving and deleting tags, and verify with tests for duplicate names, renaming and a tag in use

## 6. Transactions and transfers API

- [ ] 6.1 Implement adding, reading, changing and deleting transactions with lines, categories and tags, and verify with tests for the write scenarios in `specs/transactions/spec.md` and `specs/tags/spec.md`
- [ ] 6.2 Implement adding, reading, changing and deleting transfers, with the rate and category rules, and verify with tests for each scenario in `specs/transfers/spec.md`
- [ ] 6.3 Implement the entry list with filters and cursor paging, and verify with tests for combined filters and paging through many entries on one date without gaps or repeats
- [ ] 6.4 Implement `/summary` with the same filters, and verify with tests for each scenario in `specs/ledger-summary/spec.md`
- [ ] 6.5 Add a randomised test that performs many ledger operations, and verify that the consistency check passes and that no transfer, opening balance or value update changes income or spending

## 7. Web screens

- [ ] 7.1 Build the app layout, navigation, date and amount formatting, and messages for API errors including "reload, this was changed elsewhere", and verify with component tests
- [ ] 7.2 Build the amount field and the helper for the remaining amount, and verify with tests for a comma, a point, spaces, `1.234` and exact remainders
- [ ] 7.3 Build the accounts screen with adding, editing, archiving and value updates, and verify in a browser that balances update after each action
- [ ] 7.4 Build the screens for income categories, expense categories and tags, and verify in a browser adding, renaming, archiving and the message for an item in use
- [ ] 7.5 Build the transaction screen with type, category, tags and split, including creating a category during entry, and verify with component tests that saving is blocked until nothing remains and every line has a category, that only categories of the chosen type are offered, and in a browser that a tagged split is saved and can be edited
- [ ] 7.6 Build the transfer screen with two amounts for exchanges, the rate and the optional category, and verify in a browser for one currency, an exchange and a transfer to a tracking account
- [ ] 7.7 Build the entries screen with filters, totals per currency, loading more, and the name of who added each entry, and verify in a browser that opening either side of a transfer opens the transfer
- [ ] 7.8 Check all screens at 360 pixels wide, and verify there is no horizontal scrolling and that an expense can be added as described in "Quick entry on a phone"

## 8. Backups

- [ ] 8.1 Implement the daily backup, the limit of 30 copies and the backup before migrations, and verify with tests for a start after a long stop, the 31st copy and a failed write
- [ ] 8.2 Add restoring, upgrading, rolling back and copying backups to another machine to `docs/operations.md`, and verify by restoring a backup in a container and comparing balances

## 9. Integration check

- [ ] 9.1 Add a browser test against the built container that logs in, creates EUR and RUB accounts, adds income, a tagged split expense and an exchange, and verify the balances and that the totals contain only the income and the expense
- [ ] 9.2 Replace the container while keeping the data folder, and verify that the data, login and certificate are unchanged
- [ ] 9.3 Open the app from a real phone on the home network, and verify that an expense can be added after accepting or installing the certificate
