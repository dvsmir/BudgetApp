# Design

## Context

See proposal.md for motivation and specs/ for required behavior. What exists, from v5:

- `server/src/import/file.rs` reads CSV into `Row`s. Each `Row` holds the nine values as written (`values`) and what they mean (date, account name, amount, kind, category, …), with errors per column. `file::parse(line, values)` checks one row on its own. `file::group` makes units: transactions, transfers and value rows.
- `server/src/import/check.rs` resolves names against the database: accounts by `name_key`, categories by `(type, name_key)`, tags. It adds transfer rules, duplicates, value differences and the list of missing accounts, keyed by account name.
- `server/src/import/mod.rs` runs read → group → check for both `POST /imports/check` and `POST /imports`, hashes the result into a fingerprint, and saves in batches. Possible duplicates are included by line number.
- The browser sends the whole file as text, read with `TextDecoder("utf-8", { fatal: true })`. It calculates nothing with money.
- Accounts have a name, currency, type, archived flag and version. Categories are unique per `(type, name_key)`, so "To sort" can exist once as income and once as expense.
- Tests and documents use made-up data only. Every sample they use is in the repository. Real statements are never added to it.

**What an ABN AMRO export looks like.** An export of 22 statements with 203 entries was studied while writing this design. Its layout is reproduced with made-up names and amounts in the fixture `server/tests/fixtures/abn-amro.sta`, which the tests read. The export showed:

- ASCII text, CR LF, the header lines `ABNANL2A`, `940`, `ABNANL2A`, then `:20:ABN AMRO BANK NV`, `:25:` with a 9-digit account number (not the IBAN), `:28:`, `:60F:`, the entries, `:62F:`, and `-`. There is one statement per business day. Entries of the weekend are in Monday's statement.
- The opening balance of each statement is dated with the previous closing date, and the closing balance with the latest value date of its entries. Each statement adds up, and each opening balance equals the previous closing balance.
- `:61:` always has the entry date, equal to the value date, and numeric type codes such as `N426` (card), `N247` (direct debit), `N944` and `N300` (iDEAL), `N653`, `N654` and `N658` (transfers in), and `N526` (bank costs). Amounts are written with 0, 1 or 2 decimals: `1000,`, `335,5`, `6,69`.
- `:86:` has up to 5 lines of at most 65 characters. Three layouts appear: SEPA with `/TRTP/` (`SEPA OVERBOEKING`, `SEPA INCASSO ALGEMEEN DOORLOPEND`, and `IDEAL/WERO`, whose value has a slash), card payments (`BEA, GOOGLE PAY` and `BEA, BETAALPAS`), and bank costs as text in columns. The keys seen are `TRTP`, `IBAN`, `BIC`, `NAME`, `REMI`, `EREF`, `CSID` and `MARF`. `REMI` has no `USTD//` code in this export.
- SEPA text is wrapped at a fixed width, also inside words, and a space that falls on the wrap is lost. So `ALBERT` at the end of one line and `HEIJN` at the start of the next can be either "ALBERTHEIJN" or a word cut in two, and the file does not say which. Lines of card payments and costs are not padded, so their columns only show within a line.
- Transfers from the household's other ABN AMRO account carry its IBAN, which the design of decision 7 needs.

Not in that export, so known only from the documentation: `GEA`, `eCom`, reversals (`RC`, `RD`), `:60M:`/`:62M:`, statements of several accounts in one file, and `USTD//` or `STRD/` codes in `REMI`.

## Goals / Non-Goals

**Goals:**

- An MT940 file goes through the same check, preview, fingerprint, save and undo as a CSV file. Nothing after "rows" knows which format they came from, apart from how accounts are found.
- A statement of a year, about 3000 entries, is checked in under 2 seconds, learning included.

**Non-Goals:**

- A general plug-in system for formats. A second connector can follow the same shape, but nothing is built for it in advance.
- Remembering anything about a payee other than past transactions, such as a table of rules.

## Decisions

### 1. MT940 becomes CSV rows before the check

A new `server/src/import/mt940.rs` reads the text into statements and entries, without the database. A second step, `connect`, which uses the database, turns each entry into the nine CSV values and calls the existing `file::parse` on them. Then `file::group` and `check::check` run unchanged.

