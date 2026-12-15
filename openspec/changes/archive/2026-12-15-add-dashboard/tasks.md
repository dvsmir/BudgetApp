# Tasks

## 1. Calculation in the service

- [x] 1.1 Add `GET /dashboard` with the first and last year, the sums of funds, debts and assets, and the months of a year with income, costs, balance, exchange, opened and funds, and verify with tests for each scenario in "What there is now", "One year at a time", "Month by month", "Income and costs of the year", "Exchange is neither income nor cost" and "Accounts opened during the year"
- [x] 1.2 Add which months have started and which currencies are in use in a year and in a month, and verify with tests for each scenario in "Only currencies in use" and for an entry dated after the current month
- [x] 1.3 Add income and costs by category and account with totals and averages, and verify with tests for each scenario in "Income and costs by category" and "Average per month" that concerns amounts, and that the sums equal the table
- [x] 1.4 Add the dashboard to the randomised test, and verify after every step that the formula in "Amounts add up" holds for each currency and month and that the funds equal the balances of the accounts
- [x] 1.5 Verify with a test that the request answers in less than 200 ms with 50,000 entries over ten years

## 2. Page and table

- [x] 2.1 Add the page at `/` and in the menu with the year and the month in the address, lead old budget addresses to the budget, and verify with component tests for each scenario in "Dashboard is the first page" and for a saved budget month
- [x] 2.2 Show funds, debts and assets with their accounts, and verify with component tests for two currencies, an archived account with money and a debt that is paid off
- [x] 2.3 Show the switch for the year and the table of months with one line per currency, whole rubles, the column for opened accounts and the note about costs, and verify with component tests for a year with and without dollars, a month that has not started and each scenario in "Amounts on the dashboard"

## 3. Graphs

- [x] 3.1 Draw the funds of each currency with a common marker, and verify with component tests for a scale with negative funds, a year that ends in August and a year with one month
- [x] 3.2 Let the pointer, the keyboard and the chosen month move the marker, and verify in a browser for each scenario in "Graph of the funds"

## 4. Lists by category

- [x] 4.1 Show income and costs by category with bars, totals and averages, and verify with component tests for the order, for a refund that is larger than the expenses and for a transfer without a category
- [x] 4.2 Let the user choose a month in the list of months and in the table, and verify with component tests for each scenario in "Look at one month"

## 5. Integration check

- [x] 5.1 Add a browser test against the built container that enters income, expenses, a refund, a mortgage payment, an exchange to rubles and a dollar trip over the end of a year, and verify every amount on the dashboard against the specs
- [x] 5.2 Check the page at 360, 1024 and 1440 pixels with long names, large amounts and three currencies, look at the pictures, and verify each scenario in "Dashboard on a phone"
- [x] 5.3 Compare the dashboard with the household's own data on a real computer and verify that the funds equal the accounts and that a month the household knows is right
- [x] 5.4 Describe in `docs/development.md` how the columns of the dashboard are calculated, and verify that every kind of line in the database is in the description

## Workflow follow-up

- Start after `restyle-and-navigation` is implemented, and archive this change after it.
