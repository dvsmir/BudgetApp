# configuration-file Specification

## Purpose

Lets a household keep its categories, groups, accounts and keywords in one CSV file outside the app, and set up an app with them in one step, also an empty one.

## Requirements

### Requirement: The configuration file
The configuration file SHALL be a CSV file whose first line names its columns: `Type` and `Name`, and any of `Group`, `Keywords`, `Currency`, `Opening balance`, `Opening date` and `Number`, in any order. Each other line SHALL be one category or account, with the type `expense`, `income`, `account` for an on-budget account or `tracking` for a tracking account. Keywords SHALL be separated by semicolons.

#### Scenario: A category and an account
- **WHEN** a file has the lines `expense,Groceries,Food,ALBERT HEIJN; JUMBO,,,,` and `account,Joint EUR,,,EUR,120.00,2024-12-02,NL91 ABNA 0417 1643 00` under the line of columns
- **THEN** they describe the expense category "Groceries" in the group "Food" with two keywords, and the on-budget account "Joint EUR" in EUR with its opening balance, date and number

#### Scenario: A file of keywords from before
- **WHEN** a file has only the columns Type, Name and Keywords, as saved by an earlier version
- **THEN** it is a configuration file that sets only keywords

### Requirement: Save the configuration
The Settings page SHALL save every category and account that is not archived as a configuration file with all its columns: expense categories in the order of the page with their groups, then income categories, then accounts in the order of the accounts list, each with its keywords, and each account with its currency, type, opening balance and date, and number.

#### Scenario: Set up another app
- **WHEN** a user saves the configuration of an app and loads the file into an empty app
- **THEN** the empty app has the same groups, categories and accounts in the same order, with the same keywords, numbers, currencies, types and opening balances and dates

### Requirement: Loading creates what is missing
Loading a configuration file SHALL create each group, category and account that it names and the app does not have, comparing names ignoring letter case. New groups SHALL follow the existing ones, and new categories SHALL be added at the end of their group, both in the order of the file. A new account MUST have a currency, an opening balance and an opening date in the file.

#### Scenario: An empty app
- **WHEN** a user loads a file with 16 expense categories in 4 groups, 3 income categories and 2 accounts into an app without any
- **THEN** the app has these groups, categories and accounts, in the order of the file, with their keywords and numbers

#### Scenario: A new account without an opening balance
- **WHEN** the file names the account "Credit card", which the app does not have, and leaves its opening balance empty
- **THEN** nothing is loaded, and the page shows the error at that line in the column Opening balance

### Requirement: Loading updates what exists
For a category that exists, loading SHALL set its keywords, and its group when the file has the column Group. For an account that exists, loading SHALL set its keywords and, when the file has the column Number, its number. An empty cell SHALL mean none. The currency, type, opening balance and opening date of an existing account SHALL NOT change, whatever the file says. An archived category or account SHALL stay archived.

#### Scenario: A category moves to another group
- **WHEN** "Groceries" is in the group "Home", and the file puts it in the group "Food" with the keywords "JUMBO" and "LIDL"
- **THEN** "Groceries" is in "Food" with only these keywords, and its entries and budget do not change

#### Scenario: The opening balance of an existing account
- **WHEN** the account "Joint EUR" opens with 120.00, and the file gives it the opening balance 0.00 and a number
- **THEN** "Joint EUR" gets the number, and its opening balance stays 120.00

### Requirement: What the file does not name
Loading SHALL NOT change, archive or delete a category, group or account that the file does not name, and SHALL NOT change its keywords.

#### Scenario: Keywords of another category
- **WHEN** "Pets" has the keyword "PETSHOP", and a user loads a file that does not name "Pets"
- **THEN** "Pets" still has the keyword "PETSHOP"

### Requirement: Check the whole file first
Loading SHALL check every line before it changes anything, and SHALL change nothing while any line has an error. Each error SHALL name its line and, where it has one, its column. A line MUST NOT repeat a category of the same type or an account of an earlier line, and after loading no two accounts MAY have the same number. Names, amounts, dates, numbers and keywords SHALL follow the rules for entering them in the app.

#### Scenario: Two errors
- **WHEN** line 4 has the type "expens", and line 9 gives a new account the currency "GBP"
- **THEN** nothing changes, and the page lists the error of line 4 in the column Type and the error of line 9 in the column Currency

#### Scenario: A number of another account
- **WHEN** the file gives "Savings" the number that the account "Joint EUR" has, and does not name "Joint EUR"
- **THEN** nothing changes, and the page shows the error at the line of "Savings" in the column Number

### Requirement: The question before loading
After a file without errors is chosen, the page SHALL say how many groups, categories and accounts loading creates and how many it changes, and SHALL change nothing until the user confirms. A file that changes nothing SHALL say so and offer nothing to confirm.

#### Scenario: Confirm a load
- **WHEN** a user chooses a file that creates 2 groups and 19 categories and changes 1 account
- **THEN** the page says so, and the app changes only after the user confirms

#### Scenario: The same file again
- **WHEN** a user loads the file that the app just saved
- **THEN** the page says that the file changes nothing

### Requirement: Description of the configuration file
The project's documentation SHALL describe the configuration file: its columns and types, what loading creates, what it changes and what it leaves alone, and a made-up example that loads into an empty app.

#### Scenario: Write a file by hand
- **WHEN** a user writes a configuration file from the documentation alone and loads it into an empty app
- **THEN** it loads without errors

### Requirement: Regular repayments in the file
The configuration file MAY have the column `Repayments`, with `yes` for a tracking account with regular repayments and nothing for any other line. Saving SHALL write it. Loading SHALL set it for new and existing accounts when the file has the column, and MUST NOT change it when the file does not.

#### Scenario: Turn it on for an existing account
- **WHEN** "Mortgage" exists without regular repayments, and a file has its line with `yes` in the column Repayments
- **THEN** loading turns the setting on, and the question before loading counts the account as changed

#### Scenario: A file without the column
- **WHEN** "Mortgage" has regular repayments, and a file names it but does not have the column
- **THEN** the setting stays on

#### Scenario: Another type
- **WHEN** a line of the type `account` or `expense` has `yes` in the column Repayments
- **THEN** nothing is loaded, and the page shows the error at that line in the column Repayments

### Requirement: Interest percentages in the file
The configuration file MAY have the column `Interest`, with the interest percentages of a tracking account with regular repayments, each written as the percentage and its date, separated by semicolons. Saving SHALL write it. Loading SHALL replace the percentages of new and existing accounts when the file has the column, and MUST NOT change them when it does not.

#### Scenario: Save and load
- **WHEN** "Mortgage" has 30% from 2026-01-01 and 29.5% from 2027-01-01, and the configuration is saved and loaded into an empty app
- **THEN** its cell is `30% 2026-01-01; 29.5% 2027-01-01`, and "Mortgage" in the other app has the same percentages

#### Scenario: A file without the column
- **WHEN** "Mortgage" has a percentage, and a file names it but does not have the column
- **THEN** the percentage stays

#### Scenario: Not possible for the line
- **WHEN** a line of a category, an on-budget account or a tracking account without regular repayments has a percentage, or the cell cannot be read
- **THEN** nothing is loaded, and the page shows the error at that line in the column Interest
