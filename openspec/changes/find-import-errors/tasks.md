# Tasks

Web app only. Nothing on the server, the API or the database changes.

## 1. Filters shared with the message

- [ ] 1.1 Move the Show filter, the Account filter and the number of rows shown from `Rows` to `Checked`, as in design decision 1, and verify that the existing component tests of the Import page and `npm run check` pass unchanged

## 2. Lines in the message and going to a row

- [ ] 2.1 List the lines of the rows with errors in the message, in the order of the file, without the second line of an added transfer side, the first 10 and "and N more", and verify with component tests for each scenario in "Lines with errors in the message"
- [ ] 2.2 Make each line a button that resets hiding filters, shows the rows up to that line, brings its row header into view and gives it the focus, once per choice and closing another row's editor, and verify with component tests for each scenario in "Go to a row with an error", and that a new check after the jump moves neither the focus nor the scroll
- [ ] 2.3 Add "Show only these", shown only when the table does not already show exactly the rows with errors of all accounts, and verify with a component test for the scenario in "Show only the rows with errors from the message"
- [ ] 2.4 Describe the line numbers and "Show only these" in the section "Errors" of `docs/import.md`, and verify that each sentence added is covered by a scenario of this change's spec

## 3. Rows with errors stand out

- [ ] 3.1 Mark a row with an error on its sticky row header, with a red edge and a red bold line number, and add the hidden ", has an error" to its row header, and verify with a component test for the scenario in "A row with an error stands out", and that a duplicate without an error has no such mark

## 4. Integration check

- [ ] 4.1 Add a browser test against the built container that checks a made-up CSV file of 600 rows with errors on lines 12, 450 and 803, follows line 450 from the message while the table shows one account, checks that its row is in view and has the focus, uses "Show only these", and fixes an archived category on the page to see the list shrink
- [ ] 4.2 Look at the message and the marked rows at 360, 1024 and 1440 pixels, with 40 rows with errors and the table scrolled sideways on a phone, and look at the pictures
