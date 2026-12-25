# Tasks

## 1. Plans in the service

- [x] 1.1 Add the migration with `planned_income` and `planned_savings`, and verify with constraint tests that wrong months, currencies, amounts, category types and account types are rejected
- [x] 1.2 Add the requests that set planned income and savings, and verify with API tests for "Plan income", "Plan savings" and "Protect newer assignments"
- [x] 1.3 Count plans as use of a category or an account when deleting, changing the currency or type, undoing an import and changing the first budget month. Verify with API tests for the scenarios in the specs of categories and accounts and "Start later while something is planned"

## 2. What is left to assign

- [x] 2.1 Calculate expected income, savings still to move, Left to Assign, Ready to Assign and what waits as pure functions, and verify with unit tests for each example in "Income still expected", "Savings still to move", "Left to Assign", "Reserve money for later months", "Ready to Assign with plans" and "Assign money to future months"
- [x] 2.2 Return them in `GET /budget` with the current month of the device, and use them when moving money. Verify with API tests for the same requirements, "Assigning more than there is" and "Move money"
- [x] 2.3 Copy plans with the previous month, and verify with API tests for "Copy the previous month"
- [x] 2.4 Extend the randomised test: without plans, all amounts equal the old formula, and with plans, balances, the dashboard, Trends and the available money of categories do not change. Verify that it and the test with 50,000 entries pass, below 200 ms
- [x] 2.5 Generate the API description and the types of the web app, describe the calculation in `docs/development.md`, and verify that the test of the API description passes

## 3. Averages

- [x] 3.1 Share the first counted month with the dashboard, and return the averages of expense categories, income categories and savings accounts. Verify with API tests for "Average as a hint" and "What an average is made of", and that the dashboard tests pass unchanged

## 4. Budget page

- [x] 4.1 Add the sections of income and savings with their totals, links to entries and forms on a phone, and verify with component tests for "Income and savings in the budget" and "Which plan rows are listed"
- [x] 4.2 Let planned amounts be typed in the table, with one order for Enter through all sections. Verify with component tests for "Type assigned amounts in the table", and that the existing tests of assigning pass
- [x] 4.3 Show Left to Assign and what waits in the summary and when moving money, and the three totals before copying. Verify with component tests, and that a budget without plans looks as before
- [x] 4.4 Add the average at the fields and in the forms, and verify with component tests for "Use the average", with Enter and Escape after it
- [x] 4.5 Add the reminder with its link to a filled-in transfer, and verify with component tests for "Reminder to move savings"
- [x] 4.6 Arrange the page for all widths, describe it in `docs/style.md`, and verify that its texts pass `web/src/style.test.ts`
- [x] 4.7 Write `docs/budget.md` with one example from planned income to a finished month, link it in `README.md`, and update `docs/configuration.md`. Verify that the names match the page

## 5. Integration check

- [x] 5.1 Add a browser test against the built container: plan next month's salary, assign it, plan savings, follow the reminder, copy a month and use an average, and compare every amount with values calculated by hand. Check that nothing scrolls sideways at 360, 1024 and 1920 pixels, and look at screenshots of all three widths
