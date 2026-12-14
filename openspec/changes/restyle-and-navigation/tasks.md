# Tasks

## 1. Style

- [x] 1.1 Add the fonts with Latin, extended Latin and Cyrillic letters and preload the Latin files, and verify in a browser without internet access that "Карта ₽1,000.00" is shown in `Site Sans` and `Site Mono` and that no request goes to another host
- [x] 1.2 Replace the colors, sizes and basic components in `styles.css` with the shared style, set the dark color scheme, the theme color and the icon, and verify in a browser that prefers light colors that all pages, date fields and lists of options are dark
- [x] 1.3 Write `docs/style.md` with the source of the values and the differences, and verify with a test that every text color has a contrast of at least 4.5 to 1 with each background it is used on

## 2. Menu and addresses

- [x] 2.1 Change to a router that can block leaving, move the budget to `/budget` and the list to `/transactions`, redirect `/` and `/entries` with their filter, and verify with component tests for a saved budget month and for filtered entries
- [x] 2.2 Build the menu at the top with the settings menu, remove the bar at the bottom and the page "More", and verify each scenario in "Settings menu" with component tests or, for closing and the keyboard, in a browser, and in a browser that everything fits on one line at 360 pixels
- [x] 2.3 Rename "Entries" to "Transactions" in all texts of the web app, and verify that the old name is not found in `web/src`

## 3. Search and filters in the service

- [x] 3.1 Add the filter by type to the list and the totals, and verify with tests for each scenario in "Filter by type" and for a type together with a category on different lines of one transaction
- [x] 3.2 Add the text search to the list and the totals, and verify with tests for each scenario in "Find by text" and "Filtered totals", for every field that is searched, and for text that is too long
- [x] 3.3 Verify with a test that a search answers in less than 200 ms with 50,000 entries over ten years

## 4. Transactions page

- [x] 4.1 Show the list and a form in one page, beside each other from 1024 pixels and one at a time below, and verify in a browser for each scenario in "Computer and phone" that the list keeps its place and its filter
- [x] 4.2 Build the rows with columns for wide screens, and verify in a browser for a receipt with three lines, a transfer, an opening balance, a note and the name of the person who added it
- [x] 4.3 Add the search field, the buttons for the type and the Add button, and verify with component tests that the address has the filter and in a browser that the list and the totals follow it
- [x] 4.4 Add "Save and add another" and "Save and close", and verify with component tests for each scenario in "Add several in a row"
- [x] 4.5 Take amount, date, account and note along when the type changes between transfer and the others, and verify with a component test in both directions
- [x] 4.6 Ask before typed text is dropped, and verify with component tests for each scenario in "Keep typed text", for the back button, and that saving and deleting do not ask

## 5. Budget on a computer

- [x] 5.1 Let the user type assigned amounts in the table, and verify with component tests for each scenario in "Type assigned amounts in the table"
- [x] 5.2 Show a category beside the table with its amounts, entries and moving money, and verify in a browser for each scenario in "Category beside the table"

## 6. Integration check

- [x] 6.1 Change the existing browser tests to the new menu and addresses without removing a check of an amount, and verify that all pass against the built container
- [x] 6.2 Check every page at 360, 1024 and 1440 pixels with long names and large amounts, look at the pictures, and verify that no page scrolls sideways
- [x] 6.3 Replace the previous image with the new one and go back again with the same data, and verify that balances and totals are the same at each step
- [ ] 6.4 Try the app on a real computer and a real phone with the household's own data, and verify that adding three transactions in a row and finding one of them by text work

## Workflow follow-up

- Archive this change before `add-dashboard` is archived.
