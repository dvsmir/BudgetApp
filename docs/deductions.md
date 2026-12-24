# Deductions before the money arrives

The Deductions page shows what you should have received, and what was taken from it before it reached your account: taxes, pension, commissions and others. Open it with "Deductions" in the menu.

It covers only payments of which something is deducted, such as a salary or a payout of a payment service. Interest, and clients who pay directly, are not on it. Nothing on this page changes the dashboard, the budget or any balance.

## What the page shows

Each source has its own table. A source is an income category, such as "Salary" or "Lessons", in one currency. Amounts are never converted. A month has the money that arrived in it, also when the payslip is for another month. For example, a salary:

| | February | March |
| --- | --- | --- |
| **Gross** | | **+6340.00** |
| Salary | | +5000.00 |
| Holiday allowance | | +400.00 |
| Insurance allow. | | +940.00 |
| **Taxes and deductions** | | **−2460.00** |
| Wage tax | | −1550.00 |
| Spec tax rate | | −710.00 |
| Sports club | | −200.00 |
| **Arrived** | **3700.00** | **3880.00** |

And lessons, where a client paid through a payment service:

| | March |
| --- | --- |
| **Gross** | **+100.00** |
| Client payment | +100.00 |
| **Taxes and deductions** | **−4.12** |
| Service commission | −3.00 |
| Conversion commission | −1.12 |
| **Arrived** | **95.88** |

- February has no payslip yet, so it shows only what arrived, from its transactions.
- In March, gross without the deductions is what arrived: 6340.00 − 2460.00 = 3880.00.
- When only some payments of a month have a payslip or commission, the row "Arrived" says how much is "without breakdown", because its payslip or commissions are missing.

The app finds the payments itself. Once one payslip with taxes is saved with its salary, all income of that category in that currency is on the page, in every month and year, from any payer. History that does not name the employer counts too. For commissions, only income from the same payer in the same category is on the page, because other clients may pay in full.

Below each table are the payments of the source that still have no payslip or commission. Choose one to enter it.

To open or correct a payslip, choose the amount under "Arrived". It shows the transactions of that month. Open the salary, and then "Gross pay and deductions".

Give each source its own category. For example, if one payment service pays you for two projects, two categories give them two tables.

## Payslips

1. Choose one or more PDF files with "Add payslips (PDF)". The server at home reads them. They are not sent anywhere else, and nothing is saved yet.
2. Check the lines. Choose a group for each line that the app does not know. It remembers the group for the next payslip of the same employer.
3. Under "Arrived as", the income that equals the net amount is chosen already. If several fit, choose the right one.
4. Save.

A payslip can be saved before the salary is in the app. It is then listed under "Not counted yet". When the salary has arrived, open it there and save it with the income.

Amounts for earlier months, which a payslip has in its column "retroactive", are lines of their own. Their total, "Net res retroactive", is left out, because it would count them twice.

Only the employer, the period, the date and the lines are kept, and a code that recognizes the same payslip. The file, the address, the date of birth, the citizen service number and the bank account number are neither saved nor logged.

One layout of payslips is supported so far. The app checks that the lines add up to the totals on the payslip, and refuses the file otherwise. Any other payslip can be entered by hand. [Development](development.md#payslips) describes how to add a layout.

## Payments through a service

Some clients pay directly, and some through a payment service that keeps commissions. Direct payments need nothing, and are not on the page. For a payment through the service:

1. Open the payout under Transactions. After the first one, all payouts of the service are also listed on the Deductions page, under "Without breakdown".
2. Choose "Add gross pay and deductions".
3. Enter what the client paid, in the currency of the payout, and the service commission. The app fills in the rest as the conversion commission. For a payout of 95.88 EUR with 100.00 EUR paid and a service commission of 3.00 EUR, that is 1.12 EUR.
4. Save.

If you know only the commissions, leave the client payment empty, and the app fills it in.

One entry can also explain all payouts of a month: choose "Add commissions by hand" on the Deductions page, enter the amounts of the month, and choose each payout under "Arrived as".

The next entry for the same payer starts with the same lines, without amounts.

A commission that has its own row in the bank statement is a normal expense. Do not enter it here too.

## Several years

The Trends page shows what became of the gross pay in every year. Under "Pay by year", each source has a graph, the shares of the gross pay that were taxes and deductions, and a table. Choose a year in the table to open it here.

A salary without a payslip counts as net pay, because it is what arrived. Its gross pay and taxes are not known, so it has stripes in the graph and is in the row "Of net, without payslip".

At the top of the same page are the totals of all years:

| Total | What it has |
| --- | --- |
| Earned | All income on the dashboard, and what payslips and commissions say was deducted before it arrived |
| Taxed | The taxes on payslips. The other deductions are below it |
| Spent | The costs on the dashboard, with what is left below it |

Taxes that you pay from an account, such as an assessment, are in "Spent". A tax refund that arrives there raises "Earned" or lowers "Spent", by its category. When payslips are missing, the page says so, because earned and taxed are then too low.

### Saved by the 30% ruling

When payslips have the lines "Exempt all." and "Correction 30%" (or "Correct. 30% spec."), the totals also say how much income tax the Dutch 30% ruling saved. For each year and employer, the app calculates the tax with and without the tax-free part, with the tax rates and tax credits of that year. The number is an estimate, rounded to 100 EUR, and changes no other amount.

It can differ from your real saving:

- It has only months with a payslip. It does not guess what was tax-free without one.
- It assumes that the whole year was like the months with payslips. Someone who worked only a part of the year pays less tax than that.
- It does not know another income, mortgage interest or a tax partner. With a deduction for mortgage interest, the real saving can be smaller.
- It uses the rates for someone below the pension age.
- Two people at one employer count as one when their salaries have the same category.

The app knows the tax rates of 2022 to 2027. The page names a year that it could not estimate.

## When something does not match

If the connected income is changed later, the entry moves to "Not counted yet" with the difference. If the income is deleted, for example because an import was undone, it waits for the money again. Until it matches, its month shows only what arrived.

Deleting an entry does not delete the income.
