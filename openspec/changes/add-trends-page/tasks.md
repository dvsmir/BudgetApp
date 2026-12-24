# Tasks

## 1. Shared rules in the service

- [x] 1.1 Move the choice of the reason of a line into a function of `Flows`, and let the query of exchanged transfers return whole months, in `server/src/wealth.rs`. Verify that all existing API tests pass unchanged
- [x] 1.2 Divide `deductions_year` in `server/src/deductions.rs` into reading all years and the columns of one year. Verify that all existing API tests pass unchanged

## 2. Trends in the service

- [x] 2.1 Add `GET /trends` in `server/src/trends.rs` with the wealth of every month and the growth and reasons of every year, and verify with API tests for each scenario in "Trends page" about years, "Currencies in trends", "Wealth over time", "Growth of a year", "Reasons of growth by year" and "Amounts on the Trends page"
- [x] 2.2 Add gross pay and its shares by source and year, and verify with API tests for each scenario in "Pay by year" and "Share that is deducted", and for a gross pay of zero
- [x] 2.3 Add the Dutch tax rates of 2022 to 2027 in `server/src/ruling.rs`, and compare every number with the publication of the Belastingdienst for that year: the bulletins "Tarieven, bedragen en percentages loonheffingen" for 2022 to 2024, and the tables on its site for 2025 to 2027. Verify with unit tests of the tax at each limit of each year, and that the tax never falls when the income rises
- [x] 2.4 Add the totals per currency with the estimated saving, and verify with API tests for each scenario in "Totals of the whole period", "Totals add up", "Saving of the 30% ruling", "Tax rates of the estimate", "Payslips that the estimate counts" and "The estimate changes nothing", and for payslips with retroactive amounts
- [x] 2.5 Extend the randomised test: every month and year of Trends equals the dashboard, start plus growth and opened is the end, the reasons add up to the growth, gross pay equals the Deductions page, and earned minus taxed, other deductions and spent is the income less costs of all years. Add Trends to the test with 50,000 entries, and verify that both pass and that Trends stays below 200 ms
- [x] 2.6 Generate the API description, describe Trends in `docs/development.md` with growth, which rules it shares, how the saving is estimated and how to add the rates of a year, and verify that the test of the API description passes

## 3. Totals and wealth in the web app

- [x] 3.1 Move the plot out of `YearGraphs.tsx`, with any number of positions and a shared marker, and verify that the component and browser tests of the dashboard pass unchanged
- [x] 3.2 Add the page at `/trends` with the totals and the page without accounts, and verify with component tests for a household with the ruling, one without it, one without payslips, one with missing payslips, and a year without rates
- [x] 3.3 Add wealth over time, its two new colors in `styles.css`, and verify with component tests for the scenarios of "Wealth over time" and "Read the graphs", and a line for each new color in `web/src/style.test.ts`
- [x] 3.4 Add the graphs of growth and of each reason, and the table of growth with links to the dashboard, and verify with component tests for "Growth of a year", "Reasons of growth by year", "Table of growth" and "Only totals of years", also with one year only
- [x] 3.5 Describe the colors, their use and the widths of the page in `docs/style.md`, and verify that its values equal those in `styles.css`

## 4. Pay in the web app

- [x] 4.1 Add the graph, the shares and the table of each source with links to the Deductions page, and verify with component tests for "Pay by year", "Share that is deducted" and "Table of pay", with a complete year, one with half of its payslips and one without
- [x] 4.2 Load Trends again after a payslip is saved, where `Payslips.tsx` only reloads the Deductions page, and verify with a component test
- [x] 4.3 Say in `docs/deductions.md` where to see several years, what the totals have, how the saving of the 30% ruling is estimated and what it leaves out, and verify that the names match the page

## 5. Menu

- [x] 5.1 Add "Trends" to the menu, with Settings as a symbol below 26rem, and update `web/src/App.test.tsx` and `web/e2e/phone.spec.ts`. Verify that the menu is on one line within the width at 360, 416, 420, 528 and 768 pixels, and that Settings is found by its name
- [x] 5.2 Add Trends to the features in `README.md`, and verify that the text names its four sections

## 6. Integration check

- [x] 6.1 Add a browser test against the built container with a made-up household of five years in EUR and RUB: compare the amounts with values calculated by hand and with the dashboard of each year, open a year and go back, use the keyboard in the graphs, compare the totals and the saving of the 30% ruling with a value calculated by hand, check that only tables scroll sideways at 360, 1024 and 1920 pixels, and look at screenshots of all three widths
