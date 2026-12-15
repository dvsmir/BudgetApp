# Import format

The app imports transactions from CSV files in one format of its own, described here. A bank statement, a spreadsheet or any other export is converted into this format first, by hand or by an AI, and then imported on the Import page (Transactions → Import).

This document is written so that it can be handed to an AI together with an export: it says everything needed to write a file that passes the check, apart from choosing the categories.

The import checks the whole file first and saves nothing until the user imports. A file with any error imports nothing. Correct the file and choose it again.

## Example

The accounts must exist in the app before the import. This example needs "Joint EUR" and "Rubles cash", which are budget accounts in euros and rubles, and "Brokerage USD" and "Mortgage", which are tracking accounts.

```csv
Date,Account,Amount,Type,Category,Payee,Note,Tags,Group
2026-03-01,Joint EUR,3200.00,income,Salary,Acme B.V.,March salary,,
2026-03-02,Joint EUR,-42.10,expense,Groceries,Albert Heijn,,,
2026-03-04,Joint EUR,-80.00,expense,Groceries,Lidl,,,S1
2026-03-04,Joint EUR,-25.00,expense,Household,,detergent and sponges,,S1
2026-03-06,Joint EUR,-120.00,expense,Travel,KLM,"Amsterdam to Lisbon, one way",Holiday,
2026-03-08,Joint EUR,35.00,refund,Travel,KLM,seat fee returned,Holiday;Kids,
2026-03-09,Joint EUR,-300.00,transfer,,,cash for the trip,,T1
2026-03-10,Rubles cash,27000,transfer,,,,,T1
2026-03-12,Rubles cash,-1500,expense,Eating out,Кофейня,,,
2026-03-15,Joint EUR,-1250.00,transfer,Housing,,March mortgage payment,,T2
2026-03-15,Mortgage,1250.00,transfer,,,,,T2
2026-03-31,Brokerage USD,10800.00,value,,,,,
```

This file adds:

- an income of 3200.00 and an expense of 42.10 in "Joint EUR";
- one purchase at Lidl of 105.00, split into Groceries and Household (group `S1`);
- a flight with the tag Holiday, and a refund of part of it with the tags Holiday and Kids;
- an exchange of 300.00 EUR into 27000 RUB (group `T1`), which is neither income nor spending;
- a mortgage payment from "Joint EUR" to "Mortgage", spent from the category Housing (group `T2`);
- a value of 10800.00 USD for "Brokerage USD" at the end of March. The difference from its balance on that date is recorded.

## The file

- Text in UTF-8. A byte order mark at the start is allowed. Spreadsheets call this "CSV UTF-8".
- Values separated by commas. A value with a comma, a double quote or a line break is put in double quotes, and a double quote inside it is written twice: `"He said ""hi"", then left"`.
- The first line names the columns. Every other line has as many values as the first.
- Empty lines, and lines with only commas, are ignored.
- At most 50000 rows and 10 MB. Split a larger file by date, and import the parts one after another.
- The order of the rows does not matter.

## Columns

The names of the columns are matched without regard to letter case, in any order. Date, Account, Amount and Type are required. The other columns can be left out. A column with any other name, or a column named twice, is an error.

| Column | Required | What it holds |
| --- | --- | --- |
| Date | yes | The date in the form `2026-03-02`: year, month and day with leading zeros. |
| Account | yes | The name of an account in the app. |
| Amount | yes | The amount in the currency of the account, such as `-1234.56` or `27000`. A dot for decimals, at most two decimals, no thousands separator, no currency sign. Money that leaves the account is below zero. |
| Type | yes | `income`, `expense`, `refund`, `transfer` or `value`, in any letter case. |
| Category | for income, expense and refund | The name of a category. |
| Payee | no | Who was paid or who paid, at most 200 characters. |
| Note | no | Free text, at most 2000 characters. |
| Tags | no | Tag names separated by `;`, such as `Holiday;Kids`. |
| Group | for transfers and splits | Any text of at most 100 characters that the rows of one transfer or one split share, such as `T1`. |

Names of accounts, categories and tags have at most 100 characters. Spaces at the start and end, and repeated spaces, do not count.

## Types

