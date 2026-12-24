# Tasks

## 1. Pay details in the service

- [x] 1.1 Add the migration with the three tables, and verify with tests of the constraints that a transaction belongs to at most one entry, that deleting on either side keeps the other, and that an upgraded database has the same balances as before
- [x] 1.2 Add reading, saving, changing and deleting of pay details with their state and the suggested transactions, and verify with API tests for each scenario in "Pay details", "Pay details belong to income", "Wait for the money", "Suggest the transaction", "Income that changes later" and "Change and delete pay details"
- [x] 1.3 Add the income of a year, and verify with API tests for each scenario in "Deductions page" and "The Deductions page adds up"
- [x] 1.4 Add pay details to the randomised test, and verify after every step that net plus income without details equals the income of the dashboard, and that the dashboard and the budget are the same with and without pay details
- [x] 1.5 Generate the API description, describe the tables, the states and the calculation in `docs/development.md`, and verify that the test of the API description passes

## 2. Reading a payslip

- [x] 2.1 Add two made-up payslips as PDF to `server/tests/fixtures`, with rows of fixed width and the headings of both years: one with a correction and an amount only for the year to date, one with retroactive differences, and both with days and taxable wages. Verify that each amount ends at the character given in design.md, and that a search finds no real name, number or amount
- [x] 2.2 Read rows and columns from a PDF with limits for size and time, and verify with tests for each scenario in "File that cannot be read" and for a file that makes the library fail
- [x] 2.3 Read the layout and check its totals, and verify with tests for each scenario in "Read a payslip", "Retroactive amounts" and "A payslip adds up", with both headings
- [x] 2.4 Suggest groups and recognize a saved payslip, and verify with API tests for each scenario in "Group of a line" and "The same payslip twice"
- [x] 2.5 Verify with a test for "Personal data of a payslip" that after reading and saving, neither the database file nor the log contains the address, the numbers or the file
- [x] 2.6 Describe in `docs/development.md` how to add another layout, and verify that the names of files and functions in the text exist

## 3. Deductions page

- [x] 3.1 Add the page with the tables, the waiting entries and the payers, and verify with component tests for each scenario in "Deductions page" and "From the Deductions page to a payslip"
- [x] 3.2 Add the form for entry by hand with the choice of income and the offered line of pay, and verify with component tests for each scenario in "Enter pay details by hand", for an amount that does not fit, and for a conflict that offers to reload
- [x] 3.3 Add choosing payslips with open groups and messages, and verify with component tests for several files of which one cannot be read, for an unknown deduction, and for a payslip that is already saved
- [x] 3.4 Add the links from the list of income on the dashboard and from an income transaction, and verify with component tests for "From income to gross pay"
- [x] 3.5 Describe the page, payslips and commissions in a new `docs/deductions.md` and in `README.md`, and verify that the example in the text has the amounts of a scenario

## 4. Integration check

- [x] 4.1 Add a browser test against the built container: choose the made-up payslip before its salary, import the salary and connect it, add a commission for two payouts, compare every amount of the Deductions page and the dashboard with values calculated by hand, and check that the page and its forms fit at 1440, 1024 and 360 pixels
- [x] 4.2 With the user's permission, choose the two real payslips in the built container with an empty database, and verify that the lines, the totals and the net amount are those on paper. Copy nothing from them into the repository

## 5. Changes after trying it

- [x] 5.1 Add each kind of pay, deduction and income without details by month to the income of a year, and verify with API tests for "Breakdown of gross amounts and deductions" and in the randomised test that the rows of each group are its amount in every month
- [x] 5.2 Show the breakdown with a plus and a minus instead of the columns of groups, and verify with component tests for "Deductions page" and "Breakdown of gross amounts and deductions"
- [x] 5.3 Start an entry by hand with what the client paid, a service commission and a conversion commission, offer the missing amount, and verify with component tests for "Enter pay details by hand"
- [x] 5.4 Add the page to the main menu, and verify with component and browser tests that the menu has five pages on one line at 360 pixels
- [x] 5.5 Update the browser test with amounts calculated by hand, and the documentation

## 6. Only what is deducted

- [x] 6.1 Count only payments with the payee, category and currency of income that has pay details, and verify with API tests for "Payments on the Deductions page" and "Month without a payslip", and in the randomised test that the page still adds up
- [x] 6.2 Call the page Deductions, with a section of gross amounts and one of taxes and deductions, and leave months without a payslip empty except for what arrived. Verify with component tests for "Deductions page" and "Month without a payslip"
- [x] 6.3 Update the browser test with a month without a payslip, a direct payment and a benefit, and the documentation
- [x] 6.4 List the lines directly below the two sections, without rows for groups, and verify with the component and browser tests
- [x] 6.5 Give each category of income its own table, and verify with API, component and browser tests for "Source of payments", and in the randomised test that all sources together do not exceed the income of the dashboard
- [x] 6.6 Remove the list of saved payslips, which repeated the table, and lead from what arrived to the transactions, and verify with the component and browser tests
