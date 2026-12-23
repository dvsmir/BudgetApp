# Tasks

## 1. Import page

- [ ] 1.1 Give `CategoryPicker` in `web/src/pickers.tsx` one type instead of `"both"`, remove the question about the type from `NewName`, give `KindTabs` a unique radio name, and show Income and Refund above the category of a money-in row in `web/src/screens/ImportScreen.tsx` as in design decisions 1 to 3; verify that `npm run check` passes
- [ ] 1.2 Update the component tests in `pickers.test.tsx` and `ImportEdit.test.tsx` that choose an expense category for money in, and add one for each scenario in "Income or refund for money in"; verify that `npm test` passes
- [ ] 1.3 Describe the choice in "Changing categories on the Import page" of `docs/import.md`, and verify that each sentence is covered by a scenario of this change

## 2. Integration check

- [ ] 2.1 Select Refund for the row of money back in `web/e2e/sorting.spec.ts` and use the label "New income category" in `web/e2e/mt940.spec.ts`; build the image `budgetapp:test` and verify that `npm run e2e` passes, and that the editor of a money-in row fits at 1440, 1024 and 360 pixels
