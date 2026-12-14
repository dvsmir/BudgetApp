# Proposal

## Why

The app is used mostly on a computer, but its screens are stretched phone screens: one narrow column, a separate page for every form, and setup pages next to daily ones. It also looks different from the household's other sites. This change makes daily work comfortable on a computer and prepares the place for the dashboard, which is planned separately in `add-dashboard`.

## What Changes

- Use the style of ai-map and dsmirnov.dev: one dark theme, the same colors, and the same two fonts, also for Russian names and the ruble sign. **BREAKING**: the light theme is removed.
- Replace the navigation with one menu at the top, the same on every device: the daily pages, and a **Settings** menu with accounts, categories, tags and logging out. The bar at the bottom of a phone and the page "More" are removed.
- Rename **Entries** to **Transactions**. Old addresses keep working.
- Move the **Add** button from the menu to the Transactions page. On a computer, the form opens beside the list.
- Show transactions as a table on a computer, with date, shop or person, category and tags, account and amount.
- Let a user add several transactions in a row without opening the form again. Date, type and account stay.
- Ask before text that was typed in a form is dropped.
- Add a text search and a filter by type to the transactions.
- On a computer, let the user type assigned amounts directly in the budget table and go to the next category with the keyboard. Details of a category and moving money open beside the table.

### Out of scope

- The dashboard. Until it exists, the app opens on the budget, as now.
- Changes to how money is calculated.
- Importing data and a native mobile app.

## Capabilities

### New Capabilities

- `web-app`: What all pages of the web app have in common: the menu, the settings, the look, and how they adapt to a computer and a phone.

### Modified Capabilities

- `transactions`: The list becomes the Transactions page with the Add button. Adds adding several in a row, protection of typed text, a text search and a filter by type.
- `ledger-summary`: Says what totals count when the text search is used.
- `budget`: On a computer, assigned amounts are typed in the table, and a category opens beside it.

## Impact

- **Data**: No change. There is no migration, and going back to the previous version needs no restored backup.
- **API**: The entry list and the totals get two optional filters, `text` and `type`. Existing requests keep working.
- **Web app**: New styles for all screens, a new menu, and changes to the transactions, transfer and budget screens. Browser tests that use the old navigation and addresses change.
- **Dependencies**: Two font packages in the web app, which are the ones the other two sites use. In the service, a feature of the database library that is already in use, and the `regex` library it needs.
