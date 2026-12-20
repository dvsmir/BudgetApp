# Tasks

Apply after `require-import-categories`: keywords decide rows before they are left without a category.

## 1. Keywords in the service

- [x] 1.1 Add the migration of the table of keywords, whose schema refuses wrong keywords, and verify with a test that the database refuses a keyword of two owners or none, a repeated key and padded text, and deletes keywords with their category
- [x] 1.2 Add `keywords` to the answers and changes of categories and accounts, with the version of the owner, and verify with API tests for each scenario in "Keywords of a category" and "Keywords of an account", a 409 on an old version, and that deleting an unused category removes its keywords
- [x] 1.3 Save and load the file of keywords, checking every line before changing any, and verify with API tests for each scenario in "A file of keywords", wrong values in each column, an archived category, and the versions that change

## 2. Keywords on import

- [x] 2.1 Build the matchers once per check, by direction, length and rank, and verify with unit tests for each scenario in "A keyword matches the start of a word" and "The longest keyword wins", several words with padded spaces, and letters outside ASCII
- [x] 2.2 Try keywords before history in statements of on-budget accounts, give categories and transfers as designed, and set `keyword` on checked rows, and verify with API tests for each scenario in "What a keyword gives" and "Keywords before history", the modified "Category from history", a statement of a tracking account, and a transfer by keyword that is a possible duplicate
- [x] 2.3 Add keywords to the randomised test of imports, and verify after every step that balances equal the sum of all entries and that the database check finds nothing
- [x] 2.4 Generate `api/openapi.json` and the web app's types, and verify that the test that compares them passes

## 3. Web app

- [x] 3.1 Add keywords to each category on the Categories page and to the account page, with **Save keywords** and **Load keywords** and its question and errors per line, and verify with component tests for each scenario in "Keywords of a category", "Keywords of an account" and "A file of keywords"
- [x] 3.2 Show which keyword sorted a row, and offer **Add a keyword** after a category is chosen in the editor, and verify with component tests for each scenario in "Keywords on the Import page"

## 4. Documentation

- [x] 4.1 Add a section on keywords to `docs/import.md`, with the order of IBAN, keywords, history and rows to sort, matching at the start of words, the longest keyword, and the file format with a made-up example, and verify that each rule in it is covered by a scenario and that the example loads in an API test

## 5. Integration check

- [x] 5.1 Add a browser test against the built container that loads a made-up file of keywords, checks a made-up statement in which keywords sort shops, a note and a credit card payment, adds a keyword from a row, imports, and checks the transactions
- [x] 5.2 Look at the Categories page with keywords, the account page, and the Import page with keyword marks at 360, 1024 and 1440 pixels, with long keywords and names, and look at the pictures

## Workflow follow-up

- Archive after `require-import-categories`, so that the modified "Category from history" applies after its changes.
- Write the household's own file of keywords outside the repository, for example in the ignored `docs/samples/`, from the list worked out with the user.
