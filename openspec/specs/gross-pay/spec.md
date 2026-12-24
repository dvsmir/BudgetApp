# gross-pay Specification

## Purpose

Shows what the household earns before taxes, pension, commissions and other deductions, and how that becomes the income that reaches its accounts.

## Requirements

### Requirement: Pay details
The system SHALL let a user record the details of a payment: who paid, an optional period such as "March 2026", a date, a currency, and lines. Each line has a description, an amount and one group. The groups pay and allowances raise the gross amount. The groups taxes, pension, commission and other deductions lower it. Net is gross minus all deductions, and MUST be above zero.

#### Scenario: Salary
- **WHEN** pay details have 5400.00 EUR of pay, 100.00 of allowances, 1400.00 of taxes, 200.00 of pension and 20.00 of other deductions
- **THEN** gross is 5500.00 EUR and net is 3880.00 EUR

#### Scenario: Correction
- **WHEN** a line of the group pay is -1500.00 EUR and another one is 1500.00 EUR
- **THEN** both are saved, and together they do not change the gross amount

#### Scenario: Tax given back
- **WHEN** a line of the group taxes is -50.00 EUR
- **THEN** taxes are 50.00 EUR lower and net is 50.00 EUR higher

#### Scenario: More deductions than pay
- **WHEN** the deductions are as large as the gross amount
- **THEN** the pay details are rejected and nothing is saved

### Requirement: Pay details belong to income
Pay details SHALL be connected to the transactions with which the net amount arrived. These MUST have income lines and the currency of the pay details, and a transaction MUST NOT belong to more than one of them. When saving, the net amount MUST equal the income of the connected transactions, which MUST be in the same month.

#### Scenario: One salary
- **WHEN** a user connects net pay of 3880.00 EUR to the income of 3880.00 EUR from "Example Works"
- **THEN** the pay details are saved and explain that income

#### Scenario: Several payouts of a month
- **WHEN** a payment service paid 95.00 and 190.00 EUR in March and kept a commission of 15.00 EUR
- **THEN** one entry with gross 300.00 and commission 15.00 EUR is connected to both payouts

#### Scenario: Amount that does not fit
- **WHEN** a user connects net pay of 3880.00 EUR to income of 3800.00 EUR
- **THEN** saving is rejected, and the difference of 80.00 EUR is shown

#### Scenario: Payouts of two months
- **WHEN** a user connects payouts of March and April to the same pay details
- **THEN** saving is rejected

### Requirement: Wait for the money
Pay details MAY be saved without a transaction. They SHALL then be listed as waiting for the money and MUST NOT count in any amount of the Deductions page.

#### Scenario: Payslip before the salary
- **WHEN** a user saves the payslip of March before the salary is in the app
- **THEN** it is listed as waiting, and March still shows no gross pay

#### Scenario: The salary arrives
- **WHEN** the salary is imported and the user connects the waiting payslip to it
- **THEN** the gross pay, the taxes and the net amount are in the month of the salary

### Requirement: Suggest the transaction
For pay details that have none, the system SHALL suggest income that belongs to no other pay details, has the same currency and exactly the net amount, and is dated from 10 days before to 31 days after the date of the pay details. A single match SHALL be chosen already in the form. The system MUST NOT connect anything until the user saves.

#### Scenario: One match
- **WHEN** a payslip of March 24 has a net amount of 3880.00 EUR and income of 3880.00 EUR arrived on March 25
- **THEN** that income is chosen in the form, and saving connects it

#### Scenario: Two matches
- **WHEN** two incomes fit
- **THEN** both are offered and none is chosen

### Requirement: Income that changes later
When connected income is changed or deleted so that it no longer equals the net amount or is in different months, the system SHALL allow that change, and the pay details SHALL be listed as not matching with the difference. They MUST NOT count in any amount of the Deductions page until they match again.

#### Scenario: Change the amount
- **WHEN** a user changes the connected income from 3880.00 to 3900.00 EUR
- **THEN** the pay details are listed as not matching with a difference of 20.00 EUR, and the month shows only 3900.00 EUR as arrived

#### Scenario: Undo an import
- **WHEN** the import that added the salary is undone
- **THEN** the salary is deleted, and its pay details are kept and wait for the money

### Requirement: Deductions page
The web app SHALL have a Deductions page for a year. Each source of payments SHALL have a table with the year and its months as columns, and two sections: the gross amounts with a plus, and the taxes and other deductions with a minus. Below them, a row SHALL show what arrived. Months are those in which the money arrived.

#### Scenario: A month
- **WHEN** March has a salary with 5500.00 EUR of pay and allowances and 1620.00 EUR of deductions
- **THEN** its column shows gross +5500.00, taxes and deductions -1620.00 and arrived 3880.00

#### Scenario: Year without any payslip
- **WHEN** no payment of the year is known to have deductions
- **THEN** there is no table, and the page says how to add a payslip or a commission

#### Scenario: Two currencies
- **WHEN** there are payslips in EUR and in USD
- **THEN** each currency has its own table, and nothing is converted

### Requirement: Source of payments
A source SHALL be a category of income in one currency. Everything about it SHALL be shown together under the name of the category: its table and its payments without pay details. Pay details whose income has several categories SHALL belong as a whole to the first one.

#### Scenario: Salary and side project
- **WHEN** a payslip explains income of the category "Salary", and commissions explain a payout of the category "Lessons"
- **THEN** each category has its own table, with only its own gross amounts, deductions and arrived money

