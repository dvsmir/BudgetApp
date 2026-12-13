# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What v1 provides:

- `transaction_lines` has the kind, the signed amount and the category of every income, expense and refund. `transfers.category_id` has the category of an exchange or a transfer to or from a tracking account. No entry has to change for budgeting.
- All entries are written by the `ledger` module. Balances and totals are always calculated and never stored.
- Writing uses one connection, so two changes never run at the same time.
- The category filter looks only at lines, so it does not find transfers.
- The first version is in use with real data.

## Goals / Non-Goals

**Goals:**

- Make it impossible for the budget and the account balances to disagree.
- Keep a change to an old entry as simple as it is now, with no months to close or recalculate.

**Non-Goals:**

- Caching budget amounts. A few thousand entries a year do not need it.
- Budget rules in the browser. It shows what the service calculates.

## Decisions

### 1. Store only assignments and calculate the rest

For a category `k`, currency `c` and month `m`, with the first budget month `S`:

```
activity(k, c, m)  = expense and refund lines of k
                   + sides of transfers with category k
                     (only on-budget accounts in c, dated in m)
available(k, c, m) = SUM over S..m of assigned + activity
ready(c)           = balances of on-budget accounts in c
                   - SUM over k of available(k, c, all months)
```

The balances include every expense and every categorised transfer, and so does `available`, so they cancel out. What remains is income, opening balances, transfers without a category and everything before `S`, minus everything assigned. This gives the required behavior without special cases:

- An expense or an exchange with a category does not change Ready to Assign.
- A transfer between two on-budget accounts in one currency adds up to zero.
- Entries before `S` count only in the balances.
- Overspending carries over, because it is part of the sum.

`spending` and `moved` are returned separately, and activity is their sum.

A new `budget` module does this with one query that groups by category, currency and month. Balances and movements are read in one database transaction, so the numbers always fit together.

*Alternative:* store the available amount per month. Rejected because every change to an old entry would have to update all later months, and a missed update would show wrong money.
*Alternative:* reset overspending at the end of a month and take it out of Ready to Assign. Rejected because money would change without anyone doing it, and the category that caused it would no longer be visible.

### 2. Entries dated in the future count now

Account balances already include entries with a future date, and Ready to Assign follows them. A category's activity belongs to the month of its date.

*Alternative:* ignore future entries until their date. Rejected because the budget would then not match the balances on the accounts screen.

### 3. Tables

```
budget_assignments  category_id, currency, month, amount
                    primary key (category_id, currency, month)
budget_settings     id = 1, first_month
category_groups     id, name, name_key, position, version
categories          + group_id?, position
```

- A month is text such as `2026-12`. Text order is date order, and the month of an entry is the first seven characters of its date.
- An amount of zero is stored as no row, so "no assignment" has one form.
- The database checks that the amount is not zero, the form of the month, and that only expense categories have a group. The consistency check also verifies that assignments belong to expense categories and that none is before the first month.
- There is one first month for all currencies, because the household starts budgeting once.

The migration puts existing expense categories in alphabetical order, without a group.

### 4. API

| Request | Use |
|---|---|
| `GET /budget?month=2026-12` | First month, and per currency: Ready to Assign, assigned in later months, overspent, what can be copied, and the amounts per category |
| `PUT /budget/first-month` | Choose or change the first month |
| `PUT /budget/assignments` | Set the amount for a category, currency and month |
| `POST /budget/moves` | Move money. A missing `from` or `to` means Ready to Assign |
| `POST /budget/copies` | Copy the previous month for a currency |
| `GET`, `POST /category-groups`, `PATCH`, `DELETE /category-groups/{id}` | Groups |

- `GET /budget` returns all currencies at once, because the screen shows every Ready to Assign amount.
- For a month before the first one, the response has the first month and no currencies, and the screen goes to the first month.
- The browser sends the month. The service does not decide what "today" is, so its time zone does not matter.
- Categories are referred to by id. Names, groups and order come from `GET /categories`, as on all other screens.

### 5. Protect assignments by their previous value

Accounts and entries use a version number. An assignment often has no row yet, so a change sends the amount that the user saw as `expected`. If the stored amount differs, the answer is 409 `version_conflict`, the same as elsewhere. The first month and the total to copy work the same way.

A move needs no expected value. It changes both assignments by the same amount, whatever they are, and is refused if the source has too little at that moment.

