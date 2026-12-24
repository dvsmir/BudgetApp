# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- `wealth.rs` reads the view `ledger_lines` once, grouped by account, period of one year, kind and reason. Its `Flows` decides the reason of each line. The transfers between currencies come from a second query by month of the year.
- `deductions.rs` loads the pay details and income of all years, because a payslip of any year makes a payment known, and then keeps one year.
- `YearGraphs.tsx` has `Plot`, which draws a line with an optional area and columns, for exactly twelve months. The marker follows the pointer and a range control.
- The browser calculates nothing with money. It converts amounts to numbers only to draw.
- The menu has five words, which at 360 pixels leave about 5 pixels to spare.
- The dashboard has to take less than 200 ms with 50,000 entries over ten years, which a test checks.

The mockup is at https://claude.ai/artifact/M5SZ2K1oV8MXFCK9MsU9CV (private). Where it differs from the specs, the specs apply.

## Goals / Non-Goals

**Goals:**

- Make it impossible for Trends to disagree with the dashboard or the Deductions page.
- Answer with one request, also for ten or more years.

**Non-Goals:**

- Storing yearly or monthly amounts.
- A chart library.
- Calling the calculation of one year once per year. It would read the whole ledger each time.

## Decisions

### 1. One request, in a module of its own

`GET /api/v1/trends?month` in `server/src/trends.rs`, in one database transaction, like the dashboard. `month` is the current month of the device.

```
firstYear, lastYear
totals[]:   per currency with entries
              earned, taxed?, otherDeducted?, spent, left, incomplete
              saved?, withoutRates[]   (only EUR)
wealth[]:   per currency with entries, in the usual order of currencies
              months[]: month, funds, assets, debts, wealth
              years[]:  year, start, growth, the reasons, opened, end
pay[]:      per source, sorted by currency and then by what arrived in all years, largest first
              categoryId, currency
              years[]:  year, hasDetails, the columns of DeductionsColumns,
                        taxShare?, deductedShare?
```

- `months` go from January of the first year of the currency to the last month that has started, by the rule of the dashboard. Months before the first entry are zero and are left out at the front.
- `years` have no gaps, from the first year of the currency or source to the last year. For a source, years after the current one are only there when something arrived.
- `left` comes from the flows of the wealth (income less costs) and `spent` from the lines of expenses and refunds. `earned` is `left + spent` plus the deductions of all sources. So the totals cannot disagree with the growth or the pay by year.
- Which years are "so far" follows from `month`, so the web app decides it.

*Alternative:* add this to `GET /dashboard`. Rejected because the dashboard is loaded for every year that is viewed, and would carry the same history each time.

### 2. The rules of wealth stay in one place

The match in `Accounts::read` that puts a line into a field of `Flows` becomes a function of `Flows`, and the query of exchanged transfers returns the whole month (`2025-05`) instead of its number. `wealth.rs` gets a function for all years that uses both:

1. One query groups `ledger_lines` by account, `substr(date, 1, 7)`, kind and reason, and above or below zero.
2. The flows are added up per currency and month for the reasons, and per account as a running balance. At the end of each month the balance goes to funds, assets or debts.
3. The years are the sums of their months.

`growth` is the change without `opened`. The service calculates it, because the browser does not add amounts.

*Alternative:* extend `Year` to any number of months and use it for both pages. Rejected because the dashboard needs every column for every account, and Trends needs only balances.

### 3. The rules of gross pay stay in one place too

`deductions_year` is divided into reading (pay details, income lines, and which payments are known) and the columns of one year. The Deductions page reads once and takes one year. Trends reads once and takes every year.

The shares are calculated in the service from the exact amounts, as text with one decimal, halves up. They are absent when the gross pay is not above zero.

### 4. The estimate of the 30% ruling

A new module `server/src/ruling.rs` has a pure function from the payslips of one employer and year to the saving.

**What was tax-free.** On the supported payslips, "Correction 30%" and "Correct. 30% spec." take a part out of the taxed pay, and "Exempt all." pays the same part tax-free. The tax-free amount is the sum of the lines "Exempt all.", including retroactive ones, of pay details that also have one of the corrections. The names are compared as `kind_key` does. Pay details entered by hand count when they use the same names.

**What the tax would have been.** For the `n` months in which money with such payslips arrived:

1. Scale the tax-free amount and the withheld tax (group taxes) by 12 / n.
2. Find the taxed yearly income at which the tax of that year equals the withheld tax. The tax never falls when the income rises, so halving an interval finds it.
3. Add the tax-free amount to that income and take its tax. The difference to the withheld tax, times n / 12, is the saving.

Step 2 starts from the tax and not from the pay, because payslips have untaxed allowances, taxed benefits and pension, and the app does not store which line is taxed. Without withheld tax there is no estimate.

The function calculates in whole cents with rates in thousandths of a percent. Only the sum of all employers and years is rounded, to 100 EUR, because only that is shown.

**The rates** are constants by year: the brackets, the general tax credit and the labour tax credit below the pension age. For 2025 and 2026 they were compared with the tables of the Belastingdienst. For 2022 to 2024 the maximums, limits and most percentages were found in its yearly bulletin "Tarieven, bedragen en percentages loonheffingen" and in summaries of it. The numbers of the mockup (2023 to 2026) are these.

