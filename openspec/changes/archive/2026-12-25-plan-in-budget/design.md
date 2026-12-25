# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists:

- `budget.rs` stores only assignments and calculates everything else. `ready()` is the balances of on-budget accounts minus the available money of all categories, with all recorded months. So an assignment in March lowers Ready to Assign today, also when March has its own income.
- The server does not know the current month. For the dashboard and Trends, the device sends it.
- An assignment has no version. A change sends the amount that the user saw, and is rejected when it is not the current one.
- `average_months` in `dashboard.rs` knows the first month with income, costs or repayments.
- The transfer form can start with a draft that another screen gives it.
- The browser calculates nothing with money.

## Goals / Non-Goals

**Goals:**

- One rule for what is left in a month, which gives exactly today's amounts when nothing is planned.
- Planned money never looks like money that is there.

**Non-Goals:**

- Storing received, moved, expected or left amounts. They follow from plans and entries.
- Connecting a plan to one certain income or transfer.

## Decisions

### 1. Two tables

The next migration adds:

```
planned_income    category_id, currency, month, amount > 0    primary key (category_id, currency, month)
planned_savings   account_id,  currency, month, amount > 0    primary key (account_id, currency, month)
```

Zero is stored as no row, as for assignments. The migration gets the next free number.

*Alternative:* allow income categories in `budget_assignments`. Rejected because every query there means money given to a category, and one forgotten filter would count plans as money.

### 2. What is left

With `C` the current month, all amounts of one currency:

```
base        = balances - available money of all categories, all months     (Ready to Assign of today)
expected(K) = sum of min(max(planned - received, 0), planned) by income category
to_move(K)  = sum of max(planned - moved, 0) by savings account

free(N) = base + positive assignments in months after N
               + sum of expected(K) - to_move(K) for K from C to N

left(M) = the smallest free(N) for N from max(M, C) on
own     = left(C) - expected(C)
ready   = own              when own >= 0
          min(0, left(C))  otherwise
waiting = -own             when own < 0 and left(C) >= 0, otherwise 0
```

Taking the smallest amount of all later months is what reserves money for a month that needs more than it gets. Only months with an assignment or a plan have to be looked at, and the last of them stands for all after it.

Only positive assignments are added back. A negative assignment in a later month returns money that is there already, so it can be used now, as today. Because of that, `free(N)` is never below `base` without plans and equals it after the last month, so `left` and `ready` are both `base`. The randomised test proves this.

These are pure functions on lists of months, with unit tests for each example in the specs.

*Alternative:* add only the income planned for the viewed month. Rejected because money assigned in March would still be missing in December, and the same money could be assigned twice.

### 3. Received and moved

`received` reads income lines of on-budget accounts. `moved` reads the on-budget side of transfers to the account without a category, so the currency and the date are those of the money that leaves. Withdrawals do not lower it, because the reminder asks whether the transfer was made, and the withdrawn money is in the balances anyway.

Transfers with a category are left out, because their money was already set apart in the category. Counting them would set it apart twice. A household that saves through a category keeps doing so and plans nothing for the account.

Plans of archived categories, archived accounts and accounts that got regular repayments are kept but do not count. Restoring the account brings them back.

### 4. Requests

- `GET /budget?month&currentMonth` has these additional fields per currency: `leftToAssign`, `waiting`, `income` and `savings`. The last two have the same form: `planned`, `actual` (received or moved) and `open` (still expected or still to move), as sums and by category or account, with an `average` for each. The averages of expense categories are in a list of their own, `averages`, so that a category that was only used before the budget started still counts as unused.
- `PUT /budget/planned-income` and `PUT /budget/planned-savings` take the same values as an assignment, with `expected`.
- `POST /budget/moves` also takes `currentMonth`, because Ready to Assign as a source may give what is left in that month.
- `copyable` and the `expected` of `POST /budget/copies` have three amounts: assignments, income and savings.

`currentMonth` is required, so that no request guesses it. The web app is the only client.

### 5. Average

The 12 months before the current one, or from the first counted month on when that is later. The first counted month is read by one function that the dashboard also uses. The average is rounded to a hundredth like there. Every row uses the same number of months, so averages can be compared, and a yearly bill gives its monthly part.

The hint is a button beside the field while the user types, and in the form on a phone. In the table it is over the column before the field, so that no row moves while the user clicks on another one. It only fills in the field. Enter, leaving the field and Escape work as before, so a saved amount is not replaced by accident. Showing an average in every row would add a number to each of 20 or more rows.

### 6. The page

The section of savings is called "Savings accounts", because a household can have a group or a category "Savings". The order is income, costs, savings: what comes in, what it is for, what is put aside. On a wide screen, the new sections use the columns of the table: "Planned" is in the column of "Assigned", "Received" or "Moved" in that of "Activity", and "Still expected" or "Still to move" in that of "Available". The headings of the columns are repeated for these sections. Enter goes through all fields in this order.

The summary has "Left to assign in March" first when it differs from "Ready to assign now", and "Waiting for planned income" when there is any. Without plans, it looks as today. What is planned is never red. Only a negative amount is.

`Hide unused categories` becomes `Hide unused`, and keeps its remembered choice.

The link of the reminder gives the transfer form a draft with the account, the amount and today's date. It fills in the from account only when there is just one on-budget account in that currency.

### 7. Protection of existing rules

A category with planned income and an account with planned savings count as used, so deleting is rejected as for assignments, and undoing an import keeps them. The API and the constraints of the database both enforce this. The configuration file does not contain plans, as it does not contain the budget.

## Risks / Trade-offs

- [Two amounts for assigning can confuse] → The second one appears only when plans make a difference, and `docs/budget.md` explains both with one example.
- [At the start of a month, planned income that did not come stops counting, and Ready to Assign becomes negative] → That is the truth about the money. The page says how much too much is assigned.
- [Income that arrives a few days early or late counts in the other month] → Its plan stays expected, or stops at the end of the month. The user corrects the plan. The docs mention a salary around the turn of the month.
- [Tracking accounts such as a flat are listed under savings] → Hiding what is unused removes them. A further kind of account only for this is not worth it.
- [More to read for each request] → The test with 50,000 entries covers it, with the same limit of 200 ms.

## Migration Plan

Install as described in `docs/operations.md`. The migration only adds empty tables. To go back, restore the backup made before the update, because an older version does not start with a newer database.