### 6. A move changes two assignments

Moving 20.00 from one category to another lowers one assignment of that month by 20.00 and raises the other. The assigned amount becomes negative if the money came from an earlier month. With Ready to Assign on one side, only one assignment changes.

There is no list of moves. Copying a month therefore copies the result after moves. It skips negative amounts, because they only correct money carried over.

"More than the source has" is checked against the viewed month for a category and against the current amount for Ready to Assign. Setting an assignment directly is not limited, because income can be corrected at any time and the negative amount is shown clearly.

This also settles an open point from v1: an exchange has one category, even if the money was for several. The user can now move money to one category before the exchange and divide it afterwards.

### 7. Groups and order

`PATCH /categories/{id}` accepts `groupId` (or `null` for none) and `position` in the group. `PATCH /category-groups/{id}` accepts `name` and `position`. The service numbers the others again in the same database transaction, without changing their versions.

On the screen, each row has buttons to move it up or down and a choice of group. They work with touch, mouse and keyboard and need no library.

*Alternative:* drag and drop. Rejected because it conflicts with scrolling on a phone and would need a keyboard alternative anyway.

### 8. Archiving and deleting

Archiving calculates the available amount per currency over all months, inside the writing transaction, and refuses with the amounts in the message. The error code is `has_money`.

An old expense can still be changed after its category was archived, which can leave an amount behind. The budget lists archived categories with any amount other than zero, so this stays visible. The user restores the category to correct it.

### 9. Filters that match the budget

The category filter also finds the sides of categorised transfers in on-budget accounts, and entries can be filtered by currency. The same filter builds the list and the totals. The totals still select lines by kind, so transfers cannot become spending. The link from an activity amount uses category, currency and month, and a test compares the sum of the listed amounts with the activity.

### 10. Screens

```
 < December 2026 >
 EUR 100.00 | RUB 0.00              currency, with Ready to Assign
 Ready to assign            100.00
 Overspent                   20.00  only when there is any
 Assigned in later months    60.00  only when there is any

 FOOD                       320.00
   Groceries                340.00  available
   assigned 400.00 · activity -60.00
   Going out                -20.00  Overspent  [Cover]
   assigned 50.00 · activity -70.00
 SAVINGS                    800.00
   Savings                  800.00
   from November 1500.00 · assigned 300.00 · activity -1000.00

 [Copy November]  [Hide unused]
```

- On a phone, each category has its available amount on the first line and the other amounts below it. The amount from the previous month is left out when it is zero. On a wide screen, the same data is a table with the four amounts in columns.
- Selecting the assigned amount opens a field in that place. Selecting the available amount opens the form to move money, filled in to cover the category when it is overspent.
- Month and currency are part of the address, as with the filters of the entry list. The choice to hide unused categories is stored in the browser.
- Overspent and negative amounts are marked with a word and not only with a color.

The transaction screen shows what is available next to the category of each expense line. It uses `GET /budget` for the month of the entry and does not subtract the amount being typed, so the browser still calculates no budget amounts.

Navigation on a phone has room for five items: Budget, Entries, Add, Accounts and More, which leads to Categories and Tags. A wide screen shows all of them. The budget is at `/`, and entries move to `/entries`.

### 11. Keep tests away from the real app

The browser tests currently use the image name `budgetapp`, which is also the name of the household's image. They will use `budgetapp:test`. Container, volume and port are separate already.

## Risks / Trade-offs

- [Calculating everything on each view could become slow] → Entries are grouped in one query. A test with 50,000 entries must answer in less than 200 ms.
- [Ready to Assign looks larger than it is while a category is overspent] → The overspent amount is shown next to it, with a direct way to cover it.
- [Overspending in an earlier month stays visible for a long time if nobody covers it] → Intended. It can be covered in any later month.
- [Moving the first month earlier makes old spending count against categories] → The screen explains this before the change, and it can be changed back.
- [Existing scripts or bookmarks use `/` for entries] → Only the two users are affected.

## Migration Plan

1. Upgrade as described in `docs/operations.md`: keep the v1 image as `budgetapp:previous`, build the new one and replace the container. The service makes a backup and then migrates the database.
2. The ledger works as before until someone chooses the first budget month.
3. To go back, restore that backup and start `budgetapp:previous`. Entries added after the upgrade are lost.

An automated check upgrades data created by the v1 image and compares balances and totals.