`import::run` chooses the reader by content: the file is MT940 when one of its first five non-empty lines starts with `:20:`. ABN AMRO's files start with `ABNANL2A`, `940`, `ABNANL2A`, then `:20:`. A file wrapped in SWIFT blocks (`{1:…}{4:`) also qualifies. Anything else is CSV, as before. `ImportCheck` gets `format: "csv" | "mt940"`.

*Why:* Every rule of v5 (signs, types, splits, transfer rules, categories, archived names, duplicates, batches, fingerprint, undo) applies to MT940 rows for free, and the preview shows values the user already knows from CSV. The CSV download of decision 9 is then just these values.

*Alternative:* A separate pipeline that builds transactions from entries directly. It would duplicate the checks that v5 made sure match the ledger's forms, and the preview would need a second table layout.

### 2. Reading MT940

- Lines are split on CR LF or LF. A tag starts a line with `:NN:` or `:NNa:`. Any other line continues the previous tag. Header lines before the first `:20:`, and the lines `-` and `-}` that end a statement, are skipped.
- The lines of `:86:` are kept as a list. A SEPA text, which starts with `/`, is joined without a separator, because the bank wraps it inside words. A space lost at the wrap is not restored: a payee can read "AMAZONEU SARL". The same payee is wrapped at the same place each time, because the fields before it have fixed lengths, so learning and duplicates still work. Card payments and other text are joined with two spaces, so that the end of a line is a field boundary.
- A statement is `:20:` up to the next `:20:`. It needs `:25:`, an opening balance `:60F:`/`:60M:` and a closing balance `:62F:`/`:62M:`. A balance is `C|D`, `YYMMDD`, a currency and an amount. A missing or unreadable one is a file error that names the line.
- `:61:` is `YYMMDD`, an optional entry date `MMDD`, the mark `C`, `D`, `RC` or `RD`, an optional funds code letter, the amount with a decimal comma, and the rest, which is ignored. Years `00`–`79` are 2000–2079. The value date is the row's date. `D` and `RC` give a negative amount. The amount is rewritten with a dot, and a trailing comma is dropped (`1000,` is `1000`, which `Amount::parse` would refuse as `1000.`). It is passed on as text, so `file::parse` gives the usual messages for a bad date or amount at the column Date or Amount.
- The currency of a statement is the currency of its opening balance.
- The reader adds up each statement: the opening balance plus its entries must be the closing balance, in cents. If not, the file is rejected with the line of the statement's `:20:`. This catches a truncated file and any mistake of the reader in signs or amounts. A gap between the closing balance of one statement and the opening of the next is not an error, because an export can cover only some days.
- The limits of 10 MB and 50000 rows apply to the whole file, as for CSV.

### 3. ABN AMRO's `:86:`

The joined text is read in this order:

1. **SEPA**, when it starts with `/`: split on `/` and walk the parts. A part that is a known key (`TRTP`, `IBAN`, `BIC`, `NAME`, `REMI`, `EREF`, `MARF`, `CSID`, `ORDP`, `BENM`, `ID`, `ADDR`, `ISDT`, `RTRN`, `SVCL`, `CNTP`) starts a field. Any other part is joined to the current field with `/`, so a slash in a description is kept. Payee: `NAME`. Note: `REMI`, without a leading `USTD//`, `STRD/CUR/` or `ISSR/…/` code. IBAN: `IBAN`.
2. **Card and ATM**, when it starts with `BEA`, `GEA` or `eCom`: split into fields on runs of two or more spaces. The field with `,PAS` gives the payee, which is the text before `,PAS`. The field with `NR:` and the date and time is dropped, and so is the first field with the method, such as `BEA, GOOGLE PAY`, `BEA, BETAALPAS` or `eCom, Apple Pay`. What is left is the place, which is the note, also when it goes on to a third line. In the export, the first line is the method padded to 33 characters and then `SHOP,PAS123`, and the second line is `NR:…, 03.12.24/14:33` padded and then the place. The older layout, `BEA   NR:XXXX   03.12.24/14.33 SHOP,PAS123`, is read by the same rule.
3. **Other text**: payee is the text before the first run of two or more spaces, and the note is the rest with repeated spaces made single. Bank costs (`ABN AMRO BANK N.V.` followed by the products and their prices) are read this way.

Payee and note are trimmed. An empty one is left out. Other banks' `:86:`, such as the German `?20` fields, fall into case 3.

