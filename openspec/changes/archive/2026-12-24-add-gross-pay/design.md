# Design

## Context

- `transaction_lines` holds what reached an account. The service already accepts a transaction with income and expense lines together, but the forms, the budget and the dashboard would then show taxes as household costs.
- `ledger.rs` replaces the lines of a transaction when it is changed, so only the id of the transaction is stable. Undoing an import deletes its transactions.
- Every change is sent as JSON, which the service requires as protection against requests from other sites.
- On a phone 360 pixels wide, five pages fit in the menu only with smaller text.
- Two payslips of the supported layout were examined, of 2024 and 2026. Each is a PDF of one page with text, and amounts below zero are written `1500,00-`. `pdf-extract` 0.12.1 read both in 2 ms, and returned an error for a cut file and for a text file.
- Each row of amounts is one text of fixed width, filled with spaces. In both payslips every amount of a column ends at the same character, counted from 0: this period 54, taxable by table 65, taxable at the special rate 76, year to date 87, retroactive difference 98. A minus follows at the next character.
- The horizontal positions that the library reports for these rows are wrong, because it does not use the widths of this font. The heights are right.
- The two years have different words in the headings, such as "payment/deductions/days" and "payments / deductions / additions / days".

## Goals / Non-Goals

**Goals:**
- The ledger stays the only source of income. Pay details explain it and cannot disagree with it unnoticed.
- Another payslip layout can be added as one more reader, without a change to the rest.

**Non-Goals:**
- Pictures of payslips (OCR), sending payslips to an AI service, and layouts nobody in the household has.
- What the employer pays on top of the gross salary, tax returns, and the value of the pension. A tax return payment stays an ordinary income or expense.
- What a client paid in another currency. The user enters it in the currency of the payout.
- A commission calculated from a percentage. Rounding would make amounts that nobody paid.
- Pay details in the CSV import or in the configuration file.

## Decisions

### 1. Pay details are beside the ledger, not in it

Three new tables, and nothing existing changes:

| Table | Content |
| --- | --- |
| `pay_details` | `id`, `payer`, `payer_key` (to compare names), `period` (text), `date`, `currency`, `reference` (unique, a hash of what recognizes a payslip, null when entered by hand), `created_by`, `version` |
| `pay_lines` | `pay_id`, `position`, `description`, `grp` (`pay`, `allowance`, `tax`, `pension`, `commission`, `other`), `amount` in hundredths, not zero |
| `pay_transactions` | `transaction_id` as primary key, `pay_id`. Both cascade on delete |

Deductions are saved above zero, as they are printed. The primary key makes sure that a transaction belongs to at most one.

*Alternative: split the salary into an income line of the gross amount and expense lines.* The service could do that today, but it would make taxes household costs in the budget and on the dashboard, which the household does not want.

### 2. Whether it matches is calculated, never saved

A state is derived in one place from the income lines of the connected transactions:

| State | Rule |
| --- | --- |
| waiting | No connected transaction |
| matching | Income of the connected transactions = net, all in one month, all in the currency of the pay details |
| not matching | Anything else |

Saving requires waiting or matching. Changes to transactions are never blocked, so the ledger does not need to know about pay details, and an undone import leaves them waiting. A transaction changed into an expense has no income, so its pay details stop matching.

### 3. The page covers payments that are known to have deductions

`GET /deductions?year=` reads the income lines with the same condition as the column Income of the dashboard. A line counts when its transaction is connected to pay details, or when its payee, category and currency are those of a connected one, in any year. So one payslip is enough to find the salary of every month, and there is nothing to set up. Each category in a currency has its own table, because the household already names its sources with categories, transactions without pay details have one too, and the dashboard uses the same names.

*Alternatives:* a setting on categories, which would mix clients who pay directly with a payment service in one category; only the payee, which would add interest or refunds from the same payer; and a table for each payer, which needs the same name on every entry and cannot tell apart two projects that one payment service pays for.

### 4. Reading a payslip

