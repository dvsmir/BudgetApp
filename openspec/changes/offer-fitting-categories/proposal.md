# Proposal

## Why

On the Import page, a row of money in offers every category: the income categories first, and then all expense categories, because money in can also be a refund. Most money in is income, so the user looks through a long list where only a few names fit, and a wrong choice silently turns income into a refund.

The change serves the question of costs: income and refunds are easier to keep apart. It changes no calculation.

## What Changes

- The editor of a money-in row has a choice between **Income** and **Refund** above the category. It starts with the type of the row.
- With Income, only income categories are offered. With Refund, only expense categories are offered, in their groups.
- Switching the type changes only what is offered. The row changes when a category is chosen, as now.
- A new category typed for the row gets the type that is selected, so the separate question "Type of the new category" goes away.
- `docs/import.md` describes the choice.

### Out of scope

- Money out and transfers, which already offer only expense categories.
- The form for transactions, which already offers only the categories of the selected type.
- The category filter of the Transactions page, which searches in all types on purpose.
- Learning, keywords and the offer for the same payee.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transaction-import`: money in offers the categories of one type, income or refund, instead of both at once.

## Impact

- Web app: the category picker in `web/src/pickers.tsx` and the editor of a row in `web/src/screens/ImportScreen.tsx`.
- Component tests of the picker and the Import page, and the browser tests `sorting.spec.ts` and `mt940.spec.ts`.
- `docs/import.md`: the section "Changing categories on the Import page".
- No change to the server, the API or the database.
