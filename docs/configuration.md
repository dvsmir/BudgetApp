# Configuration file

The configuration file is a CSV file with the categories, groups, accounts and keywords of a household. Write one to set up an empty app in one step, or save one to keep a copy or to set up another app. It has no transactions, transfers, value updates, budget, plans, tags or users. A copy of everything is a backup, which [operations](operations.md) describes.

In the section **Configuration file** of the Settings page, **Save configuration** downloads the file `configuration.csv`, and **Load configuration** reads a file. Loading checks the whole file, says how much it creates and changes, and changes the app only after you confirm. What it created is then in the sections above, on the same page.

## Format

The file is text in UTF-8, with commas between the values. In a spreadsheet, save it as "CSV UTF-8". Write a value with a comma between double quotes, such as `"SMITH, JONES"`. Empty lines are skipped.

The first line names the columns, in any order. `Type` and `Name` are required, and the others can be left out. Each other line is one category or one account.

| Column | For | Value |
| --- | --- | --- |
| `Type` | All | `expense` or `income` for a category, `account` for an on-budget account, `tracking` for a tracking account, such as savings, an asset or a loan |
| `Name` | All | The name, at most 100 characters |
| `Group` | Expense categories | The name of its group on the Settings page. Empty for none |
| `Keywords` | All | Words that sort rows of bank statements, separated by semicolons, such as `ALBERT HEIJN; JUMBO`. [Keywords](import.md#keywords) describes how they work. Empty for none |
| `Currency` | Accounts | `EUR`, `USD` or `RUB` |
| `Opening balance` | Accounts | What the account had when you start, such as `1234.56`, without a currency or separators of thousands. Below zero for a debt: `-627.04` |
| `Opening date` | Accounts | The date of the opening balance, such as `2026-01-31` |
| `Number` | Accounts | The IBAN or the bank's own number, with or without spaces. Bank statements find the account by it. Empty for none |
| `Repayments` | Tracking accounts | `yes` when money paid to the account is a regular repayment, such as for a mortgage or a car credit. The dashboard then takes it from what is left of a month. Empty for any other account |
| `Interest` | Tracking accounts with repayments | The part of each repayment that is interest: a percentage and the date it starts, such as `30% 2026-01-01`. Separate several with semicolons. [A mortgage or a credit](import.md#a-mortgage-or-a-credit) describes how it works. Empty for none |

Leave the columns of accounts empty for a category, and `Group` empty for an income category or an account.

Names and types are compared ignoring letter case. An expense category and an income category can have the same name. A category, or an account, can be in the file only once.

## What loading creates

Loading creates each group, category and account that the file names and the app does not have, so there is no need to create groups first. New groups come after the existing ones, and new categories at the end of their group, both in the order of the file. Income categories and accounts are always listed by name.

A new account needs a currency, an opening balance and an opening date. Write `0` for an account that starts empty.

A name with a typing error creates something new instead of changing what you meant. The question before loading says how much is created: when it says "creates 1 category" and you expected none, cancel and look at the names.

## What loading changes

For a category or account that the app has, loading sets:

- its keywords, which replace the ones it has
- the group of an expense category
- the number of an account
- whether a tracking account has regular repayments, and its interest percentages, which replace the ones it has

An empty cell removes what is there: the keywords, the group, the number or the interest percentages, and turns regular repayments off. A column that the file does not have changes nothing, so a file with only `Type`, `Name` and `Keywords` sets only keywords. A file of keywords saved by an earlier version is such a file.

Two accounts can swap their numbers in one file.

## What loading leaves alone

- Categories, groups and accounts that the file does not name, with their keywords. Loading never deletes or archives anything.
- The type, currency, opening balance and opening date of an account that the app has, whatever the file says. Change them on the page of the account.
- Whether a category or account is archived.
- Names. A new name in the file is a new category or account, so rename on the page first.

## Errors

While any line has an error, nothing changes. The page lists each error with its line and column. Correct the file and load it again.

The rules are those of the pages. For example, two accounts cannot have the same number, a category cannot have the same keyword twice, and only a tracking account can have regular repayments, only one with regular repayments can have interest percentages, and the only currencies are the three above. A column with an unknown name is an error too, so that a typing error in it does not go unnoticed.

## What saving writes

The file has all columns, and one line for each category and account that is not archived: expense categories in the order of the Settings page, then income categories, then accounts by name. A group without such a category is not in the file, because each line is a category or an account.

Interest percentages of an account whose regular repayments are turned off are not in the file. Loading leaves them as they are in the app.

Loading the file into the same app again changes nothing.

## Example

This made-up file sets up an empty app with 3 groups, 7 categories and 4 accounts:

```csv configuration
Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number,Repayments,Interest
expense,Groceries,Food,ALBERT HEIJN; JUMBO; LIDL,,,,,,
expense,Delivery,Food,ALBERT HEIJN ONLINE,,,,,,
expense,Rent,Home,,,,,,,
expense,Transport,Going out,NS GROEP; WWW.OVPAY.NL,,,,,,
expense,Gifts,,,,,,,,
income,Gifts,,,,,,,,
income,Salary,,ACME B.V.,,,,,,
account,Credit card,,ICS,EUR,-627.04,2024-12-02,,,
account,Joint EUR,,,EUR,1200.00,2024-12-02,NL91ABNA0417164300,,
tracking,Mortgage,,HYPOTHEEK,EUR,-120000.00,2024-12-02,,yes,30% 2024-12-02; 29.5% 2026-01-01
tracking,Savings,,,EUR,5000.00,2024-12-02,NL02ABNA0123456789,,
```
