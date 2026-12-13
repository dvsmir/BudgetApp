# Proposal

## Why

Our household keeps money in several bank accounts and assets in EUR, USD and RUB, and there is no single place that shows it. Before we can budget with the zero-based method, we need a reliable ledger: every movement entered by hand, with the right type, so that moving or converting our own money is never mistaken for income or spending.

## What Changes

- Add a self-hosted web app that runs as a single container, is reached over HTTPS on the local network, and works in a browser on a computer or a phone.
- Add login for household members. Users are created with a command in the container. There is no sign-up page. All users see and edit the same data.
- Add accounts in EUR, USD or RUB. Each account is either on-budget (everyday money) or tracking (assets and loans).
- Add categories that say where money came from and what it was spent on. Income and expense categories are separate lists, maintained in the same way. Every income, expense and refund has a category.
- Add tags that attribute spending to projects, independently of category and type.
- Add manual entry of income, expenses and refunds. One transaction can be split into several lines, each with its own type, category and tags.
- Add transfers between accounts, including currency exchanges, recorded as one operation with two sides. They never count as income or spending.
- Add opening balances and asset value updates, which never count as income or spending either.
- Add income and spending totals per currency for a period, account, category or tag.
- Add automatic daily backups of the database.

### Out of scope

- Monthly assignments, Ready to Assign, rollover and overspending. These are the next change. This change already records the data they need, such as the category of an exchange.
- Importing data: CSV files, bank connections, matching bank rows to entries, and linking two existing entries as a transfer.
- Converting amounts to a common currency, exchange rates from outside sources, and net worth reports.
- A native mobile app, offline use, and access from outside the local network.
- Splitting one transaction into lines of different types on screen. The data model and API support it.

## Capabilities

### New Capabilities

- `user-auth`: Who can use the app: creating users, logging in and out, and protecting household data.
- `accounts`: Bank accounts, cash and assets in different currencies, with opening balances, current balances and asset value updates.
- `categories`: The lists of income and expense categories and how they are maintained.
- `tags`: Labels that attribute spending to projects without affecting type, category or balances.
- `transactions`: Income, expenses and refunds with one or more lines, including entry, editing, listing and filtering.
- `transfers`: Moving money between accounts, including currency exchange, without counting it as income or spending.
- `ledger-summary`: Income and spending totals per currency for a chosen part of the ledger.
- `service-hosting`: Running the app as one container: HTTPS, persistent data and backups.

### Modified Capabilities

None. The project has no existing specs.

## Impact

- **Code**: The repository has no application code yet. This change adds a Rust server, a React web client and a container build.
- **API**: Adds a REST API under `/api/v1`. The future mobile app is expected to use the same API.
- **Data**: Adds a SQLite database, TLS certificate files and backups, all in one mounted data folder.
- **Dependencies**: Node is needed only to build the web client, not to run the app.
- **Operations**: Someone in the household has to run the container, create the users, and accept or install the certificate on each device.