The layouts follow the export described in Context, which the fixture reproduces. The layouts that it does not have are written from ABN AMRO's documentation. Tests use made-up entries in the same shape.

### 4. Bank account numbers

A migration adds two columns:

```sql
ALTER TABLE accounts ADD COLUMN bank_number TEXT;
ALTER TABLE accounts ADD COLUMN bank_number_key TEXT;
CREATE UNIQUE INDEX accounts_bank_number ON accounts (bank_number_key)
    WHERE bank_number_key IS NOT NULL;
```

`bank_number` is the number as shown: spaces and dots removed, letters in capitals, at most 34 characters, only ASCII letters and digits. `bank_number_key` is what is compared: for a Dutch IBAN (`NL`, two digits, four letters, ten digits) the ten digits without leading zeros, for a number of only digits that number without leading zeros, and otherwise the shown form. A small module `server/src/bank_number.rs` has `normalise` and `key`, and both the accounts API and the import use it.

The statement's `:25:` is read with the same `key`. First, a trailing currency code is removed when it is the statement's currency, as some banks write `NL91ABNA0417164300EUR`.

The API: `Account` gets `bankNumber: string | null`. `NewAccount` gets an optional `bankNumber`. `AccountChange` gets an optional `bankNumber`, where an empty string removes it, which avoids a three-state field. A taken number is answered with a field error on `bankNumber` that names the account that has it. The number can be changed on used and archived accounts. It is not a fixed field like the currency.

*Alternative:* Storing the number only as written and comparing in Rust. A unique index makes "No two accounts" hold also for two people saving at the same time.

### 5. Finding the account of a statement

`connect` loads all accounts with their `bank_number_key`. For a statement whose key matches, every row gets the account's name in the column Account, and the existing lookup by name in `check` gives the usual errors for an archived or tracking account. When the account's currency is not the statement's, `connect` adds an error at Account.

When no account has the key, the column Account holds the number as written, and the `Row` gets a new field `bank_number: Option<String>`. `check` then adds the error "No account has the number 417164300." in place of "There is no account with this name.", and collects such rows into `missing_accounts` keyed by the number. `MissingAccount` gets `number`, `currency` and `openingBalance`, which are null for CSV. The opening balance is that of the earliest statement of that number in the file.

### 6. Learning categories

`connect` loads, once, the transactions of the whole app that have a payee and lines of income, expense or refund: id, date, payee, and for each line its kind, category, amount, and whether the category is archived or named "To sort". In Rust they are grouped by **payee stem**: lower case, every character that is not a letter replaced by a space, and repeated spaces made single. "ALBERT HEIJN 1234" and "Albert Heijn 5678" both give `albert heijn`. Each group is sorted newest first, by date and then id.

For a row with a non-empty stem:

- Money out: the first transaction in the group with an expense line whose largest expense line, by size, has a usable category. That category, type `expense`.
- Money in: the first transaction in the group with a usable category. If its largest income line has one, that category, type `income`. Otherwise the category of its largest expense or refund line, type `refund`.
- A category is usable when it is not archived and not named "To sort".

Without a match, or without a payee: type `expense` or `income` by the sign, and the category "To sort". `check` then finds or plans "To sort" like any other name, so an archived one is an error and a missing one is listed as new.

The stem is only for learning. Duplicates still compare payees as v5 does, ignoring letter case only, so two shops of one chain on one day are not mixed up.

*Alternative:* Matching by the other party's IBAN as well. Only SEPA entries have one, and their names are already the same each time. Card payments, where the shop number changes, have no IBAN. Storing IBANs on transactions would add a column only for this.

### 7. Transfers between own accounts

In `connect`, an entry whose IBAN has the `bank_number_key` of an app account other than its own is a transfer side. Pairing works across the statements of the file. Sides are taken in line order. Each looks for an unpaired side in the other account with the opposite amount, whose IBAN is the first account's number, and whose date is at most 5 days apart. The nearest date wins, and then the lowest line. A pair gets the Group `T<line of the first side>` and type `transfer` on both rows.

A side without a partner gets an added row: in the other account, with the same date, the opposite amount, type `transfer`, no payee, and the same line number. `Row` gets `added: bool`, and `CheckedRow` shows it, so the page can mark the row as added. Including a duplicate works by line, so the added row goes with its entry. When the other account's currency differs, the added row would need an amount the file does not have, so `connect` adds no row and puts an error at Account.