| Type | Amount | Category | Payee | Tags | Group |
| --- | --- | --- | --- | --- | --- |
| `income` | above zero | an income category, required | allowed | none | for a split |
| `expense` | below zero | an expense category, required | allowed | allowed | for a split |
| `refund` | above zero | an expense category, required | allowed | allowed | for a split |
| `transfer` | not zero | see transfers | none | none | required |
| `value` | the value | none | none | none | none |

- **income** is money earned: salary, rent received, interest.
- **expense** is money spent.
- **refund** is money back for an earlier expense. It returns money to the expense category.
- **transfer** is money that moves between two of the household's own accounts, including exchanges between currencies, savings, investments and payments on a loan. It is neither income nor spending.
- **value** states what a tracking account, such as an investment or a property, is worth at the end of a date.

Budget accounts have income, expenses, refunds and transfers. Tracking accounts have only transfers and values.

## Split transactions

One purchase that covers several categories is written as several rows with the same Group. They become one transaction. All rows of a split have the same account and the same date. At most one of them has a payee, or they all have the same one. A split has at most 100 rows. A note on a row of a split belongs to that part. A note on a single row belongs to the transaction.

## Transfers

A transfer is exactly two rows with the same Group:

- in two different accounts;
- one amount below zero, from the account that the money leaves, and one above zero, for the account that receives it;
- in the same currency, both amounts are equal: add a fee as a separate expense;
- between currencies, each amount is in the currency of its account, which gives the rate;
- the dates can differ, for money that arrives a day later;
- no payee and no tags.

The category and the note can be on either row. When both rows have one, they are the same.

A transfer has a category only when it changes what the money is for: between a budget account and a tracking account, such as a mortgage payment or money put into investments, and between budget accounts in different currencies. The category is an expense category. A transfer between two budget accounts in the same currency, or between two tracking accounts, has no category.

## Value rows

A value row is for a tracking account only, and has only Date, Account, Amount and Type. The amount is the value at the end of that date. The import records the difference from the balance of that date, counting the other rows of the file, also those on the same date. A value equal to the balance records nothing.

## Names

Accounts, categories and tags are found by name, without regard to letter case and repeated spaces.

- An account must exist and must not be archived. The import never creates accounts by itself, because the file does not say an account's currency, type or opening balance. When the file names accounts that do not exist, the Import page lists them, and each can be created there: the name comes from the file, the user chooses the currency, the type and the opening balance, and the opening date starts as the first date of its rows. The page then checks the file again. For a misspelled name, correct the file instead.
- A category or tag that does not exist is created by the import, and the check lists them before anything is saved. Income rows create income categories. Expense, refund and transfer rows create expense categories, outside any group of the budget.
- An archived category or tag is an error. Restore it in the app, or use another one.

## Possible duplicates

The check marks a transaction of the file as a possible duplicate when the app already has one in the same account with the same date, the same total and the same payee, regardless of letter case. A transfer is a possible duplicate when the app has one between the same accounts with the same dates and amounts. Each existing transaction matches only one of the file.

Possible duplicates are skipped, unless the user includes them on the Import page. So a file that overlaps an earlier one can be imported again: only what is new is added.

## Errors

The check shows every error at its line and column. The ones met most often when converting:

| Message | Cause |
| --- | --- |
| Write the date as 2026-03-02. | Another date form, such as `02-03-2026` or `2/3/26`. |
| Write the amount like -1234.56: a dot for decimals, no thousands separator and no currency. | `1.234,56`, `1,234.56` or `€5.00`. |
| An expense is below zero. | An expense written as a positive amount. Income and refunds are above zero. |
| There is no account with this name. | The account does not exist in the app, or its name is spelled differently. Create it on the Import page, or correct the name. |
| This is a tracking account. … | Income, an expense or a refund in a tracking account: use a transfer or a value instead. |
| Enter a category. | An income, expense or refund row without a category. |
| A transfer needs two rows with this group. | A transfer whose other side is missing, or has another group. |
| A transfer has two rows, but 3 rows have this group. | Two transfers share a group. Each transfer needs its own. |
| In one currency, both rows of a transfer have the same amount. … | A fee was included in one side. |

## Converting another export

- Write one row per transaction, and two rows per transfer.
- Keep the sign of the bank: money out is below zero.
- Name the account of each row as it is called in the app. A bank statement usually covers one account.
- Payments between the household's own accounts are transfers, not income and expenses. Find both sides, in the same or in another export, and give them the same group.
- Leave out balances, card numbers and booking codes. Put what helps to recognise the transaction in the Payee and the Note.