#### Scenario: Two projects through one payment service
- **WHEN** a payment service pays for two projects with a category each, and one payout of each has no pay details yet
- **THEN** each category has its own table, and each payout is listed below the table of its category

### Requirement: Payments on the Deductions page
The Deductions page SHALL cover only income of which something is deducted before it arrives: income that is connected to pay details, and all other income with the same payee, category and currency as such income, in any year. A category of which pay details have taxes is a salary, and all its income in that currency SHALL be on the page, from any payee or none. Other income, such as interest and payments that arrive in full, MUST NOT be on the page.

#### Scenario: Interest
- **WHEN** March has a salary with a payslip and 5.00 EUR of interest
- **THEN** only the salary is on the page

#### Scenario: Clients who pay directly
- **WHEN** one client pays 70.00 EUR directly, and another one pays through a service that keeps a commission
- **THEN** only the payment through the service is on the page

#### Scenario: Salary in history without a payer
- **WHEN** a salary of 2026 has a payslip, and 2023 has 3000.00 EUR in the same category without a payer
- **THEN** 2023 shows 3000.00 as arrived, without breakdown, and lists it as a payment without a payslip

### Requirement: Month without a payslip
A month in which no payment has pay details SHALL be empty in both sections, and SHALL show what arrived from its transactions. When only a part of the payments of a month or year has pay details, the row of what arrived SHALL say how much is without breakdown. The payments without pay details SHALL be listed, and each SHALL lead to entering them.

#### Scenario: Missing payslip
- **WHEN** February has a salary of 3700.00 EUR without its payslip, and March has one with its payslip
- **THEN** the column of February is empty except for 3700.00 as arrived

#### Scenario: Second payout without its commission
- **WHEN** two payouts of 95.88 and 70.00 EUR arrive in a month and only the first has its commissions
- **THEN** the sections show those of the first, and the row of what arrived shows 165.88 EUR, of which 70.00 without breakdown

### Requirement: Breakdown of gross amounts and deductions
Below each section, its lines SHALL be listed by their description, without rows for the groups between them. A percentage at the end of a description and the mark of a retroactive amount SHALL NOT make a row of their own.

#### Scenario: Kinds of tax
- **WHEN** a payslip has "Wage tax" of 1550.00, "Spec tax rate 50,00%" of 470.00 and a retroactive 240.00 EUR of the latter
- **THEN** the rows "Wage tax" with -1550.00 and "Spec tax rate" with -710.00 are directly below "Taxes and deductions"

#### Scenario: Kinds of commission
- **WHEN** a payout has a service commission of 3.00 and a conversion commission of 1.12 EUR
- **THEN** there is a row for each of the two

### Requirement: The Deductions page adds up
For each source, month and year, gross pay minus all deductions SHALL equal net, and net plus the payments without details SHALL equal what arrived. Pay details MUST NOT change income, costs, what is left, the budget, any balance or wealth.

#### Scenario: Add a payslip
- **WHEN** a user saves a payslip for a salary that is already in the app
- **THEN** gross pay and taxes appear on the Deductions page, and every amount of the dashboard and the budget stays the same

### Requirement: From the Deductions page to a payslip
What arrived in each month and in the year SHALL lead to the transactions of that category, currency and time. An income transaction with pay details SHALL lead to them. Pay details that wait or do not match SHALL be listed above all tables, and lead to correcting them.

#### Scenario: Correct a payslip
- **WHEN** a user chooses what arrived in March and then the salary
- **THEN** its payslip can be opened and changed from there

### Requirement: Enter pay details by hand
The user SHALL be able to enter pay details without a file, from the Deductions page or from an income transaction. A new entry SHALL start with lines for what the client paid, a service commission and a conversion commission, or for a known payer with the descriptions and groups of the latest entry, without amounts. With chosen income, the form SHALL offer the missing amount for the first empty line that makes the net equal to it.

#### Scenario: Two commissions of a payout
- **WHEN** a user opens a payout of 95.88 EUR, chooses to add pay details, and enters 100.00 as paid by the client and 3.00 of service commission
- **THEN** the form offers a conversion commission of 1.12 EUR, and saving needs nothing else

#### Scenario: Only the commission is known
- **WHEN** a user enters a commission of 5.00 EUR for a payout of 95.00 EUR
- **THEN** the form offers 100.00 EUR as paid by the client

#### Scenario: Next payout
- **WHEN** a user adds pay details for the same payment service again
- **THEN** its lines are there without amounts

### Requirement: Change and delete pay details
The user SHALL be able to change every part of pay details, and to delete them after confirming. Deleting them MUST NOT change or delete the connected transactions. A change that is based on an outdated copy SHALL be rejected.

#### Scenario: Delete a payslip
- **WHEN** a user deletes the payslip of March
- **THEN** the salary stays in the app, and its month shows nothing but what arrived if another payslip of the payer is left

#### Scenario: Two open tabs
- **WHEN** a user changes pay details in one tab and then saves an older copy from another tab
- **THEN** the second save is rejected and the user is told to reload

### Requirement: Deductions page on every screen
The Deductions page SHALL work on a screen 360 pixels wide. Only its table MAY scroll sideways within its frame, and the names of its rows SHALL stay visible while it does.

#### Scenario: Phone
- **WHEN** a user opens the Deductions page on a screen 360 pixels wide and scrolls the table to the last month
- **THEN** the page itself does not scroll sideways, and the names of the rows are still visible
