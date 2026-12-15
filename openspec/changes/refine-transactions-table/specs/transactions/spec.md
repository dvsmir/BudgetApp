## MODIFIED Requirements

### Requirement: Transactions page
The web app SHALL list all entries on a page named "Transactions", together with the filters, the totals and a button for adding one. On a screen at least 1024 pixels wide, each entry SHALL be a row with the date, the shop or person, the categories, the note, the tags, the account and the amount in columns of their own. The note SHALL have the widest column. Who added an entry SHALL be shown when the entry is opened, and not in its row.

#### Scenario: Read the list on a computer
- **WHEN** a user opens the Transactions page on a computer
- **THEN** amounts are aligned in one column, the note and the tags of each entry are in their own columns, and the rows do not say who added the entries

#### Scenario: Who added a transaction
- **WHEN** Boris opens an expense that Anna added
- **THEN** the opened expense says that Anna added it

#### Scenario: Receipt with several categories
- **WHEN** an entry has three lines
- **THEN** its row shows the category and the amount of each line

#### Scenario: Opening balance
- **WHEN** a user chooses an opening balance or a value update in the list
- **THEN** the page of its account opens