*Alternative:* the tax-free amount times one percentage, such as 49.5%. Rejected because between about 40000 and 130000 EUR the credits shrink too, and below the last bracket the rate is lower.
*Alternative:* the percentage in "Spec tax rate". Rejected because it is based on the pay of the year before, and is only right for the first euros above the taxed pay.
*Alternative:* assume 30% of the pay for years without payslips. Rejected because the app does not know whether the ruling applied then, and money is never guessed.

### 5. Growth without opened accounts

In the first year, opening balances would be most of the change, and every later bar would be flat beside it. They are also not growth. So the graph shows growth, and the table has opened accounts as a row between growth and end. The dashboard keeps its change with opened accounts, and the table shows how both fit.

### 6. Small graphs instead of one stacked graph for the reasons

Seven reasons, some above and some below zero, would need seven colors, and only the part next to zero could be compared between years. Each reason gets a small graph of bars with its own scale. Bars above zero have the color of income and bars below it the color of costs, as under "Why wealth changed" on the dashboard. The direction from zero and the sign of the amount say the same without color. Growth is the first and the largest of them.

Because the scales differ, a tall bar in one graph can be less money than a short one in another. The scales are labelled, the marked year has its amount above each graph, and the table below has all amounts beside each other.

### 7. Wealth over time as areas and a line

Available money and assets are stacked above zero, and debts are below. The line is their sum. Available money below zero is stacked with the debts below zero, but keeps its color and name. Between two months, areas are straight lines, so an account that passes zero is drawn slightly wrong there. The amounts at the months are exact.

All currencies share the years on the horizontal axis, from January of the first to December of the last year, so that a later currency starts further right.

### 8. Colors

| Variable | Value | Wealth over time | Gross pay |
|---|---|---|---|
| `--income` | `#338ced` | Available | Net |
| `--costs` | `#e76624` | | Taxes |
| `--green` (new) | `#199e70` | Assets | Pension |
| `--repayments` | `#9b6bd6` | Debts | Commissions |
| `--amber` (new) | `#c98500` | | Other deductions |

Money without a payslip has the color of net, only as an outline with stripes, because it is net pay with an unknown gross. The order of the gross pay from zero is the order of the table. Both sets pass the check for color blindness on the background of a panel (`#111418`), in this order. Assets and debts are close for one rare kind (tritan), but are always on different sides of zero and named. Parts of a bar have a gap of 2 pixels between them.

### 9. One plot component

`Plot`, `heightIn`, `ticksOf` and `compact` move from `YearGraphs.tsx` to a file of their own. The number of positions and the labels below become properties instead of twelve months. The dashboard uses it as before. The marker, the pointer and the range control become a shared hook with the number of positions.

Below the plots are years. With little room, only every second or fourth year has a label, and the last one always has.

### 10. The menu

"Trends" is after "Deductions", at `/trends`. Six words need about 370 pixels at the font size of phones, and there are 328. Below 26rem, Settings is therefore a gear drawn as SVG with the name for screen readers, and the padding of the menu is 0.75rem. The smaller font already starts below 33rem, because with six words the larger one needs about 520 pixels.

*Alternative:* two lines, or a menu that opens. Rejected because the spec wants all places visible on one line.
*Alternative:* a font below 11 pixels. Rejected because it is hard to read.

### 11. Arrangement

| Width | Arrangement |
|---|---|
| Below 1024px | One column, with as many small graphs beside each other as fit |
| From 1024px | Growth beside the graphs of its reasons |
| From 1600px | The sources of gross pay in two columns |

The totals are at the top, one panel per currency, with the numbers beside each other from 1024px. Each has a small line below it: other deductions below taxed, what is left below spent, and "Estimated" below the saving. The marked year has its label below the bars, and titles do not repeat it.

A table that does not fit is first scrolled to the latest year, because that one is looked at most.

## Risks / Trade-offs

- [In the history from a spreadsheet, asset values may only be stated at the end of a year, so the line has steps in December] → That is what is recorded. The page draws no slope that nobody entered.
- [A year in the past with few payslips looks different from the others] → What arrived without payslip is part of the bar, and a text names the years with incomplete gross pay.
- [Growth differs from "change" on the dashboard in years with opened accounts] → The table has both parts, and a text below it says why.
- [Deductions may be slow, because all years are calculated] → Reading already covers all years today. The test with 50,000 entries also covers Trends, with the same limit of 200 ms.
- [Rearranging `wealth.rs` and `deductions.rs` could change existing amounts] → Their API tests and the randomised test stay unchanged and must pass before the new module is added.
- ["Taxed" has only taxes of payslips. Taxes that are paid from an account, such as an assessment or a municipal tax, are in "spent", and a tax refund is in "earned" or lowers "spent", by its category] → This is what the dashboard shows too. `docs/deductions.md` says so.
- [The estimate of the ruling looks more exact than it is] → It is rounded to 100 EUR and always has "≈" and "Estimated" beside it. `docs/deductions.md` says what it is based on.
- [Payslips withhold tax by month, and the final tax of a year can differ, for example with another income or a deduction for mortgage interest] → Accepted. With a deduction for mortgage interest, the real saving can be smaller. The documentation says so.
- [Someone who worked only a part of the year pays less tax than the estimate assumes] → Accepted, because payslips withhold tax as if the whole year were like that.
- [Two people with the ruling at one employer in one category count as one person] → `docs/deductions.md` already recommends a category for each source.
- [The rates have to be added each year] → The page names a year without rates. `docs/development.md` says where they come from.

## Migration Plan

Install as described in `docs/operations.md`. There is no database migration. To go back, start the previous image with the same data.
