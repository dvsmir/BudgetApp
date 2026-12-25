# Tasks

## 1. Service

- [x] 1.1 Let `AverageMonths` give the months of any year, and use it in the dashboard. Verify that all existing API tests pass unchanged
- [x] 1.2 Add `income`, `costs` and `repayments` to `GET /trends` with totals, averages and changes by category or account, group and currency. Verify with API tests for the scenarios of the spec, and for a later year that only has a value update
- [x] 1.3 Extend the randomised test: amounts and averages equal the dashboard, rows add up to groups and sums, and the costs of all years equal what was spent. Verify that 50,000 entries stay below 200 ms

## 2. Web app

- [x] 2.1 Add the three sections with both views at the end of the Trends page, after pay by year, without links. Verify with component tests
- [x] 2.2 Add a browser test with amounts calculated by hand and compared with the dashboard of each year, and check that only tables scroll sideways at 360, 1024 and 1920 pixels in both views. Look at screenshots
- [x] 2.3 Describe it in `README.md` and `docs/development.md`, and run all tests
