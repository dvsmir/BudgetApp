# Design

## Context

How a statement row is sorted today (`connect::connect`):
1. A transfer found by the other party's IBAN.
2. Otherwise, type and category learned from history by payee stem.
3. After `require-import-categories`, otherwise no category, with the row marked `to_sort`.

Rows then go through `change::apply`, where the user's changes on the Import page win, and through `check::check`.

Categories and accounts are changed with `PATCH` and a `version`, and a conflict gives a 409 with the newer item. Deleting either is refused while entries use it.

## Goals / Non-Goals

**Goals:**
- Sorting that is predictable and can be read: the same row gets the same category until the keywords change.
- A household's own keywords live only in its database and in files it saves. The project holds only made-up ones.

**Non-Goals:** see the proposal's out of scope. Keywords are not learned from history automatically.

## Decisions

### 1. A table of keywords

Migration `0007_keywords.sql` adds `keywords (id, text, text_key, category_id, account_id)`:
- Exactly one of `category_id` and `account_id` is set (CHECK).
- Both references use `ON DELETE CASCADE`, so deleting an unused category or account removes its keywords, which are part of it, not uses of it.
- `text_key` is the lower-case text with single spaces, unique per category and per account.

The schema itself refuses a keyword of two owners or none, a repeated key, and empty or padded text, so the database check needs no new rule for them.

*Alternative:* a JSON column on categories and accounts. A table keeps the uniqueness in the database and is simple to read in one query per check.

### 2. Keywords are part of a category and of an account

`Category` and `Account` answers get `keywords: string[]`, in the order they were added. `PATCH /categories/{id}?version=` and `PATCH /accounts/{id}?version=` accept `keywords` and replace the list, so a change of keywords bumps the version like a rename and conflicts the same way. A wrong keyword is a field error on `keywords`.

*Alternative:* separate endpoints per keyword. Replacing the list with the owner's version is all the pages need, and it rules out two users adding the same keyword at once.

### 3. Matching

Each check reads the keywords of categories and accounts that are not archived. For each keyword it builds a matcher:
- the keyword's words are escaped and joined by `\s+`;
- the result is preceded by `(?:^|[^\p{L}\p{N}])` and matched case-insensitively.

Each candidate carries its length in characters and a rank: categories by the order of the Categories page, then accounts by the order of the accounts list.

For a row, every matcher is tried on the payee and the note:
- Only keywords for the row's direction count: expense categories for money out, income categories for money in, and accounts for both.
- The match with the greatest length wins, then the lowest rank.

A few hundred keywords over a few thousand rows stays far below the time of reading a statement. A `RegexSet` can replace the loop if it ever does not.

*Alternative:* matching anywhere in the text, which put "STRAWBERRIYAVIA" under "AVIA" in a real statement. *Alternative:* whole words only, which missed "AMAZONPAYMENTS" for "AMAZON" and "MCDONALDS" for "MCDONALD".

### 4. Where keywords apply

In a statement of an on-budget account, a row that is not a transfer found by IBAN tries the keywords before learning from history:
- A category keyword sets type and category as learning would, an expense or income.
- An account keyword makes the row a transfer through the same path as an IBAN of that account. So the added side, the category of a transfer and the duplicates of a transfer with one side all work as they do now.

A side made by a keyword is never paired with a row of the other account's statement in the same file, because pairing needs that row to name this account's IBAN. Statements of tracking accounts keep their reasons from history.

### 5. The keyword on a checked row

`CheckedRow` gets `keyword: string | null`, set when a keyword decided the row and the user has not changed it. The Category cell shows a small "by keyword “JUMBO”" below its value, as changed cells show the file's value.

### 6. Adding a keyword from the Import page

After the user chooses a category in the editor of a row of money in or out, the editor shows **Add a keyword** with a text field. The field is filled with the payee without the digits, spaces and signs at its end, such as "ALBERT HEIJN" from "ALBERT HEIJN 1391". Adding sends the category's new list with its version, then checks the file again with the same changes. The user's own changes stay, because they apply after keywords.

### 7. The file of keywords

- `GET /keywords/csv` gives `{ content }` with the columns `Type,Name,Keywords`. It has one line for each category or account with keywords: categories in the order of the Categories page, then accounts, with the keywords joined by "; ".
- `POST /keywords/csv` with `{ content, apply }` reads the file with the same CSV reader as imports. Each line names an existing category of that type, or an account, ignoring letter case; an archived one is allowed. Each keyword is checked as on the page.
- The answer is `{ errors: [{ line, column, message }], changed, cleared, applied }`: how many categories and accounts get other keywords, and how many lose theirs. With `apply: false` nothing changes, which gives the page its question. With `apply: true` and no errors, every keyword is replaced in one transaction, and the versions of the categories and accounts whose keywords change go up. With errors, nothing changes.

The Categories page has **Save keywords** and **Load keywords**. Loading asks first, and says how many categories and accounts will change and how many will lose their keywords.

## Risks / Trade-offs

- [A broad keyword sorts rows wrongly without the user noticing] → Each row names its keyword on the Import page, and a longer keyword elsewhere wins over it.
- [Money in to a shop, a refund, is no longer sorted by the shop's expense keyword] → History still sorts it when the shop's earlier refunds are known, and otherwise the user chooses once. Mixing the directions would make a tax return a refund of the car's costs.
- [Loading replaces keywords that were added on the page since the file was saved] → The question before loading says what changes, and saving first keeps a copy.
- [A household's file of keywords lists its merchants] → It is never part of the project. Tests and documentation use made-up keywords.
