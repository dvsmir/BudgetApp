# Proposal

## Why

The ledger shows what the household has and what it spent, but not what the remaining money is for. With zero-based budgeting, every euro, dollar and ruble gets a job before it is spent, so both of us can see whether there is money for something. The ledger already records what this needs, including the category of an exchange.

## What Changes

- Add a monthly budget: assign money to expense categories, and see what each category received, used and still has available.
- Add **Ready to Assign** for each currency: the money in on-budget accounts that has no job yet. EUR, USD and RUB are separate pools, and nothing is converted between them.
- Carry available money to the next month. An overspent category keeps its minus until someone covers it. Nothing changes by itself at the end of a month.
- Allow assigning money to future months. It leaves Ready to Assign immediately.
- Let the user choose the month in which budgeting starts. Earlier spending does not count against categories.
- Add moving money between categories, and to or from Ready to Assign, including covering an overspent category.
- Add copying the assignments of the previous month.
- Show how much a category still has available while an expense is entered.
- Add groups for expense categories and an order chosen by the user, used wherever these categories are listed.
- Prevent archiving a category that still has budgeted money or is overspent.
- Show categorised transfers when entries are filtered by category, and add a currency filter, so that the entries behind a budget amount can be opened.
- Make the budget the first screen, with room for it in the navigation on a phone.

### Out of scope

- Savings targets, such as "1,200 by June", and automatic assignment rules.
- Converting amounts to one currency, exchange rates and net worth.
- A history of who changed an assignment.
- Importing data.

## Capabilities

### New Capabilities

- `budget`: Planning the household's money by month: assignments, available amounts, Ready to Assign, rollover and overspending, and moving money between categories, separately for each currency.

### Modified Capabilities

- `categories`: Expense categories get groups and an order. Archiving requires that no budgeted money is left, and deleting requires that no assignment uses the category.
- `transactions`: The category filter also finds transfers that moved that category's money, and entries can be filtered by currency.

## Impact

- **Data**: New tables for assignments, category groups and the start month, and new columns for group and order on categories. Existing entries do not change. The service makes a backup before this migration, as for every upgrade.
- **API**: New paths under `/api/v1` for the budget and category groups. Categories get new fields, and the entry list and totals get a currency filter. Existing requests keep working.
- **Web app**: A new budget screen, changes to the categories, entries and transaction screens, and new navigation. The entries screen moves to its own address, `/entries`.
- **Going back**: The v1 image does not start with the upgraded database. Returning to v1 means restoring the backup, as described in `docs/operations.md`.
- **Dependencies**: None added.
