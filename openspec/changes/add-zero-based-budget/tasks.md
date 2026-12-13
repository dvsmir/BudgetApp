# Tasks

## 1. Foundation

- [ ] 1.1 Let the browser tests use the image `budgetapp:test`, update `docs/development.md`, and verify that the documented commands run and leave the image `budgetapp` unchanged
- [ ] 1.2 Add the tables and columns for assignments, settings and groups, and verify with tests that the database rejects a zero amount, a wrong month and a group on an income category, and that categories of a v1 database end up in alphabetical order
- [ ] 1.3 Add a `Month` type with the previous and next month, and verify with tests for January, December and invalid text

## 2. Category groups and order

- [ ] 2.1 Implement adding, renaming, ordering and deleting groups in the API, and verify with tests for a duplicate name, an outdated version and a deleted group whose categories are kept
- [ ] 2.2 Add group and position to categories in the API and return them in that order, and verify with tests for each scenario in "Group expense categories" and "Order of expense categories"
- [ ] 2.3 Add groups, the choice of group and the up and down buttons to the categories screen, and show groups and order wherever an expense category is chosen, and verify in a browser that the order is the same on both screens and works with the keyboard

## 3. Budget calculation

- [ ] 3.1 Implement choosing and changing the first month, and verify with tests for each scenario in "Choose when budgeting starts" and for an outdated value
- [ ] 3.2 Implement `GET /budget` with assigned, spending, moved and available amounts, and verify with tests for each scenario in "Available money of a category", "Transfers with a category" and "Archived categories in the budget"
- [ ] 3.3 Add Ready to Assign, the amount assigned in later months and the overspent amount, and verify with tests for each scenario in "Ready to Assign", "Assign money to future months", "Assigning more than there is" and "Overspent categories"
- [ ] 3.4 Verify with a test that `GET /budget` answers in less than 200 ms with 50,000 entries over ten years

## 4. Changing the budget

- [ ] 4.1 Implement setting an assignment, and verify with tests for each scenario in "Assign money to categories" and "Protect newer assignments"
- [ ] 4.2 Implement moving money, and verify with tests for each scenario in "Move money", for the same source and target, and that a refused move changes nothing
- [ ] 4.3 Implement copying the previous month, and verify with tests for existing, negative and archived assignments, for the first month and for an outdated total
- [ ] 4.4 Refuse archiving a category with money left and deleting one with assignments, and verify with tests for each scenario in `specs/categories/spec.md` on these topics
- [ ] 4.5 Add assignments, moves and copies to the randomised test and to the consistency check, and verify after every step that Ready to Assign equals money without a category minus everything assigned, calculated separately in the test

## 5. Entries behind an amount

- [ ] 5.1 Add the currency filter and find transfers by category, and verify with tests for each scenario in `specs/transactions/spec.md` and that v1 filter results without transfers do not change
- [ ] 5.2 Verify with a test that the entries found by category, currency and month add up to the activity shown in the budget
- [ ] 5.3 Add the currency to the filters on the entries screen, and verify in a browser that list and totals follow it

## 6. Budget screens

- [ ] 6.1 Move entries to `/entries`, make the budget the first screen and change the navigation for phones and wide screens, and verify with the existing browser tests and at 360 pixels
- [ ] 6.2 Build choosing the first month, and verify in a browser for a household that already has entries
- [ ] 6.3 Build the budget screen with months, currencies, groups, totals, hiding unused categories and links to entries, and verify with component tests for a negative amount in another currency and for an overspent category, and in a browser that the choice to hide is remembered
- [ ] 6.4 Build editing an assigned amount, and verify with component tests for a comma, a negative amount and a conflict that offers to reload
- [ ] 6.5 Build moving money and covering an overspent category, and verify in a browser that both categories and Ready to Assign are right afterwards
- [ ] 6.6 Build copying the previous month with the total shown first, and verify in a browser that existing assignments are kept
- [ ] 6.7 Show the available amount next to the category of an expense, and verify with component tests for each scenario in "Show what is left when entering an expense", for a split and for a date before the first budget month
- [ ] 6.8 Check all new and changed screens at 360 pixels with long names and large amounts, and in light and dark colors, and verify that nothing scrolls sideways

## 7. Integration check

- [ ] 7.1 Add a browser test against the built container that starts a budget, assigns income, spends after checking what is available, overspends, covers, exchanges savings to RUB and continues in the next month, and verify every amount against the specs
- [ ] 7.2 Create data with the v1 image, upgrade it with the steps in `docs/operations.md` and go back again, and verify that balances and totals are the same at each step
- [ ] 7.3 Start the budget on a real phone with the household's own data, and verify that assigning money and covering a category work
