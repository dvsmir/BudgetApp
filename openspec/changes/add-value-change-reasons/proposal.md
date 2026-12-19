# Proposal

## Why

Tracking accounts change by more than transfers. A savings account earns interest, a brokerage pays dividends and charges fees, the bank deducts the costs of its services, and a loan adds interest. Today the only way to record these is a value update. It has no reason and no note, and it can only be entered by stating the new value. So the app cannot say how much interest the savings earned this year, what the broker cost, or how much of a brokerage's growth is money put in and how much is what it earned. MT940 statements of tracking accounts cannot be imported at all, because their interest and costs are errors. A stock account, which changes in value every month and also has dividends and fees, needs all of this.

The model stays as it is: these changes are value updates, which never count as income, costs or money to budget. Only money that moves into or out of an on-budget account counts, so nothing is counted twice. What they add is a view of their own on the dashboard.

## What Changes

- Every value update gets a **reason**: interest, dividend, costs or market change. It also gets an optional payee and an optional note. Existing value updates become market changes.
- A value update can be entered in two ways: by stating the new value, which records the difference, as today, or by entering the change itself, such as +12.34 interest. Each way has a reason. Stating a value starts as a market change.
- The reason, payee and note of a value update can be changed later. Changing the amount or the date still means deleting it and adding it again.
- The dashboard gets a section **Investments and interest** for the viewed year. Per currency, it has a row for each tracking account with Start, In/out (transfers), Interest, Dividends, Costs, Market change, End and Result, and a total. Each row adds up: End = Start + In/out + Result, and End is the account's balance at the end of the year. Debts such as a mortgage are in the same table, with their interest below zero.
- The page of a tracking account lists its value updates with their reasons, where each can be changed or deleted.
- **CSV import** gets the types `interest`, `dividend`, `costs` and `change`, for amounts that change a tracking account, with an optional payee and note. Value rows may have a note. Change rows can be possible duplicates, like transactions.
- **MT940 import**: in a statement of a tracking account, an entry that is not a transfer becomes interest for money in or costs for money out. When the app has a value update with the same payee, that update's reason is used instead.
- On the Import page, the reason of these rows can be changed, as categories can.
- `docs/import.md` describes the new types and how MT940 treats tracking accounts.

### Out of scope

- Counting interest, dividends or costs as income or costs on the dashboard, or in the budget.
- Showing value updates and their reasons anywhere but the dashboard and the account page, such as a filter on the Transactions page.
- A percentage of return. With money put in and taken out during the year, a simple percentage would mislead.
- Holdings of single stocks, their prices, numbers of shares or currency per stock. A stock account is one tracking account in one currency.
- Reasons that the user defines, or categories for value updates.
- Changing the amount or the date of a value update in place.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `accounts`: "Update the value of a tracking account" changes to add a reason, a payee, a note and entering the change itself. New requirements cover changing a value update and the list of value updates on the account page.
- `dashboard`: New requirements for the section Investments and interest, its columns and how they add up, and that value updates stay outside the cash flow. "Dashboard on a phone" changes so that the new table may scroll sideways too.
- `transaction-import`: "Type of a row", "Value update in a file" and "Skip or include duplicates" change for the new types. New requirements cover change rows, their duplicates and the reason on the Import page.
- `mt940-import`: New requirements for entries in statements of tracking accounts.

This change builds on `add-mt940-import` and `edit-import-categories`. It is applied and archived after both, so that `mt940-import` and the editing on the Import page already exist.

## Impact

- **Data**: A migration adds a reason to the lines of value updates and sets it to market change for the existing ones. Payee and note already exist on entries.
- **API**: `POST /accounts/{id}/value-updates` takes either `value` or `change`, with `reason`, `payee` and `note`. A new `PATCH /accounts/{id}/value-updates/{entryId}` changes reason, payee and note. A new `GET /accounts/{id}/value-updates` lists them. The dashboard's answer gets the rows of the new section, calculated by the service.
- **Service**: The ledger's value updates, the dashboard, the import's CSV types and duplicates, and MT940's tracking statements.
- **Web app**: The value form and the list of value updates on the account page, the new section of the dashboard, and the reason on the Import page.
- **Budget and cash flow**: No change. Value updates stay outside income, costs, funds and the budget. A credit card is an on-budget account, and paying it off is a transfer between on-budget accounts, so it needs nothing from this change.
- **Documentation**: `docs/import.md`.
