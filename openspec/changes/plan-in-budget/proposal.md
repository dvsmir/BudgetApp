# Proposal

## Why

The budget can only assign money that is already there. The household knows its salary of next month and what it wants to put into savings, but the app has no place for either, so a coming month cannot be prepared, and a forgotten transfer to savings is not noticed. When assigning, the user also has to look up elsewhere what a category usually needs.

The change serves the question of cash flow: what will be left of a month's income after costs and savings? Plans are not money. They change no balance, wealth, income, costs or repayments.

## What Changes

- **Planned income**: the budget gets a section with the income categories. Each has a planned amount for the month and what was received. Planned income can be assigned before it arrives.
- **Planned savings**: a section with the savings accounts. Each has a planned amount for the month and what was moved there. Until the transfer is made, the row says how much is still to move and leads to a transfer that is already filled in.
- **Left to Assign**: what a month still has to assign when its plans come true. Ready to Assign keeps showing only money that is really there.
- **Average as a hint**: income, categories and savings accounts show their average of the last 12 complete months while the user types an amount. Choosing it fills in the field.
- **Copy the previous month** also copies planned income and savings.
- Money assigned to a later month first uses the income planned for that month, and takes only the rest from the money there is now. In a currency without plans, all amounts stay as they are today.

### Out of scope

- A target amount or date for savings, such as 2800.00 for July. The user plans the monthly amount.
- Projections, graphs and warnings for coming months.
- Messages outside the Budget page, such as on the dashboard or as notifications.
- Plans that repeat by themselves. The user copies the previous month.
- Planned repayments and other transfers with a category. They get money from their category, as today.
- Plans in the configuration file.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `budget`: planned income and savings, Left to Assign, averages as a hint, and how assignments to later months, moving, copying, the first month and protection against newer changes treat plans.
- `categories`: a category with planned income cannot be deleted.
- `accounts`: an account with planned savings cannot be deleted, and its currency and type are fixed.

## Impact

- Server: `budget.rs`, a new migration with two tables, the checks before deleting categories and accounts, and the undo of an import. `GET /budget` and moving money also need the current month of the device.
- Web app: the Budget page and its fields, and a transfer form that can start with an account and an amount.
- Docs: `README.md`, `docs/development.md`, `docs/style.md`, `docs/configuration.md`, a new `docs/budget.md`, and `api/openapi.json`.
- Existing data: nothing to enter or convert.
