# Design

## Context

See proposal.md for motivation and specs/ for required behavior. This change comes after `add-mt940-import`, and assumes what that change builds. What exists then:

- `import::run` reads a file into `Row`s, through the CSV reader or MT940's `connect`. Both end in `file::parse(line, values)`, which reads the nine values of a row and checks them on their own. `file::group` and `check::check` follow.
- `Row.line` is unique per row, apart from the rows that MT940 adds for the other side of a transfer, which share the line of their entry and are marked `added`.
- The check and the import take `{ fileName, content, include }`. The service keeps nothing between requests. The fingerprint is a hash of the rows that will be saved, with their values, resolved names and duplicate state.
- MT940's learning compares payees by a stem: lower case, everything but letters made a space, repeated spaces made single.
- `pickers.tsx` has `CategoryPicker` and `TagPicker`. Their **New** button creates the category or tag at once with `POST /categories` or `POST /tags`, and works with ids.
- `useKeep` in `keep.tsx` asks before typed text is dropped by leaving the page or closing the tab.
- The browser calculates nothing with money.

## Goals / Non-Goals

**Goals:**

- A change goes through exactly the checks that the same value in the file would.
- Sorting a statement of 200 rows takes a few clicks per payee, not per row.

**Non-Goals:**

- Storing changes on the service, or between visits.
- Any other cell than Category, Tags, and the Type that follows from the category.

## Decisions

### 1. Changes travel with the file, as the included duplicates do

Both requests get an optional `changes` list:

```json
{ "line": 41, "category": { "name": "Groceries", "type": "expense" }, "tags": ["Holiday"] }
```

A change gives the whole editable state of the row: `category` is a name and type, or `null` for none, which only a transfer can have, and `tags` is the full list. The browser keeps one change per line and sends them all with every check and with the import.

*Why:* The v5 rule holds that the service keeps nothing between check and import, and the fingerprint already covers it. A change is simply a different value of the row.

*Alternatives:* Storing a draft of the import on the service would need cleaning up and breaks with a restart, as v5 found for the file itself. Sending only the latest change would make the service remember the earlier ones.

### 2. Changes rewrite values before parsing

In `import::run`, after the file is read and before rows are grouped, each change is applied to its row:

- `values[Category]` becomes the name, or empty for `null`.
- `values[Tags]` becomes the names joined with `;`.
- `values[Type]` follows from the category for money in. A row of income or refund with an amount above zero becomes `income` with an income category and `refund` with an expense category. Every other type stays.
- The row is parsed again with `file::parse(line, values)`, so lengths, tags on income, a missing category and the other rules apply as for the file. Then grouping and the check run unchanged. A new name is found or planned as new by the existing lookup, which also gives "this category is archived".

`Row` keeps `original: Option<[String; 9]>`, the file's values, when a change touched it. `CheckedRow` gets `original: string[] | null`, so the page marks the cells that differ and shows the file's value.

A change whose line is not a row, or names an added MT940 row or a value row, is answered with a field error on `changes[i].line`, because the page never sends one. On an MT940 transfer, the change goes to the entry's row, which holds the transfer's category.

*Alternative:* Applying changes after parsing, to the parsed fields. That would need a second copy of every rule that `file::parse` and its type rules enforce, and could drift from it.

### 3. The service gives each row its payee key

`CheckedRow` gets `payeeKey: string | null`, the same stem that learning uses, made by the same function. The page groups rows by it for the offer to apply a category to the same payee. So the rule for "same payee" lives in one place.

The rows that the offer counts and changes have the same `payeeKey` and have no change from the user. They are income, expense or refund rows. With an income category, they also have an amount above zero, which the page reads from the sign of the amount text and does not calculate. Transfers are left out, because their category follows other rules.

Applying the offer adds one change per row, each as in decision 1, all in one new check.

### 4. Editing in the table

- The Category and Tags cells of an editable row are buttons. One opens an editor below that row, also on a phone, where the table scrolls sideways and the editor does not. The editor has the category and the tags, and closes with **Done** or Escape.
- The category control is a select. Money out lists expense categories by group, as the forms do. Money in lists an **Income** group and then the expense groups, so the type follows from the choice. A transfer lists expense categories and "No category" where `transfer_allows_category` allows one. The check gives this as `categoryChoice: "expense" | "both" | "transfer" | null` per row, because only the service knows the accounts' types.
- New names: the pickers get a mode in which **New** gives the typed name back to the page instead of saving it. The import page uses names, not ids, both for existing and new ones, and `choices()` still leaves archived names out.
- After a category is chosen, the editor shows "Apply 'Groceries' to the 11 other rows of ALBERT HEIJN 1234?" with **Apply** and **No**, when there are such rows.
- A changed cell is marked, with the file's value as its title and beside it in the editor. The editor has **Undo change** for the row. Above the table there is **Undo all changes** with the number of changed rows.

### 5. One check at a time

A change starts a check of the file with all changes. While a check runs, further changes wait, and when it ends, the newest state is sent once. An answer that is older than the latest sent state is dropped. The table keeps its rows, scroll position and open editor while it waits, and shows that it is checking. Import is disabled until the check of the latest state has come back.

*Why:* A file of 25000 rows takes up to 2 seconds to check. Sorting quickly must not send one request per click, nor show an older answer after a newer one.

### 6. Keeping changes

`useKeep(changes.size > 0)` asks before the page is left or the tab is closed. Choosing another file while there are changes shows the same question in the page first. A successful import releases it. Filters and the choice of rows to show are state of the page, not another page, so they keep the changes, as `useKeep` already allows.

### 7. Saving as CSV

The rows' values in the check already have the changes, so the MT940 "Save as CSV" writes them as they are. Nothing else changes there.

### 8. Documentation

`docs/import.md` gets a short section, "Changing categories on the Import page". It says what can be changed, how money in becomes income or a refund, the offer for the same payee, that new names are created only by the import, and that changes are dropped when the page is left.

## Risks / Trade-offs

- [Two rows with the same payee stem are different payees] → The offer says how many rows it changes, and each row can be changed back.
- [A large CSV makes each change slow] → Changes wait for the running check and go together, so the page stays usable. Statements, the usual case, are small.
- [Changes are lost when the browser crashes] → The question covers leaving and closing. Saving as CSV keeps them in a file. Storing drafts is out of scope.
- [The pickers' new mode drifts from the forms' one] → It is one component with a prop, and the component tests cover both modes.

## Migration Plan

No data changes. `changes` is optional, so the API stays compatible. The OpenAPI file and the web app's types are generated again.
