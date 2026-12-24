# Import format

The app imports transactions from CSV files in one format of its own, described here. A bank statement, a spreadsheet or any other export is converted into this format first, by hand or by an AI, and then imported on the Import page (Transactions → Import). Statements of ABN AMRO in MT940 are imported as they are. The last section, [MT940 from ABN AMRO](#mt940-from-abn-amro), describes how.

This document is written so that it can be handed to an AI together with an export: it says everything needed to write a file that passes the check, apart from choosing the categories.

The import checks the whole file first and saves nothing until the user imports. A file with any error imports nothing. Correct the file and choose it again. Categories and tags can also be changed on the Import page, as [Changing categories on the Import page](#changing-categories-on-the-import-page) describes.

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
2026-03-31,Brokerage USD,40.00,dividend,,Broker,first quarter,,
2026-03-31,Brokerage USD,10800.00,value,,,Statement of March,,
```

This file adds:

- an income of 3200.00 and an expense of 42.10 in "Joint EUR";
- one purchase at Lidl of 105.00, split into Groceries and Household (group `S1`);
- a flight with the tag Holiday, and a refund of part of it with the tags Holiday and Kids;
- an exchange of 300.00 EUR into 27000 RUB (group `T1`), which is neither income nor spending;
- a mortgage payment from "Joint EUR" to "Mortgage", spent from the category Housing (group `T2`);
- a dividend of 40.00 USD in "Brokerage USD", which is not income;
- a value of 10800.00 USD for "Brokerage USD" at the end of March, with a note. The difference from its balance on that date, after the dividend, is recorded as a market change.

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
| Type | yes | `income`, `expense`, `refund`, `transfer`, `value`, `interest`, `dividend`, `costs` or `change`, in any letter case. |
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
| `interest` | not zero | none | allowed | none | none |
| `dividend` | above zero | none | allowed | none | none |
| `costs` | not zero | none | allowed | none | none |
| `change` | not zero | none | allowed | none | none |

- **income** is money earned: salary, rent received, interest paid into a budget account.
- **expense** is money spent.
- **refund** is money back for an earlier expense. It returns money to the expense category.
- **transfer** is money that moves between two of the household's own accounts, including exchanges between currencies, savings, investments and payments on a loan. It is neither income nor spending.
- **value** states what a tracking account, such as an investment or a property, is worth at the end of a date.
- **interest**, **dividend**, **costs** and **change** are what a tracking account changed by, and why: interest on savings or on a loan, a dividend of stocks, the costs of the bank or the broker, and a market change.

Every row may have a note. Budget accounts have income, expenses, refunds and transfers. Tracking accounts have transfers, values and value changes.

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

### A mortgage or a credit

A bank writes one payment that is partly interest and partly repayment, without saying how much of each. There are two ways to record it. Choose one for each loan, or the interest counts twice.

- **The whole payment is a transfer** to the tracking account of the loan. This is the simplest. Give that account a [keyword](#keywords) such as `HYPOTHEEK`, and turn on **Regular repayments** on its page. The dashboard then shows the payments in the column Repayments and takes them from what is left of the month. The interest is then calculated, or recorded by hand, as described below. It is under "Why wealth changed" as interest on debts.
- **The payment is divided** into an expense for the interest and a transfer for the rest. Then the interest is in Costs. This needs the amounts of every payment.

When the whole payment is a transfer, enter the part that is interest as a percentage on the page of the account, with the date it starts. With 30%, a payment of 1000.00 has 300.00 of interest and lowers the debt by 700.00. The app calculates this for every payment from a budget account and saves only the payment itself. The page lists the payments with their interest.

- **A new percentage.** The part that is interest falls over the years. Add a percentage from a new date, and earlier payments stay as they are. Changing a percentage changes all payments that it is valid for.
- **A yearly correction.** The percentage is an estimate. When the bank sends its overview, state the value of the account on that date with the reason interest. The difference is recorded.
- **An extra repayment** has no interest, but the app calculates it like any other. Record the interest that it calculated as a change above zero with the reason interest, or leave it to the yearly correction.
- **Interest by hand.** Without a percentage, record the interest from the bank's overview, as an `interest` row below zero or on the page of the account. With one, both count. When you enter a percentage for a time that already has interest by hand, the page says so: delete what it replaces.

The balance of a month is the same in both ways. Leave regular repayments off for a loan that you pay back when you can, such as one from family, and for investments: those payments are transfers, which do not lower the balance.

## Value rows

A value row is for a tracking account only, and has only Date, Account, Amount, Type and an optional Note. The amount is the value at the end of that date. The import records the difference from the balance of that date as a market change, counting the other rows of the file, also those on the same date. A value equal to the balance records nothing.

## Value changes

A row of the type `interest`, `dividend`, `costs` or `change` records a value update of its amount in a tracking account, with that reason: `change` is a market change. Use them when a statement says what changed, such as `2026-12-31,Savings,12.34,interest,,ABN AMRO,,,`, and a value row when it only says what the account is worth.

- The amount is not zero, and a dividend is above zero. Interest on a loan is below zero, because it adds to the debt.
- A payee and a note are allowed. A category, tags and a group are not.
- In a budget account these rows are errors: interest and dividends paid there are income, and costs are an expense.
- A value row on the same date counts them, so `interest` of 12.34 and a value row for the end of that day record the interest and the rest of the difference.

None of them is income or spending. The dashboard shows them under "Why wealth changed".

## Names

Accounts, categories and tags are found by name, without regard to letter case and repeated spaces.

- An account must exist and must not be archived. The import never creates accounts by itself, because the file does not say an account's currency, type or opening balance. When the file names accounts that do not exist, the Import page lists them, and each can be created there: the name comes from the file, the user chooses the currency, the type and the opening balance, and the opening date starts as the first date of its rows. The page then checks the file again. For a misspelled name, correct the file instead.
- A category or tag that does not exist is created by the import, and the check lists them before anything is saved. Income rows create income categories. Expense, refund and transfer rows create expense categories, outside any group of the budget.
- An archived category or tag is an error. Restore it in the app, or use another one.

## Possible duplicates

The check marks a transaction of the file as a possible duplicate when the app already has one in the same account with the same date, the same total and the same payee, regardless of letter case. A transfer is a possible duplicate when the app has one between the same accounts with the same dates and amounts. A value change is a possible duplicate when the account already has a value update with the same date, amount and payee, whatever its reason, so interest that was corrected to a dividend is still found. Each existing transaction or value update matches only one row of the file. Value rows are never duplicates, because a value equal to the balance records nothing.

Possible duplicates are skipped, unless the user includes them on the Import page. So a file that overlaps an earlier one can be imported again: only what is new is added.

## Errors

The check shows every error at its line and column. A row with an error is marked as a whole, with its line number in red, and the cell of each error carries its message.

The message above the summary lists the lines of the rows with errors, such as "3 rows have errors: lines 12, 450 and 590." With more than 10, it lists the first 10 and says how many more there are. For a statement, it also says how they are solved: choose a category for each row without one, create the missing accounts below, or save the rows as CSV, correct them and choose that file. Choose a line number to go to its row: the page shows the rows up to it, also beyond the first 200, and switches to all rows of all accounts if the filters would hide it. **Show only these** shows only the rows with errors, of every account. The list follows each new check, so an error fixed on the page drops out of it.

The ones met most often when converting:

| Message | Cause |
| --- | --- |
| Write the date as 2026-03-02. | Another date form, such as `02-03-2026` or `2/3/26`. |
| Write the amount like -1234.56: a dot for decimals, no thousands separator and no currency. | `1.234,56`, `1,234.56` or `€5.00`. |
| An expense is below zero. | An expense written as a positive amount. Income and refunds are above zero. |
| There is no account with this name. | The account does not exist in the app, or its name is spelled differently. Create it on the Import page, or correct the name. |
| This is a tracking account. … | Income, an expense or a refund in a tracking account: use a transfer, a value or a value change instead. |
| Interest and dividends in an on-budget account are income. | A value change in a budget account: use income, or the costs as an expense. |
| A dividend is above zero. | A dividend written as money out. Use `costs` for what the broker charged. |
| Enter a category. | An income, expense or refund row without a category. |
| Choose a category. | A row of a statement without history. Choose its category on the Import page. |
| A transfer needs two rows with this group. | A transfer whose other side is missing, or has another group. |
| A transfer has two rows, but 3 rows have this group. | Two transfers share a group. Each transfer needs its own. |
| In one currency, both rows of a transfer have the same amount. … | A fee was included in one side. |

## Changing categories on the Import page

Before importing, the category and tags of a row can be changed on the Import page, for a CSV file and for an MT940 statement alike, and the reason of a value change. Choose the Category, the Tags or, for a value change, the Type of a row in the table. An editor opens below the row. Nothing else of a row can be changed there: correct the date, account, amount, payee, note or group in the file.

- **Money out** gets an expense category, and an expense or a refund gets tags.
- **Money in** is income or a refund, such as money back from a shop. Income offers only income categories. Choose Refund above the category to get the expense categories instead. The row changes when a category is chosen, and a new category gets the type that is selected. Income has no tags, so they are removed when a refund becomes income.
- **A transfer** gets an expense category, or none, only where a transfer can have one: between a budget account and a tracking account, or between budget accounts in two currencies. Value rows keep what the file says.
- **A value change** gets a reason: interest, dividend, costs or market change, which becomes its type. A dividend is only offered for money in.
- **New names.** A category or tag that does not exist can be typed in. It is not created then: the check lists it with the other new names, the import creates it, and undoing the import deletes it again when nothing else uses it. A name that exists in other letter case is that one.
- **The same payee.** After a category is chosen for a row, the page offers to apply it to the other rows with the same payee that were not changed by hand, such as every "ALBERT HEIJN" row. Payees are compared by their letters only, as learning compares them, and the offer says how many rows it changes. Money out is left out when the category is an income category, and so are transfers. A reason is offered for the other value changes of the payee that it fits.
- **Checking again.** Each change checks the file again, without saving anything, so a category that is archived can be fixed on the page. Changes made while a check runs wait for it and are checked together.
- **Changed cells** are marked with the file's own value. **Undo change** brings back the file's value of one row, and **Undo all changes** of all rows.
- **Keeping changes.** The changes are kept only on the page. It asks before they are dropped by leaving the page, closing the tab or choosing another file. Showing only some rows keeps them. **Save as CSV** writes the rows with the changes.

## Converting another export

- Write one row per transaction, and two rows per transfer.
- Keep the sign of the bank: money out is below zero.
- Name the account of each row as it is called in the app. A bank statement usually covers one account.
- Payments between the household's own accounts are transfers, not income and expenses. Find both sides, in the same or in another export, and give them the same group.
- Leave out balances, card numbers and booking codes. Put what helps to recognise the transaction in the Payee and the Note.

## MT940 from ABN AMRO

In ABN AMRO's internet banking, download the transactions of an account in the format MT940. The file ends in `.STA` and holds one statement per day. Choose it on the Import page like a CSV file. The page recognises MT940 by its content, not by its name, and reads it in UTF-8 or in Windows-1252. The page turns each entry into a row of the CSV format above, and then checks those rows as it checks a CSV file. Everything in this document applies to them.

### The account of a statement

Each account has an optional **bank account number**, on its page, which opens from the Settings page. A statement belongs to the account with its number. An IBAN and the bank's own number of the account are the same: `NL91 ABNA 0417 1643 00` and `417164300` both match a statement with `:25:417164300`. Spaces, dots and letter case do not count. Two accounts cannot have one number.

When no account has the number, the Import page lists the number with its currency, its rows and the opening balance of the earliest statement. **Create account** creates an account with that number. Its name and type are for you to choose. Its currency, opening balance and opening date come from the statement, so that the balances of the app and the bank agree. **Use for an account** gives the number to an account in that currency that has none yet. Then the page checks the file again.

A statement in another currency than its account's is an error, and so is a statement of an archived account.

### Payee and note

The description of each entry gives the payee and the note. For a transfer or a direct debit, the payee is the name of the other party and the note is its description. ABN AMRO writes these in two layouts, a newer one with `/NAME/` and an older one with `NAAM:`, and both are read, with the other party's IBAN. For a card payment, the payee is the shop and the note is its place. For the bank's own costs, the payee is the bank and the note lists what it charged. Card numbers, references and booking codes are left out.

ABN AMRO wraps long descriptions at a fixed width, also inside words, and drops a space that falls on the wrap. So a name can read "AMAZONEU SARL". It reads the same way every time, so learning and duplicates still work. You can rename the payee of a transaction afterwards.

### Type and category

A statement does not say what money was for. The check decides each row of an on-budget account in this order:

1. The other party's IBAN is the number of another account in the app: a transfer, as [Transfers between own accounts](#transfers-between-own-accounts) describes.
2. A [keyword](#keywords) of a category or an account matches the payee or the note.
3. The history of the payee, as below.
4. Otherwise the row is left without a category, for you to choose.

With history, a row gets the type and the category of the latest transaction in the app with the same payee. Payees count as the same when they differ only in letter case, digits and punctuation: "ALBERT HEIJN 1234" and "Albert Heijn 5678" are one payee.

- Money out becomes an expense in the category of that transaction's largest expense.
- Money in becomes income in its income category, or a refund in its expense category when the payee is one you pay, such as a shop that returns money.
- A category that is archived, or is "To sort", which earlier versions of the app used, is skipped, and the transaction before it counts.

A row whose payee has no usable history, or that has no payee, is an expense or income **without a category**. It does not go to a category "To sort", and the import creates no category for it. Until it gets one, it has the error "Choose a category.", and the file cannot be imported. Choose its category on the Import page, as [Changing categories on the Import page](#changing-categories-on-the-import-page) describes: the offer for the same payee sorts every visit to a shop at once. The next import learns from what you chose, so fewer rows wait each time.

A row that is skipped as a possible duplicate needs no category, so statements that overlap do not ask twice. Include it, and it needs one like any other row. **Save as CSV** writes a row without a category with an empty Category, which is the error "Enter a category." in the CSV file.

### Keywords

Keywords sort the rows of statements by what their payee or note says, before history. Give them to a category with **Edit** on the Settings page, and to an account on its page, which opens from there, one per line.

- A keyword matches when it starts a word of the payee or of the note, ignoring letter case. A word starts at the beginning of the text or after a character that is not a letter or a digit. "AMAZON" matches "AMAZONPAYMENTS EUROPE" and "www.amazon.nl", but "AVIA" does not match "STRAWBERRYAVIA".
- A keyword of several words matches them in a row, with any number of spaces between them: "ALBERT HEIJN" matches "ALBERT  HEIJN 1234".
- The keywords of an expense category sort money out into it, and those of an income category money in. A keyword of an expense category does not make money in a refund: the tax office that you pay can also pay you back.
- The keywords of an account make a row a transfer with that account, in both directions, as if the row had the account's IBAN. "ICS" on the account "Credit card" makes paying the card's bill a transfer instead of an expense. The keywords of the statement's own account are not used.
- When several keywords match, the longest one decides: "ALBERT HEIJN ONLINE" of "Delivery" comes before "ALBERT HEIJN" of "Groceries". Between keywords of the same length, categories come first in the order of the Settings page, then accounts.
- A keyword is at most 100 characters and has no semicolon. A category or account cannot have the same keyword twice, ignoring letter case and repeated spaces, but several can share one.

Keywords apply only to statements of on-budget accounts. A statement of a tracking account, a CSV file, an archived category or account, and a row that the IBAN makes a transfer do not use them.

On the Import page, a row that a keyword sorted says "by keyword “ALBERT HEIJN”" under its category, and your own choice for a row always wins. After you choose a category for money in or out, the editor offers **Add a keyword**, filled in with the payee without the digits and signs at its end. Shorten it to the part that names the payee, such as "JUMBO" from "JUMBO AMSTELVEEN BUITE", and add it: the file is checked again, and every row of money out with that word that you did not change follows.

To keep your keywords outside the app, or to set up another app with them, save and load the [configuration file](configuration.md). It has the keywords together with the categories, groups and accounts they belong to.

### Statements of tracking accounts

A statement of a tracking account, such as a savings account or a loan, has no income or expenses. An entry that is not a transfer between own accounts becomes a value change: `interest` for money in and `costs` for money out, with the payee and note read as for other entries, and no category.

When the same account has a value update with the same payee, compared as for categories, the reason of the latest one that fits the amount is used instead: a broker whose payout was corrected to a dividend once pays dividends from then on. Market changes are not learned, because a bank does not write them, and only the same account counts, because the same bank pays interest on savings and charges it on a loan. The reason can be changed on the Import page.

An entry of a tracking account is a possible duplicate under the rule for value changes, so statements that overlap find each other's interest and costs.

### Transfers between own accounts

An entry whose other party's IBAN is the number of another account in the app is a transfer with that account, not income or an expense. When the file also holds the statement of that account, the two sides are paired: the opposite amount, at most 5 days apart, the nearest date first. Otherwise the check adds the other side in the other account, with the same date and the line of the entry, and marks it "added: other side of the transfer". Both accounts must then have the same currency.

A transfer gets the category of the latest transfer between the same two accounts, when such a transfer can have one. Give a transfer to a loan or an asset a category once, and later ones follow it.

When the statement of the other account comes later, the transfer is already there. Its entry is then a possible duplicate: an existing transfer between the same accounts with the same amount, whose date in the statement's account is at most 5 days away. Statements that overlap find each other's entries as possible duplicates too, as for CSV.

### The bank's balance

For each account, the summary shows the closing balance of its latest statement in the file, and whether the account would have the same balance at the end of that date after the import. A difference means that the app misses transactions before the statement, or has some that the bank does not. It does not stop the import.

### Saving as CSV

**Save as CSV** writes the rows of the check as a CSV file in the format above, with the categories and tags changed on the page, and without the possible duplicates that are skipped. Change anything else in a spreadsheet, and import that file instead. Without further changes, it imports the same transactions as the statement.

### Example

This made-up file is a statement of "Joint EUR", whose number is `NL91 ABNA 0417 1643 00`. The app also has "Savings", whose number is `NL02 ABNA 0123 4567 89`.

```mt940
ABNANL2A
940
ABNANL2A
:20:ABN AMRO BANK NV
:25:417164300
:28:00001/1
:60F:C241202EUR120,00
:61:2412031203D42,1N426NONREF
:86:BEA, GOOGLE PAY                  ALBERT HEIJN 1234,PAS123
NR:AB123456, 03.12.24/14:33      AMSTERDAM
:61:2412031203D500,NTRFNONREF
:86:/TRTP/SEPA OVERBOEKING/IBAN/NL02ABNA0123456789/BIC/ABNANL2A/NAME/J DE V
RIES/REMI/Saving/EREF/NOTPROVIDED
:61:2412041204C1000,N658NONREF
:86:/TRTP/SEPA OVERBOEKING/IBAN/NL44RABO0987654321/BIC/RABONL2U/NAME/ACME B
.V./REMI/Salary December/EREF/NOTPROVIDED
:61:2412041204D3,95N526NONREF
:86:ABN AMRO BANK N.V.               BASISPAKKET BETALEN         3,95
:62F:C241204EUR573,95
-
```

Without history, it becomes these rows:

```csv
Date,Account,Amount,Type,Category,Payee,Note,Tags,Group
2024-12-03,Joint EUR,-42.10,expense,,ALBERT HEIJN 1234,AMSTERDAM,,
2024-12-03,Joint EUR,-500.00,transfer,,,Saving,,T11
2024-12-03,Savings,500.00,transfer,,,,,T11
2024-12-04,Joint EUR,1000.00,income,,ACME B.V.,Salary December,,
2024-12-04,Joint EUR,-3.95,expense,,ABN AMRO BANK N.V.,"BASISPAKKET BETALEN 3,95",,
```

The third row is the added side of the transfer to "Savings". The other three wait for a category, which is chosen on the Import page. With an opening balance of 120.00 on 2024-12-02, "Joint EUR" has 573.95 after the import, which matches the bank.
