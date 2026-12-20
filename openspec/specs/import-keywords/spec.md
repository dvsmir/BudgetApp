# import-keywords Specification

## Purpose
Lets a household sort the rows of bank statements by keywords of its categories and accounts, found in a row's payee or note, so that few rows are left to sort by hand.

## Requirements

### Requirement: Keywords of a category
The Categories page SHALL let the user add keywords to each income and expense category and remove them. A keyword MUST NOT be empty, and a category MUST NOT have the same keyword twice, ignoring letter case and repeated spaces. The same keyword MAY belong to several categories.

#### Scenario: Keywords of a food category
- **WHEN** a user adds the keywords "ALBERT HEIJN", "JUMBO" and "VOMAR" to the expense category "Groceries"
- **THEN** the category lists these keywords

#### Scenario: The same keyword twice
- **WHEN** a user adds "jumbo" to "Groceries", which has "JUMBO"
- **THEN** the keyword is rejected with a message that the category has it

### Requirement: Keywords of an account
The page of an account SHALL let the user add keywords to it and remove them, with the same rules as for a category.

#### Scenario: A credit card
- **WHEN** a user adds the keyword "ICS" to the account "Credit card"
- **THEN** the account lists the keyword

### Requirement: A keyword matches the start of a word
A keyword SHALL match a row of a statement when, ignoring letter case, it starts a word of the row's payee or of its note. A word starts at the beginning of the text or after a character that is not a letter or a digit. A keyword of several words SHALL match them in a row, with any number of spaces between them.

#### Scenario: The start of a longer word
- **WHEN** a category has the keyword "AMAZON", and a row has the payee "AMAZONPAYMENTS EUROPE SCA"
- **THEN** the keyword matches the row

#### Scenario: Inside a word
- **WHEN** a category has the keyword "AVIA", and a row has the payee "STRAWBERRIYAVIA ING ZAKELIJK"
- **THEN** the keyword does not match the row

#### Scenario: In the note
- **WHEN** a category has the keyword "WWW.OVPAY.NL", and a card payment has the payee "NLOVWRJVRWKXXPWJP4" and the note "WWW.OVPAY.NL"
- **THEN** the keyword matches the row

### Requirement: What a keyword gives
The keywords of an expense category SHALL apply to money out and make it an expense in that category. The keywords of an income category SHALL apply to money in and make it income in that category. The keywords of an account SHALL apply in both directions and make the row one side of a transfer to or from that account, as if the other party's IBAN were the account's.

#### Scenario: Money out to a shop
- **WHEN** "Groceries" has the keyword "JUMBO", and a row of money out has the payee "JUMBO AMSTELVEEN BUITE"
- **THEN** the row is an expense in "Groceries"

#### Scenario: Money in from the same name
- **WHEN** the expense category "Car" has the keyword "BELASTINGDIENST", and a row of money in has that payee and no keyword of an income category matches
- **THEN** no keyword decides the row

#### Scenario: Paying the credit card
- **WHEN** the account "Credit card" has the keyword "ICS", and "Joint EUR" pays 627.04 to "ICS"
- **THEN** the row is a transfer from "Joint EUR" to "Credit card", and income and spending do not change

### Requirement: The longest keyword wins
When keywords of several categories or accounts match a row, the longest keyword SHALL decide. With keywords of equal length, categories in the order of the Categories page SHALL come before accounts, and accounts in the order of the accounts list.

#### Scenario: A more precise keyword
- **WHEN** "Groceries" has "ALBERT HEIJN" and "Delivery" has "ALBERT HEIJN ONLINE"
- **THEN** a row with the payee "ALBERT HEIJN ONLINE" is in "Delivery", and one with "ALBERT HEIJN 1391" is in "Groceries"

#### Scenario: Payee and note
- **WHEN** "Transport" has "WWW.OVPAY.NL" and "Groceries" has "AH", and a row has the payee "AH TO GO" and the note "WWW.OVPAY.NL"
- **THEN** the row is in "Transport"

### Requirement: Keywords before history
For each row of a statement of an on-budget account that is not a transfer found by IBAN, a matching keyword SHALL decide before history. Only a row that no keyword decides SHALL get its category from history, and only one that neither decides SHALL be left without a category. Keywords SHALL NOT apply to statements of tracking accounts, nor the keywords of an archived category or account.

#### Scenario: A keyword before history
- **WHEN** the latest transaction of "ALBERT HEIJN" is in "Household", and "Groceries" has the keyword "ALBERT HEIJN"
- **THEN** a row of money out to "ALBERT HEIJN 1391" is an expense in "Groceries"

#### Scenario: An archived category
- **WHEN** the archived category "Sport" has the keyword "GYM"
- **THEN** rows with the payee "GYM" are sorted as if the keyword did not exist

### Requirement: Keywords on the Import page
A row that a keyword sorted SHALL say which keyword beside its category. After the user chooses a category for a row of money out or money in of a statement, the editor SHALL offer to add a keyword for that category, filled in with the payee without the digits and signs at its end, and SHALL check the file again once the keyword is added.

#### Scenario: Which keyword
- **WHEN** the keyword "ALBERT HEIJN" sorted a row
- **THEN** the row's category cell says that the keyword "ALBERT HEIJN" gave it

#### Scenario: Add a keyword from a row
- **WHEN** the user chooses "Groceries" for a row of money out to "JUMBO AMSTELVEEN BUITE", shortens the offered keyword to "JUMBO" and adds it
- **THEN** "Groceries" has the keyword "JUMBO", the file is checked again, and every other row of money out with a word starting with "JUMBO" that the user did not change is in "Groceries"

### Requirement: A file of keywords
The Categories page SHALL save all keywords as a CSV file with the columns Type, Name and Keywords: one line for each category or account with keywords, its type `expense`, `income` or `account`, its name, and its keywords separated by semicolons. The page SHALL load such a file and replace all keywords with the file's at once. Loading SHALL check the whole file first and change nothing while any line has an error.

#### Scenario: Load a file
- **WHEN** a user loads a file of 20 lines without errors, while other categories have keywords that the file does not name
- **THEN** the 20 categories and accounts have the file's keywords, and the others have none

#### Scenario: A name that is not in the app
- **WHEN** a file names the expense category "Eetwaren" on line 12, and no such category exists
- **THEN** no keyword changes, and the page shows the error at line 12

#### Scenario: Save and load again
- **WHEN** a user saves the keywords, removes some of them, and loads the saved file
- **THEN** every category and account has the keywords it had when the file was saved