The category of a transfer is that of the latest transfer between the same two accounts, in either direction, when `transfer_allows_category` allows one for the pair, and none otherwise. It is on the entry's row only. The note is the entry's note, also on the entry's row only, which the v5 transfer rules allow.

**Duplicates.** A pair is a transfer with both sides, and the v5 rule applies. For a transfer with an added side, `check::duplicates` uses its own key: the two accounts, the amount, and the date of the entry's side, matched against existing transfers between the same accounts with the same amount whose side in the entry's account is at most 5 days from it. Matching goes in line order, and each existing transfer is used once, as in v5. This is how the statement of "Savings" finds the transfer that the statement of "Joint EUR" made a month earlier.

### 8. The bank's closing balance

`connect` keeps, per account, the closing balance of its latest statement and that date. After `values`, `check` works out the account's balance at the end of that date: the existing entries up to that date, plus the file's units that will be saved. This is the same sum that value rows use. `AccountSummary` gets `bank: { date, balance, appBalance, difference } | null`. The service calculates the difference, so the browser only shows it. It is not an error.

### 9. Web app

- **Accounts.** The account form gets "Bank account number", optional, shown in the account list under the name. Errors on `bankNumber` show beside the field.
- **Choosing a file.** The file input accepts `.csv,.sta,.940,.mt940,.txt`. `readText` tries UTF-8 first. When that fails, it decodes as Windows-1252 and keeps the text only if it is MT940 by the rule of decision 1. Otherwise the v5 message stays. The service does not learn the encoding, because it gets text either way.
- **Missing accounts.** For a missing account with `number`, the panel shows the number, the currency, the rows and the first date, with two actions. **Create account** opens the v5 form, with an editable name, the currency fixed to the statement's, the type to choose, the opening balance from `openingBalance`, the opening date from `firstDate`, and the number. **Use for an account** offers the accounts in that currency that have no number, and saves with `PATCH /accounts/{id}`. Both check the file again with the same included duplicates.
- **Rows.** Added rows are marked "added: other side of the transfer". Rows are keyed by their place in the list, not by line, because an added row shares its line.
- **Summary.** Each account shows the bank's balance and date, with "matches the bank" or the difference.
- **Save as CSV.** A button, shown for MT940, writes the rows' values with the CSV header, quoted as `docs/import.md` describes. It leaves out rows that are `duplicate && !included`. The file name is the MT940 name with `.csv`. This is text and not money arithmetic, so it stays in the browser.

### 10. Documentation

`docs/import.md` gets a section "MT940 from ABN AMRO". It covers how to export, the bank account number on accounts, how payees and notes are read, learning and "To sort", transfers between own accounts, the closing balance, and saving as CSV. A made-up statement of a few entries is in the document and is also a test fixture, as the v5 example is. The README lists the connector.

## Risks / Trade-offs

- [Layouts that the studied export does not have (`GEA`, `eCom`, reversals, several accounts) differ from the documentation] → The general rule still gives a payee and a note, and the sum of each statement catches a wrong sign or amount, so a file with a new layout is refused rather than read wrongly. A new layout becomes a made-up case in the fixture or the unit tests.
- [A space lost where SEPA text is wrapped] → It cannot be restored from the file. It is the same each time for the same payee, so only the look suffers. The user can rename the payee of a transaction afterwards.
- [Learning picks the wrong category for a shop whose last purchase was unusual] → The preview shows every category before anything is saved. The user can save as CSV and change it. A wrong category is a normal edit afterwards.
- [The payee stem joins two different payees, such as "Shop 1" and "Shop 2" of different businesses] → Only digits and punctuation are dropped, not words. The effect is only a suggested category.
- [An added transfer side gets the wrong date in the other account] → The 5-day window finds it as a duplicate when the other statement comes, and the user can edit the date.
- [The same entry in two overlapping exports has a different payee text] → Then it is not found as a duplicate. ABN AMRO's names come from the payment itself and do not change between exports. The summary's closing-balance difference shows the effect.
- [Real statements in the repository] → Fixtures are made up, and the repository holds every sample that a test needs.

## Migration Plan

1. The migration only adds two nullable columns and a partial unique index. Existing accounts have no number.
2. The service makes its usual backup before migrating. Going back to v5 needs that backup, as for every structure change.
3. The OpenAPI file is generated again, and the web app's types follow from it.
