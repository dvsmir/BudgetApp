# Proposal

## Why

The first statement of a household has no history to learn from, and a household that kept its books in a spreadsheet has no payees in its history at all. Most rows then need a category by hand, although most are easy to tell: every "ALBERT HEIJN" is food, every card payment whose note is "WWW.OVPAY.NL" is public transport, and every payment to ICS pays the credit card. Keywords on categories and accounts sort such rows on every import, also for payees never seen before. A household's keywords are its own, so the app keeps them in its database and can load them from a file of the household's, which stays outside the project.

## What Changes

- **Keywords of a category.** On the Categories page, each income and expense category gets a list of keywords, such as "ALBERT HEIJN", "JUMBO" and "VOMAR" for a food category.
- **Keywords of an account.** On the page of an account, keywords make a row a transfer to or from that account when no IBAN shows it, such as "ICS" for a credit card account.
- **Matching:**
  - A keyword matches a row of a statement when it starts a word of the row's payee or note, ignoring letter case. "AMAZON" matches "AMAZONPAYMENTS EUROPE", but "AVIA" does not match "STRAWBERRIYAVIA".
  - The keywords of an expense category sort money out into expenses, and those of an income category sort money in into income. An account's keywords make a transfer in either direction.
  - When several keywords match, the **longest** wins, so "ALBERT HEIJN ONLINE" goes before "ALBERT HEIJN". With equal lengths, categories in the order of the Categories page come first, then accounts.
- **Precedence:** transfers found by IBAN come first, then keywords, then history, and only then is a row left without a category to choose.
- The keywords of an archived category or account do not apply.
- On the Import page, a row sorted by a keyword says which one. After the user chooses a category for a row, the editor offers to **add a keyword** for it, filled in from the payee.
- **A file of keywords.** The Categories page saves all keywords as a CSV file, one line per category or account, and loads such a file. Loading replaces all keywords at once, after checking the whole file, so loading the same file twice gives the same keywords. A name that is not in the app is an error, not created.

### Out of scope

- Keywords for CSV files, whose rows name their categories, and for statements of tracking accounts, which get their reasons from history.
- Tags from keywords, matching by amount or date, and regular expressions.
- Splitting one row over several categories, such as a mortgage payment of interest and repayment.
- A household's own keywords in the project: its tests and documentation use made-up ones.

## Capabilities

### New Capabilities

- `import-keywords`: keywords of categories and accounts, how they match rows of a statement and which wins, their place before history, their marks and offer on the Import page, and the file of keywords.

### Modified Capabilities

- `mt940-import`: "Category from history" applies only to rows that no keyword sorts.

## Impact

- Database: a new table of keywords, each of one category or one account, deleted with it, in a new migration.
- Server: keywords in the answers and changes of categories and accounts, the file of keywords, and applying them in `server/src/import/connect.rs`.
- API: `keywords` on categories and accounts, a `keyword` on checked rows, and endpoints to save and load the file. `api/openapi.json` and the web app's types are generated again.
- Web app: the Categories page, the account page, and the Import page's cells and editor.
- `docs/import.md`: a section on keywords and the file format, with a made-up example.
- Builds on `require-import-categories`.
