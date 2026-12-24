# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- `dashboard.rs` answers one request for a year in one database transaction. The table of months comes from `PARTS`, which puts every on-budget amount into one column. "Investments and interest" (`INVESTMENTS`) and "now" each read the view `ledger_lines` once more.
- `ledger_lines` has every line of all accounts and the calculated interest of repayments. It has no transfer and no other account. The view `repayments` has the interest of each payment, with the id of the entry that arrives.
- The browser calculates nothing with money. It converts amounts to numbers only to draw.
- `main` is at most 77.5rem wide. `FundsGraph.tsx` draws one line per currency as SVG, with a marker that the pointer and a range control move.
- The dashboard has to take less than 200 ms with 50,000 entries, which a test checks.

The agreed mockup is at https://claude.ai/artifact/BS6vg9Y6rv3G2fCfCrGEW5 (private). Where it differs from the specs, the specs apply.

## Goals / Non-Goals

**Goals:**

- Make it impossible for wealth, its reasons, the table by account and the balances to disagree.
- Use the same components for the year and for a month.

**Non-Goals:**

- Storing monthly amounts.
- A chart library.
- A second request when a month is chosen.

## Decisions

### 1. One query of all accounts gives wealth, accounts and now

One query groups `ledger_lines` by account, period, kind and reason, where the period is "before the year", one of its months, or "after it". It replaces `INVESTMENTS` and the query of `now`, so the view is read once instead of twice. In Rust, each amount goes into exactly one column of its account:

| Line | Column of the account |
|---|---|
| opening balance | opened |
| value update, calculated interest | interest, dividend, fees or market, by its reason |
| transfer | in/out |
| income, expense, refund (only on-budget) | in/out |

The available money is the sum of the on-budget accounts, and the total row is the sum of all rows. The wealth of a month is the total row, so the block and the table cannot disagree.

*Alternative:* add up funds, debts and assets per month. Rejected because an account can change between debt and asset, and because it gives no reasons.

### 2. The reasons come from the same rows

| Reason | From |
|---|---|
| Income less costs | income, expense and refund lines |
| Interest and dividends | interest lines above zero, dividends |
| Interest on debts | interest lines below zero |
| Fees, market changes, opened | the columns above |
| Exchanged | transfer lines whose other side has another currency |
| On its way | all transfer lines minus exchanged |

The query adds up interest above and below zero separately. A second, small query adds up the exchanged lines by currency and month. "On its way" is therefore what remains, and the reasons always add up. For a year, money that left in January and arrived in February cancels out.

*Alternative:* decide by the balance of the account whether interest is on a debt. Rejected because a balance can pass zero within a month, and months would then not add up to the year.
*Alternative:* one reason for exchanged and on its way. Rejected because "exchanged" would be wrong for money between two accounts in one currency.

### 3. Movements of the cash flow

`PARTS` already joins the other side of each transfer. It additionally groups transfers that are not repayments by the other account when that is a tracking account, separately for money in and out, and else by whether the currencies differ. Each group is one line:

| Other account | Line |
|---|---|
| Tracking, below zero at the start or end of the month | borrowed, paid back |
| Any other tracking account, in any currency | from, to |
| On-budget, other currency | exchanged |
| On-budget, same currency | on its way, only if the sum is not zero |

The balances for the first row are known from decision 1. Start or end, and not only the end, so that the last payment of a loan is still "paid back". A loan that is taken and fully repaid within one month shows as from and to, which is accepted.

*Alternative:* a setting that marks an account as a debt. Rejected because the dashboard already tells debts from assets by the balance.

### 4. Interest within repayments follows the date the money leaves

The cash flow counts a payment when it leaves, and wealth counts its interest when it arrives. The split joins the view `repayments` to the leaving side, so that it always is a part of the amount beside it. It is absent when there is no interest, or when a payment of that month went to an account in another currency.

### 5. Shape of the answer

`GET /api/v1/dashboard?year&month` stays one request.

```
now:        per currency: funds, debts, assets, wealth, monthChange, yearChange
currencies: as before, and in each month:
              moves[]: kind, accountId?, amount     (sum = transfers)
              repaidInterest?, repaidOff?
wealth:     per currency in use, also when it has only tracking accounts
              start, months[12], total
                started, inUse, start, end, change, reasons, borrowed
              accounts[]: accountId (absent for available money), months[12], total
                start, in/out, interest, dividend, fees, market, opened, end
```

- `investments` is removed. Only the web app uses it, and both are in one image.
- `monthChange` and `yearChange` are of the current month and its year. When another year is viewed, one more query adds up these two amounts.
- The browser leaves out rows and reasons without an amount, and picks a month without a request.

*Alternative:* one request per section. Rejected because they could show different states while the other person is adding entries.

### 6. Months that have started

For the whole page, a month has started when it is not after the current one, or not after the latest entry of any account. Before, only on-budget accounts counted. The averages keep their own rule with on-budget entries, so that a value stated ahead does not lower them.

### 7. Graphs

`FundsGraph.tsx` becomes a component with three kinds of plots that share the months, the marker and one range control for the keyboard. Months are in the middle of equal parts of the width, so that bars fit at both ends.

- Wealth is a line without a filled area, because its scale need not include zero. It goes from a round number below the lowest to one above the highest amount.
- Balance has bars of income above zero, and of costs and repayments stacked below it, with a line for what is left. All have one scale. Income, costs, repayments and left are named beside their amounts, so color is not the only sign.
- Available money stays as the graph of the funds is now, with its area from zero.
- Repayments are `#9b6bd6`, also in their list. The palette check for color blindness passes with income `#338ced` and costs `#e76624` on the panel's background. Yellow tones failed it next to orange.

### 8. Address and choosing a month

`?year=2025&detail=02` stays. Without `detail`, or with a month that has not started, the page shows the current month, or the last started one of another year, and does not write it into the address. Choosing a month in the table scrolls to the section of the month and moves the focus to its heading, without animation when the device asks for less motion. The buttons beside the heading do not scroll.

### 9. Arrangement

In the parts of now, each currency has its own line at every width, also when there is room beside it.

The order is the same at every width: now, year (graphs, why wealth changed, cash flow by month, lists), month (why wealth changed, cash flow, lists).

| Width | Arrangement |
|---|---|
| Below 768px | One column |
| From 768px | The parts of now in two columns |
| From 1024px | The parts of now in four columns, the graphs in three, the lists in two with costs beside income and repayments, and wealth beside the cash flow of the month |
| From 1600px | Why wealth changed beside the table of months, and the lists in three columns. "By account" of the year is open at first |

`main` gets a width of up to 150rem only when it holds the dashboard, as the import page already does it for itself.

## Risks / Trade-offs

- [A correction of loan interest above zero shows under interest and dividends] → Accepted. The table by account shows it at the loan, and the sum is right.
- ["Available" on the Budget page is the money of a category] → The dashboard uses the word only for whole accounts, next to a list of them. If it confuses, only the text has to change.
- [Left and the change of wealth differ, which may surprise] → Both blocks list what they are made of, and the text below the table says what counts.
- [The page is long on a phone] → "By account" is closed there. Showing one graph at a time would be a later change.
- [The wealth graph exaggerates small changes, because its scale need not start at zero] → Both ends of the scale are labelled, and the change of a month is shown as an amount.
- [The answer has more amounts: about 100 per account] → A household has some dozens of accounts, so it stays small. The time limit of the existing test applies, with a tracking account in it.

## Migration Plan

Install as described in `docs/operations.md`. There is no database migration. To go back, start the previous image with the same data.
