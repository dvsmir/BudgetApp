# Design

## Context

The file of keywords lives in `server/src/keywords.rs`: `save_keywords` and `load_keywords` behind `GET`/`POST /keywords/csv`, and `read()`, which checks every line against the categories and accounts that exist and returns `LineError`s (line, column, message). Loading replaces all keywords in one transaction and bumps the versions of the owners whose keywords change. The Categories page has the section **Keywords** (`web/src/keywords.tsx`, `KeywordsFile`) with Save, Load, the question and the errors per line.

Creating things already has its rules in one place each: `text::name` for names, `categories::insert` for a category with its group and position, `category_groups` for groups and their order, `add_account` for an account with its number (`bank_number::normalise`) and its opening balance (`ledger::add_opening`), and `keywords::clean_list` for keywords.

## Goals / Non-Goals

**Goals:**
- One module that reads, checks, saves and loads the configuration file, using the existing rules for names, groups, amounts, dates, numbers and keywords, so that a file cannot create what the pages could not.
- One transaction for a load, and the same check for the question and for the load itself.

**Non-Goals:**
- Tags, budgets, transactions, users and value updates are not in the file.
- No renaming, archiving or deleting through the file. A name that differs is a new category or account.
- No other format than CSV, and no merge of two files.

## Decisions

### 1. A module `configuration.rs` takes the file over from `keywords.rs`

`keywords.rs` keeps keywords themselves: cleaning, `replace`, and the matchers of imports. The new module owns the file: the columns, reading, checking, the plan of a load, applying it, and saving. The routes become `GET /configuration/csv`, which answers `{ content }`, and `POST /configuration/csv` with `{ content, apply }`, which answers `ConfigurationLoad { errors, created: { groups, categories, accounts }, changed, applied }`. The old routes are removed, not kept as aliases: the web app is the only client.

*Alternative:* extend `/keywords/csv`. Rejected, because the name would no longer say what the file holds.

### 2. Check, then plan, then apply

Reading the file gives rows by line. Checking them against a snapshot of the database gives either errors or a plan: groups to create, categories to create, accounts to create, and changes of existing categories (keywords, group) and accounts (keywords, number). The question counts the plan: each category or account with any change counts once in `changed`. With `apply: true`, the same reading, checking and planning runs again inside the write transaction, and the plan is applied there. So a file checked earlier cannot apply against data that changed since.

*Alternative:* send the plan to the browser and apply what comes back. Rejected, because the browser would then decide what changes.

### 3. Columns by name

The first line names the columns, in any order, ignoring letter case and spaces around them. `Type` and `Name` are required. A column that the file lacks changes nothing. An empty cell in a column that the file has means none: no group, no keywords, no number. So a file of keywords from before, with Type, Name and Keywords, loads and only sets keywords, and the error "The first line names the columns Type, Name and Keywords." becomes one that lists the known columns. An unknown column is an error, so that a typo such as `Nummer` does not pass unnoticed.

### 4. Types and matching

`expense` and `income` are categories, `account` an on-budget account and `tracking` a tracking account. Names match ignoring letter case, as names are unique. A category matches only its own type, so "Gifts" can be an expense and an income category. For an existing account, `account` and `tracking` match either type, and the type, currency, opening balance and date of the file are ignored there, as decided. The cells are still checked when they are filled, so a wrong value is an error even when it would be ignored.

### 5. What a load creates, and in which order

Groups first: each group that a row names and the app does not have, in the order of its first row, after the existing groups. Then categories in the order of the file, each at the end of its group through `categories::insert`. Then accounts through an `accounts::insert` taken out of `add_account`, with the opening balance written by the user who loads. Then keywords through `keywords::replace`. A group in the row of an income category or an account is an error, as groups are for expense categories only.

### 6. Numbers are checked after the plan

A number is checked with `bank_number::normalise`. Uniqueness is checked against the accounts as they would be after the load: the numbers of accounts that the file does not name, and those that the file gives. So two accounts can swap numbers in one file, and a number that another account keeps is an error at the line that gives it.

### 7. Saving

Saving writes the columns `Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number`: expense categories in the order of the Categories page with their group, then income categories, then accounts that are not archived in the order of the accounts list, by name. Amounts are written as the API writes them, such as `-627.04`, dates as `2024-12-02`, keywords joined by `"; "`, and numbers as stored, without spaces.

### 8. The page

The section at the bottom of the Categories page becomes **Configuration**, with **Save configuration**, which downloads `configuration.csv`, and **Load configuration**. The question says, for example, "Loading configuration.csv creates 2 groups, 19 categories and 1 account, and changes 1 category or account." Errors are listed by line and column as now.

## Risks / Trade-offs

- [A typo in a name creates a second category instead of failing] → The question counts what is created, so "creates 1 category" where none was expected shows it before anything changes. Names keep their case-insensitive match.
- [A load creates an opening balance on a date that is wrong] → Only new accounts get one, and the account page can correct it, as for any account.
- [Loading a file of keywords no longer clears the keywords of others] → Accepted as decided. The docs say how to clear them: name the category or account with an empty Keywords cell.
- [A large file] → The limit of 1 MB stays. A household has tens of lines.

## Migration Plan

No change to the database. Deploy as any upgrade. A file of keywords saved before loads unchanged. The household's own file in `docs/samples/` gets the new columns, groups and the accounts with their numbers.
