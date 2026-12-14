# Spec Delta

## ADDED Requirements

### Requirement: Transactions page
The web app SHALL list all entries on a page named "Transactions", together with the filters, the totals and a button for adding one. On a screen at least 1024 pixels wide, each entry SHALL be a row with the date, the shop or person, categories and tags, the account and the amount in columns.

#### Scenario: Read the list on a computer
- **WHEN** a user opens the Transactions page on a computer
- **THEN** amounts are aligned in one column, and the note of an entry and who added it are visible in its row

#### Scenario: Receipt with several categories
- **WHEN** an entry has three lines
- **THEN** its row shows the category and the amount of each line

#### Scenario: Opening balance
- **WHEN** a user chooses an opening balance or a value update in the list
- **THEN** the page of its account opens

### Requirement: Add from the Transactions page
The Transactions page SHALL have an Add button that is visible without scrolling when the page opens. It opens the form for an expense, income, refund or transfer. The page SHALL keep its filter while the form is open.

#### Scenario: Add on a computer
- **WHEN** a user filters by the account "Main", chooses Add and saves an expense of 12.50 EUR in "Main"
- **THEN** the expense appears in the list, the totals include it, and the filter is still "Main"

#### Scenario: Saved entry does not match the filter
- **WHEN** a user filters by the account "Main" and saves an expense in the account "Cash"
- **THEN** the page confirms what was saved, and the list still shows only "Main"

### Requirement: Add several in a row
After adding income, an expense or a refund, the user SHALL be able to continue with the next one without opening the form again. The type, the account and the date stay, everything else is empty, and the amount is ready to be typed. The page SHALL confirm what was saved. Saving and closing the form SHALL also be possible.

#### Scenario: Enter a stack of receipts
- **WHEN** a user saves an expense of 12.50 EUR dated December 3 in "Main" and continues with the next one
- **THEN** the page confirms 12.50 EUR, and the form has December 3 and "Main", with no amount, category, tags, shop or note

#### Scenario: Keyboard only
- **WHEN** a user fills in the form and presses Enter
- **THEN** the expense is saved and the next amount can be typed immediately

#### Scenario: Open the form again
- **WHEN** a user closes the form and opens it later
- **THEN** it starts with today's date

### Requirement: Keep typed text
The web app SHALL ask before it drops text that was typed in the form of a transaction or a transfer and not saved. A change of the filter MUST NOT drop it.

#### Scenario: Open another transaction
- **WHEN** a user has typed an amount and chooses another transaction in the list
- **THEN** the app asks first, and after "Keep" the form is unchanged

#### Scenario: Nothing typed
- **WHEN** a user opens the form and closes it without typing
- **THEN** it closes without a question

#### Scenario: Check an earlier payment
- **WHEN** a user has typed an amount and then searches the list for an earlier payment
- **THEN** the list shows the search result and the form is unchanged

### Requirement: Find by text
The system SHALL let a user filter entries by text. An entry matches when its shop or person, one of its notes, or the name of its account, of one of its categories or of one of its tags contains the text. A transfer also matches by the name of the other account. Upper and lower case MUST NOT matter in any language.

#### Scenario: Russian text
- **WHEN** a user searches for "пятёр"
- **THEN** an expense at "Пятёрочка" is found

#### Scenario: Characters with a special meaning
- **WHEN** a user searches for "100%" or "a.b"
- **THEN** only entries that contain exactly these characters are found

#### Scenario: Older entries
- **WHEN** the only match is several years old and the list has not loaded that far
- **THEN** it is found

#### Scenario: Together with other filters
- **WHEN** a user searches for "lidl" in December
- **THEN** the list shows only matches dated in December

### Requirement: Filter by type
The system SHALL let a user filter entries by expense, income, refund or transfer, alone or together with the other filters. Together with a category or a tag, the same line MUST meet all of them.

#### Scenario: Only refunds
- **WHEN** a user filters by refund
- **THEN** the list shows only transactions that have a refund line

#### Scenario: Only transfers
- **WHEN** a user filters by transfer
- **THEN** the list shows both sides of every transfer, and income and spending are zero