`POST /payslips/read` gets the file as Base64 in JSON and returns the lines with suggested groups and, if there is one, the saved payslip. It saves nothing. `GET /pay-details/candidates` gives the income that can be connected, for payslips and for entries by hand. `POST /pay-details` saves both.

The reader (`server/src/payslip/`) works in three steps:

1. `pdf-extract` gives characters with positions. Those with the same height become a row, with its spaces. This runs in a thread of its own with a time limit of 5 seconds, at most two at a time, and a panic of the library becomes "This PDF cannot be read", as the library is not written for hostile files. Its messages are kept out of the log, because they can have parts of the file.
2. The layout is recognized by its headings, compared without spaces: one that starts with "payment" and has "deductions" and "days", and "this period", "year to date" and "retroactive". The columns are the fixed characters above. An amount that ends anywhere else makes the layout unsupported.
3. Rows are payments until the total `payments`, and then deductions until the total `deductions`. Everything after that is left out. An amount of this period becomes a line, and a retroactive one becomes a line of its own. The totals of both columns and the amount paid to the bank account have to agree with the lines.

Columns come from the count of characters and not from the order of the amounts, because a row can have an amount for the year to date and none for this period.

Retroactive amounts correct earlier months and are paid on top of this period. The payslip of 2026 shows this: its tax at the special rate fits the amounts of this period alone, and its amounts for the year to date fit equal earlier months only with the retroactive ones on top. They have totals of their own on the payslip, so leaving them out would hide gross pay and taxes of the same size.

*Alternatives:* reading in the browser with pdf.js, which would be the only calculation with money outside the service; and `pdftotext` in the image, which is a much larger dependency.

### 5. Groups of lines

A suggestion is the first that exists: the group in the latest pay details of the same payer with the same description and side (raising or lowering), then a short list for the layout. A trailing percentage and the mark "(retroactive)" are not part of the description when comparing. There is no table for this, as with categories from history in the MT940 import.

| Side | Descriptions | Group |
| --- | --- | --- |
| Payments | Salary, Holiday allowance, Correction 30%, Correct. 30% spec., Exempt all. | Pay |
| Payments | Travel, lunch and insurance allowance, Canteen lunch | Allowances |
| Deductions | Wage tax, Spec tax rate | Taxes |
| Deductions | Canteen lunch | Other |

The corrections and the exempt allowance are two halves of one tax rule and cancel each other out, so they are in the same group. Pension has no known description yet, so its first line is open.

### 6. Pages

| Address | Content |
| --- | --- |
| `/deductions?year=2026` | Waiting and not matching, and each source with its table |
| `/deductions/new`, `/deductions/new?transaction=5` | Entry by hand |
| `/deductions/12` | Saved pay details |

The page is in the main menu, after the transactions, and is also reached from the list of income on the dashboard and from an income transaction. The form is a page of its own, like that of an account. It calculates only what is left, with the exact function that a split transaction uses: with the income chosen, the first empty line gets the missing amount. A wrong amount could end up there, so it is shown in the field and in the sums before saving. The table has months as columns, because there are more kinds of pay and deductions than fit side by side. The year is the first column, so a phone shows it without scrolling.

## Risks / Trade-offs

- [Only two payslips were examined. Neither has a pension, and in the one with retroactive amounts these add up to nothing paid] → The lines have to agree with the totals and with the amount paid, or the file is rejected. Unknown lines are left open.
- [The layout changes later] → The file is rejected with a message, and entry by hand always works.
- [`pdf-extract` brings about 90 more packages, and may fail on hostile files] → Only logged-in users can send a file, its size and time are limited, and a panic is caught.
- [Salaries are sensitive] → Everybody in the household sees them, as they see the income today. The file is not saved, and the backups contain the lines.
- [The bank changes the name of a payer] → Its payments without a payslip are not on the page until one of them has a payslip or commission.
- [Many small payouts with a commission are work to enter] → One entry can explain all payouts of a month.

## Migration Plan

The migration only adds tables, and the app makes a backup before it. Going back to the previous version needs that backup, as `docs/operations.md` describes.
