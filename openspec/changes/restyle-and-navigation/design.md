# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- One stylesheet, `web/src/styles.css`, with color variables in pairs for light and dark, system fonts and a maximum width of 60rem. The only change for wide screens is the position of the menu.
- Every form is its own page. Saving goes back to `/entries`. The filter of the list is part of the address.
- The budget is at `/`. A small form opens below a category.
- `docs/style.md` in the ai-map project describes the shared style. ai-map and dsmirnov.dev both implement it.
- The filters of the list and of the totals share one type, `Filter` in `server/src/entries.rs`, so a new filter applies to both.
- SQLite ignores letter case only for English letters.

The agreed mockup is at https://claude.ai/artifact/JNoUFKZayqpCSTtDvJAoJP (private). It shows arrangement and style. Where it differs from the specs, the specs apply.

## Goals / Non-Goals

**Goals:**

- One set of components for computer and phone. The arrangement changes with the width, not the behavior.
- Leave `/` free for the dashboard.

**Non-Goals:**

- A shared style package for the three sites. They have different builds, and the style is a page of rules and 20 variables.
- A choice of themes.
- A component library or a CSS framework.

## Decisions

### 1. Copy the shared style and note the differences

The variables, font sizes and components are taken from `docs/style.md` of ai-map. `docs/style.md` in this project says where they come from and lists only what is different here:

- Text in form fields is 16px on narrow screens, because an iPhone zooms in on smaller text.
- The fonts also include the Cyrillic and extended Latin letters. The ruble sign is in the extended Latin part.
- `#e76624` stands for costs and `#338ced` for income in charts. The accent `#7dd3fc` marks links, focus, the current page and what is chosen.
- Errors and overspending use `#eb6263`, always with a word.

JetBrains Mono 400 and 500 and Inter come from the `@fontsource` packages, are built into the app, and are named `Site Mono` and `Site Sans` as on the other sites. Each has a `unicode-range`, so a browser loads the Cyrillic files only when they are needed. The Latin files are preloaded.

*Alternative:* keep the light theme too. Rejected because the other sites have none, and every screen and chart would have to be designed and checked twice.

### 2. Menu at the top everywhere

The menu is one line: the brand, the daily pages, and "settings" at the right. On narrow screens the brand is hidden so that four words fit in 360 pixels, which includes the dashboard that comes later. The bar at the bottom is removed.

The settings menu is a button with a list of links below it. It closes on Escape, on a choice and on a click elsewhere. The `popover` attribute does this without code for clicks elsewhere and Escape. The browser of the component tests does not have it, so the browser tests check closing and the keyboard.

Logging out is a page of its own, `/logout`, which logs out and leads to `/`. This way it asks like every other page when a form has typed text.

*Alternative:* keep the bar at the bottom of a phone. Rejected because it has to hold different things than the top menu, and the Add button, its main reason, moves to the Transactions page.
*Cost:* adding an expense from another page takes one more tap.

### 3. Addresses

| Address | Page |
|---|---|
| `/budget` | Budget. `/` leads here until the dashboard exists |
| `/transactions` | List |
| `/transactions/new`, `/transactions/{id}`, `/transfers/new`, `/transfers/{id}` | List with a form |
| `/entries` | Leads to `/transactions` |
| `/accounts`, `/categories`, `/tags` | Unchanged |

A redirect keeps everything after the question mark, so saved links to a month of the budget or to filtered entries work.

### 4. The list stays while a form is open

The list and the four form addresses share one parent route. The parent shows the list, and the form is its child. Opening another form does not load the list again and does not move it. CSS decides whether both are visible (from 1024 pixels) or only the form. Links to forms keep the filter in the address, so closing a form returns to the same list.

*Alternative:* a dialog above the list. Rejected because it covers the entries one wants to compare with.

### 5. One form for one or many transactions

A new form has two buttons: "Save and add another", which Enter uses, and "Save and close". After the first one the form is created again with the type, the account and the date of the saved transaction, and the amount has the focus. A line with `role="status"` confirms the saved amount. A form for an existing transaction has only "Save", which closes it.

Changing the type to transfer and back takes the amount, date, account and note along. Today they are lost. The fields that the other form does not have, such as the shop, travel with it unseen and are back when the type changes back.

### 6. Ask before typed text is dropped

A form compares its fields with their first values. While they differ, leaving it is blocked by the router until the user chooses "Keep" or "Discard" in the form. Closing the browser tab shows the browser's own question.

The router can block only when it is created with `createBrowserRouter`, so `main.tsx` changes to that, with the same routes. Filters change only the part after the question mark and are not blocked.

### 7. Text search in the database query

`Filter` gets `text` and `type`.

- `type` is a condition on the line, next to category and tag. `transfer` matches lines of that kind.
- `text` is a condition on the entry: shop, the note of the entry, the notes of its lines, the note of its transfer, or the name of the account, the other account, a category or a tag.

The comparison uses the `REGEXP` function that sqlx can register (feature `regexp`). It uses the Rust library `regex`, which ignores letter case in all languages. The text is escaped with `regex::escape`, so it is always searched literally. Text shorter than one character after trimming is no filter, and more than 100 characters are rejected.

The web app sends the text 250 ms after the last key and keeps it in the address like the other filters.

*Alternative:* store lower-case copies of shop and notes. Rejected because it needs a migration and a second place that must always be right.
*Alternative:* search in the browser. Rejected because only a part of the list is loaded.

A search reads all entries that match the other filters. A household adds a few thousand a year, so this stays fast without an index. A test checks it with 50,000.

### 8. Budget on a computer

From 1024 pixels, the assigned amount is a text field in the row, and the category opens in the same panel layout as a transaction. Below that width, the existing forms below the row are used. Both use the same functions for saving, and both send the expected old amount, so conflicts are found as now. Up to 1280 pixels, the open category takes the place of the column "From" of the month before, which it shows itself.

The width is read once with `matchMedia` and followed when it changes, because a field and a button are different elements and CSS alone cannot swap them without having both in the page.

## Risks / Trade-offs

- [All screens change at once, so something may break unnoticed] → The existing component and browser tests keep checking behavior. Pictures of every screen at 360, 1024 and 1440 pixels are looked at before the change is finished.
- [One more tap for an expense on a phone] → Accepted because of the request to have Add on the Transactions page. A phone can save `/transactions/new` as a bookmark on the home screen.
- [Enter adds and keeps the form open, also on a phone] → The confirmation says what was saved, and "Save and close" is next to it.
- [A pattern in the search text could slow the service] → The text is escaped, and the library has no patterns with unlimited run time.
- [The style of the other sites changes later] → `docs/style.md` says where the values come from. Nothing updates them automatically.

## Migration Plan

Build the new image and replace the container, as described in `docs/operations.md`. There is no database migration. To go back, start the previous image with the same data.
