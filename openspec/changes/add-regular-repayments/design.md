# Design

## Context

After `keep-transfers-out-of-income`, each amount of an on-budget account goes into one column: income, costs, transfers or opened. The rule does not look at the other account of a transfer.

## Goals / Non-Goals

**Goals:**
- Costs keep their meaning: money that is gone.
- Balance says what is left of the month's income after everything that had to be paid.
- The household decides once per debt, not for each payment.

**Non-Goals:** finding out by itself which debts are regular, and dividing payments.

## Decisions

### 1. A setting of the account

`accounts` gets `repayments INTEGER NOT NULL DEFAULT 0`, which can be 1 only for a tracking account. Changing the type of an unused account to on-budget turns it off. The setting can change at any time and applies to all years, because the dashboard calculates every year from the entries.

*Alternative:* count a transfer when it has a category. Investments need a category in the budget as well, so they would count too, and a forgotten category would make a month wrong without anyone seeing it.

*Alternative:* count every transfer to an account below zero. Money paid back to family would count, and an account that is paid off would change its past.

### 2. Only money that leaves

A transfer line below zero whose other account has the setting goes into `repayments`, as a positive amount like costs. A line above zero from such an account stays in `transfers`: a new loan is neither income nor a negative repayment, which would hide what was paid in that month.

So for each currency and month: funds = funds before + income − costs − repayments + transfers + opened, and balance = income − costs − repayments. The amount counts in the month and the currency of the on-budget account.

### 3. A column of its own and a list per account

Repayments are not added to costs, so both questions can be read from the table. The column is hidden in years without repayments, like Opened. The list by account has the shape of the lists by category, with `accountId` instead of `categoryId`, and is hidden when it is empty. Averages use the same months as the other lists, and a repayment can be the first of them.

### 4. The mortgage: whole payment, interest on the loan

A bank writes one payment without its interest. The documentation recommends recording all of it as a transfer to the loan, which a keyword of the loan account does at import, and entering the interest as a value change of the loan from the bank's overview. The cash flow is right without dividing anything. The interest is then in Investments and interest, not in costs. Dividing the payment into an expense and a transfer keeps working and gives the same balance.

### 5. The configuration file

The column `Repayments` holds `yes` or nothing, and only a line of the type `tracking` can have `yes`. Loading sets it for existing accounts too, like the number, and leaves it alone when the file does not have the column.

## Risks / Trade-offs

- [Someone reads costs and forgets the repayments] → The column is directly beside Costs, and the text below the table says what Balance is.
- [One more column on a phone] → The table scrolls sideways already, and only years with repayments have it.
- [Someone records the interest twice, as an expense and on the loan] → The documentation shows both ways and says to choose one.
