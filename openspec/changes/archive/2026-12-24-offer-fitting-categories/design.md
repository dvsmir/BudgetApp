# Design

## Context

The check marks a money-in row with `categoryChoice: "both"`, and a change sends a category with its type. The server derives the type of the row from it: an income category gives income, an expense category gives a refund. There is no way to send a type without a category.

In the web app, `Pickers` in `ImportScreen.tsx` passes `"both"` on to `CategoryPicker`, which then shows both lists, and `NewName` asks for the type of a new category. Nothing else uses `"both"` in the picker. The form for transactions already selects a type with `KindTabs`.

## Goals / Non-Goals

**Goals:**
- Only fitting categories, with refunds still possible on the page.

**Non-Goals:**
- Changing the API. `categoryChoice: "both"` still says that the row can be either type.

## Decisions

### 1. Income and Refund above the category

The editor of a money-in row shows `KindTabs` with Income and Refund, the same control as in the form for transactions.

*Alternative:* offer only income categories, without a choice. Money back from a shop comes from a bank as money in and starts as income when the app has no history for the payee, so a refund could no longer be sorted on the page.

*Alternative:* keep one list and put a "Refund…" entry at its end. An entry that changes the list instead of choosing a category is easy to miss.

### 2. The selected type is state of the editor until a category is chosen

The type shown is, in this order: the type selected in the open editor, the type of the chosen category, and the type of the row. Choosing a category clears the selection, so undoing the change shows the type of the file again. When the row's category is of the other type, the picker shows "Choose…". Tags are shown only while Refund is selected, and only when the row has tags already now.

*Alternative:* clear the category as soon as the type is switched. A look at the other list would then lose the category, and the check cannot store a refund without a category anyway.

### 3. The picker has one type

`CategoryPicker` loses `"both"`, and `NewName` loses its question about the type. The picker gets the type as its key, so a half-typed new name does not move to the other type. The label of a new name is then always "New income category" or "New expense category".

`KindTabs` uses the fixed radio name `kind`. It gets a unique name per instance, so that it never shares a group with other tabs on a page.

## Risks / Trade-offs

- [A refund needs one more click than now] → Refunds are rarer than income, and history and the offer for the same payee sort repeated ones.
- [The user selects Refund and closes the editor, expecting a change] → The table keeps showing the type and category of the row, and the picker shows "Choose…".
