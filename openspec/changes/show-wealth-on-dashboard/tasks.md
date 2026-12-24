# Tasks

## 1. Wealth in the service

- [x] 1.1 Read all accounts with one query by account, period, kind and reason, add `wealth` with its months, reasons and accounts to the answer, and verify with API tests for each scenario in "Why wealth changed", "Reasons of a change of wealth", "Wealth adds up", "Wealth by account" and "Wealth by account adds up"
- [x] 1.2 Add wealth and its change in the current month and year to `now`, and verify with API tests for each scenario in "Wealth now"
- [x] 1.3 Count a month as started from the latest entry of any account, keep the rule of the averages, and verify with API tests for "Value stated ahead" and that a value stated ahead does not change an average
- [x] 1.4 Extend the randomised test: for each month and year, start plus all reasons is the end, the accounts add up to the wealth, and the last end equals the balances of all accounts. Verify that it passes, and that the test with 50,000 entries stays below 200 ms
- [x] 1.5 Describe wealth, its reasons and the changed rule for started months in "How the dashboard is calculated" of `docs/development.md`, and verify that its table names every kind of line that the database allows

## 2. Cash flow of a month in the service

- [x] 2.1 Add the movements of each month, and verify with API tests for each scenario in "Cash flow of a month" and "Borrowed money in the cash flow", and in the randomised test that they add up to the transfers of the month
- [x] 2.2 Add the interest within repayments, and verify with API tests for each scenario in "Interest within repayments" and for a payment to a loan in another currency
- [x] 2.3 Generate the API description, describe the movements in `docs/development.md`, and verify that the test of the API description passes

## 3. Now and the year in the web app

- [x] 3.1 Show wealth as the fourth part of now, name the funds "Available", and verify with component tests for "What there is now" and "Wealth now"
- [x] 3.2 Replace the graph of the funds with the graphs of wealth, balance and available money, with one marker and one control for the keyboard, and verify with component tests for each scenario in "Graphs of the year"
- [x] 3.3 Show why wealth changed and the table by account for the year in place of "Investments and interest", rename the column Balance to "Left" with a new text below the table, and verify with component tests, also for a year with only tracking accounts and for one without them
- [x] 3.4 Show the lists of the year in the order income, costs, repayments, with the color for repayments, describe it in `docs/style.md`, and verify with component tests and the test of the styles

## 4. The month in the web app

- [x] 4.1 Add the section of the month with its default month, the address, and choosing in the table and in the list of months, and verify with component tests for each scenario in "Look at one month" and "The month shown at first", and for going back to a chosen month
- [x] 4.2 Show why wealth changed, the table by account, the cash flow and the lists of the month, and verify with component tests for a month with savings, one with borrowed money, one with an exchange, and one with interest within repayments
- [x] 4.3 Remove `investments` from the service, its tests and the API description, and verify that the service, the web app and all their tests build and pass

## 5. Arrangement and text

- [x] 5.1 Arrange the page as in design.md, up to 2400 pixels wide, add the widths to `docs/style.md`, and verify with a browser test at 1920, 1440, 1024 and 360 pixels that nothing but the tables scrolls sideways and that other pages keep their width
- [x] 5.2 Update the dashboard in `README.md`, and the names "Investments and interest" and "balance of the month" in `docs/import.md` and `docs/configuration.md`, and verify with a search that no document uses the old names

## 6. Integration check

- [x] 6.1 Update the browser tests against the built container with one household: compare every amount of now, the year and a month with values calculated by hand, borrow rubles, choose a month in the table and with the keyboard, and look at screenshots of all four widths

## Workflow follow-up

- When archiving, change the Purpose of `openspec/specs/dashboard/spec.md` so that it names wealth and why it changes.
