# mt940-import Specification

## Purpose

Brings bank statements in MT940 format, as ABN AMRO exports them, into the app without converting them first. Each entry becomes a row of the app's import, with its account found by number and its category learned from earlier transactions.

## Requirements

### Requirement: MT940 file
The Import page SHALL accept MT940 files as well as CSV files. The system SHALL recognise an MT940 file by its content, not by its name. The file is text in UTF-8, or in Windows-1252 when it is not valid UTF-8. A file in another encoding that is not MT940 SHALL be refused as for CSV. The same limits of 10 MB and 50000 rows apply.

#### Scenario: Statement from the bank
- **WHEN** a user chooses the file "MT940241203.STA" exported by ABN AMRO
- **THEN** the page shows the check of its entries, as for a CSV file

#### Scenario: Letters from Windows-1252
- **WHEN** an MT940 file in Windows-1252 has the payee "Café de Paris"
- **THEN** the payee is "Café de Paris"

#### Scenario: CSV file in Windows-1252
- **WHEN** a CSV file is not valid UTF-8
- **THEN** it is refused with the message to save it as UTF-8, as before

### Requirement: Structure of a statement
An MT940 file SHALL hold one or more statements, each with an account number (`:25:`), an opening balance (`:60F:` or `:60M:`), entries (`:61:`, each followed by an optional `:86:`) and a closing balance (`:62F:` or `:62M:`). Header lines before the first statement are allowed. A file whose structure breaks these rules SHALL be rejected with a message that names the line.

#### Scenario: Several days in one file
- **WHEN** a file holds 30 statements of one account, one per day
- **THEN** all their entries are checked together, as rows of one file

#### Scenario: Statement without an account number
- **WHEN** a statement in a file has no `:25:` line
- **THEN** the file is rejected with a message that names the line where that statement starts

### Requirement: Statement adds up
The opening balance of each statement plus its entries MUST equal its closing balance. A statement that does not add up SHALL be rejected as a file error that names the line where the statement starts, because entries are then missing or unreadable.

#### Scenario: Statement of one day
- **WHEN** a statement opens with 120.00, has entries of -6.50, -60.25 and +1000.00, and closes with 1053.25
- **THEN** the statement is read

#### Scenario: Entry missing
- **WHEN** a statement opens with 100.00, has one entry of -20.00, and closes with 50.00
- **THEN** the file is rejected with a message that the statement does not add up, naming its line

### Requirement: Account of a statement
The rows of a statement SHALL be in the app account whose bank account number is the statement's number, compared as stated for bank account numbers. The currency of the statement's balances MUST be the currency of the account. An archived account SHALL be an error, as for CSV.

#### Scenario: Matched by IBAN
- **WHEN** the account "Joint EUR" has the number NL91 ABNA 0417 1643 00 and a statement has `:25:417164300`
- **THEN** the rows of that statement are in "Joint EUR"

#### Scenario: Other currency
- **WHEN** a statement in USD has the number of a EUR account
- **THEN** its rows have an error in the column Account that names both currencies

### Requirement: Entry of a statement
Each entry SHALL become one row whose line is the line of its `:61:` in the file. The date SHALL be the value date of the entry. The amount SHALL be above zero for a credit and below zero for a debit. A reversal of a credit SHALL be below zero, and a reversal of a debit above zero. The row SHALL show its values in the columns of the app's CSV format.

#### Scenario: A card payment
- **WHEN** an entry is `:61:2412031203D42,1N426NONREF` in the statement of "Joint EUR"
- **THEN** the row is dated 2024-12-03, in "Joint EUR", with the amount -42.10

#### Scenario: Whole euros
- **WHEN** an entry is `:61:2412031203C1000,N658NONREF`
- **THEN** the row has the amount 1000.00

#### Scenario: Reversed direct debit
- **WHEN** an entry is a reversal of a debit of 25,00
- **THEN** the row has the amount 25.00

### Requirement: Payee and note from ABN AMRO
The system SHALL take the payee, the note and the other party's IBAN from the `:86:` of an entry. In a SEPA layout, the newer one with `/NAME/` or the older one with `NAAM:`, the payee SHALL be its name, the note its description, and the IBAN its IBAN. For a card payment, the payee SHALL be the shop and the note its place. For any other text, the payee SHALL be its first part and the note the rest. Codes, references and card numbers MUST NOT be kept.

#### Scenario: SEPA transfer
- **WHEN** an entry's `:86:` is `/TRTP/SEPA OVERBOEKING/IBAN/NL02RABO0123456789/BIC/RABONL2U/NAME/J DE VRIES/REMI/Rent December/EREF/NOTPROVIDED`
- **THEN** the payee is "J DE VRIES", the note is "Rent December", and the other party's IBAN is NL02RABO0123456789

#### Scenario: SEPA transfer in the older layout
- **WHEN** an entry's `:86:` has the lines `SEPA OVERBOEKING                 IBAN: NL02RABO0123456789`, `BIC: RABONL2U                    NAAM: J DE VRIES` and `KENMERK: NOTPROVIDED`
- **THEN** the payee is "J DE VRIES", there is no note, and the other party's IBAN is NL02RABO0123456789, so a transfer to an own account with that IBAN is found

#### Scenario: Description over several lines
- **WHEN** an entry's `:86:` is `/TRTP/IDEAL/WERO/IBAN/NL02RABO0123456789/BIC/RABONL2U/NAME/BOL.C` with the next line `OM/REMI/Order 1234/EREF/NOTPROVIDED`
- **THEN** the payee is "BOL.COM" and the note is "Order 1234"

#### Scenario: Card payment
- **WHEN** an entry's `:86:` has the line `BEA, GOOGLE PAY                  ALBERT HEIJN 1234,PAS123` and the next line `NR:AB123456, 03.12.24/14:33      AMSTERDAM`
- **THEN** the payee is "ALBERT HEIJN 1234" and the note is "AMSTERDAM"

#### Scenario: Costs of the bank
- **WHEN** an entry's `:86:` has the line `ABN AMRO BANK N.V.               BASISPAKKET BETALEN         3,95` and the next line `BETAALPAS                   1,50`
- **THEN** the payee is "ABN AMRO BANK N.V." and the note is "BASISPAKKET BETALEN 3,95 BETAALPAS 1,50"

#### Scenario: Entry without description
- **WHEN** an entry has no `:86:`
- **THEN** its row has no payee and no note

### Requirement: Category from history
A row that is not a transfer and that no keyword decides SHALL get its type and category from the latest transaction in the app with the same payee. Payees SHALL be compared ignoring letter case, digits, punctuation and repeated spaces. Money out SHALL be an expense in the category of that transaction's largest expense line. Money in SHALL be income in its income category, or a refund in its expense category when that transaction was an expense.

#### Scenario: Shop seen before
- **WHEN** the latest transaction with the payee "Albert Heijn 5678" is an expense in "Groceries", and a row of money out has the payee "ALBERT HEIJN 1234"
- **THEN** the row is an expense in "Groceries"

#### Scenario: Money back from a shop
- **WHEN** the latest transaction with the payee "Zalando" is an expense in "Clothes", and a row of money in has the payee "ZALANDO"
- **THEN** the row is a refund in "Clothes"

#### Scenario: Salary
- **WHEN** the latest transaction with the payee "Acme B.V." is income in "Salary", and a row of money in has that payee
- **THEN** the row is income in "Salary"

### Requirement: Categories that history skips
Learning SHALL skip a transaction whose category for the row's direction is archived or is "To sort", and use the latest one before it. Money out SHALL learn only from transactions with an expense line. Only transactions in the app count, not other rows of the file.

#### Scenario: Still to sort
- **WHEN** the latest transaction with the payee "Kruidvat" is in "To sort", left by an earlier import, and the one before it is in "Household"
- **THEN** a new row with the payee "Kruidvat" is in "Household"

#### Scenario: Archived category
- **WHEN** the only transaction with the payee "Gym" is in the archived category "Sport"
- **THEN** a row with the payee "Gym" has no category

### Requirement: Transfer between own accounts
An entry whose other party's IBAN is the bank account number of another app account SHALL be one side of a transfer to or from that account, not income or spending. Its category SHALL be that of the latest transfer between the same two accounts when the transfer allows one, and none otherwise. Its note SHALL be the entry's note.

#### Scenario: To the savings account
- **WHEN** "Joint EUR" pays 500.00 to the IBAN of the app account "Savings"
- **THEN** the row is a transfer from "Joint EUR" to "Savings", and income and spending do not change

#### Scenario: Unknown IBAN
- **WHEN** an entry pays an IBAN that no app account has
- **THEN** the row is an expense with a learned category, or without a category to choose

### Requirement: Both sides in one file
When the file holds statements of both accounts of a transfer, each side SHALL be paired with the side of the other account that has the opposite amount, names the first account's IBAN, and has the nearest date, at most 5 days apart. A side that finds no partner SHALL be handled as a transfer with one side in the file.

#### Scenario: Two statements in one file
- **WHEN** a file holds the statements of "Joint EUR" and "Savings", with -500.00 to "Savings" on 2024-12-03 and +500.00 from "Joint EUR" on 2024-12-04
- **THEN** the check has one transfer with both rows, and no row is added

### Requirement: One side in the file
When only one side of a transfer is in the file, the check SHALL add the other side as a row in the other account, with the same date and the opposite amount, and with the line of the entry. Both accounts MUST then be in the same currency, or the row has an error in the column Account.

#### Scenario: Only the statement of the current account
- **WHEN** a file holds only the statement of "Joint EUR", with -500.00 to the IBAN of "Savings" on 2024-12-03
- **THEN** the check shows that row and an added row of +500.00 in "Savings" on 2024-12-03, and importing adds one transfer

### Requirement: Duplicate of a transfer with one side
A transfer with one side in the file SHALL be a possible duplicate when an existing transfer between the same two accounts has the same amount and, on the side of the file's account, a date at most 5 days apart. Each existing transfer SHALL match at most one in the file. Other rows follow the duplicate rules of the CSV import.

#### Scenario: The other statement a month later
- **WHEN** a user imported the statement of "Joint EUR" with a transfer of 500.00 to "Savings" on 2024-12-03, and then checks the statement of "Savings" with +500.00 from "Joint EUR" on 2024-12-04
- **THEN** that row is a possible duplicate and is skipped by default

#### Scenario: Overlapping exports
- **WHEN** a user imports the statement of November and then a statement of 15 November to 15 December
- **THEN** the entries of 15 to 30 November are possible duplicates

### Requirement: Statement without an app account
When no account has a statement's number, the check SHALL list that number once, with the currency, the number of rows, the first date, and the opening balance of its earliest statement. Its rows SHALL have an error in the column Account that names the number. An account with that number but archived is not missing.

#### Scenario: First statement of an account
- **WHEN** a file has 120 entries of the number 417164300 and no account has that number
- **THEN** the check lists 417164300 in EUR with 120 rows, and every one of those rows has an error in the column Account

### Requirement: Account for a missing number
For each missing number, the Import page SHALL offer to create an account with that number, a name the user enters, the statement's currency, and the type the user chooses. The opening balance SHALL start as that of the earliest statement and the opening date as its first date. The page SHALL also offer to give the number to an existing account without a number in that currency. Then the page SHALL check the file again.

#### Scenario: Create the account from the statement
- **WHEN** the number 417164300 is missing and the user creates the on-budget account "Joint EUR" from the Import page, keeping the opening balance from the statement
- **THEN** "Joint EUR" exists with the number 417164300, the file is checked again, and its rows have no error in the column Account

#### Scenario: Number for an account that exists
- **WHEN** the account "Joint EUR" has no number and the user gives it the missing number 417164300 on the Import page
- **THEN** "Joint EUR" has the number 417164300 and the file is checked again

### Requirement: Closing balance of the bank
For each account with a statement in the file, the summary SHALL also show the latest closing balance of the bank with its date, and whether the balance after the import at the end of that date equals it. A difference SHALL NOT block the import.

#### Scenario: Balances agree
- **WHEN** the bank's closing balance on 2024-12-31 is 2318.40 and the account would have 2318.40 at the end of that date after the import
- **THEN** the summary shows the bank's balance as matching

#### Scenario: History is missing
- **WHEN** the account would have 2000.00 at the end of the date while the bank says 2318.40
- **THEN** the summary shows both amounts and the difference, and the file can still be imported

### Requirement: Save the rows as CSV
The Import page SHALL let the user save the rows of a checked MT940 file as a CSV file in the app's format, with the values that the preview shows, also when rows have errors. Possible duplicates that would be skipped SHALL be left out of it. On unchanged data, importing that CSV file SHALL import the same transactions as importing the MT940 file.

#### Scenario: Change categories before importing
- **WHEN** a user saves the rows of a statement as CSV, changes three categories in it, and imports the CSV file
- **THEN** the transactions are imported with the changed categories

#### Scenario: Skipped duplicates are not saved
- **WHEN** a checked statement has 4 possible duplicates and the user includes one of them before saving as CSV
- **THEN** the CSV file has the included one and not the other 3

### Requirement: Description of MT940 import
The import document SHALL describe how an MT940 file is read: how accounts are found by number, how payees and notes are taken, how types and categories are chosen, how transfers between own accounts are found, and how rows without a category are sorted on the Import page before the import.

#### Scenario: Why a row is in To sort
- **WHEN** a user reads the document after a check and wonders why a row has no category
- **THEN** it says that rows without history have no category instead of going to a category "To sort", that each needs one before the file can be imported, and that sorting them teaches the next import

### Requirement: Entries of a tracking account
In a statement of a tracking account, an entry that is not a transfer between own accounts SHALL become a change row of its amount, with the payee and note read as for other entries. Money in SHALL be interest and money out SHALL be costs, unless history gives another reason. Income, expenses and refunds SHALL NOT be made for a tracking account.

#### Scenario: Interest on the savings account
- **WHEN** the statement of the tracking account "Savings" has an entry of +12.34 with the payee "ABN AMRO BANK N.V." and no history
- **THEN** the row is interest of +12.34 in "Savings", and importing raises its balance without changing income

#### Scenario: Costs of the savings account
- **WHEN** the statement of "Savings" has an entry of -1.50 from the bank
- **THEN** the row is costs of -1.50 in "Savings"

#### Scenario: Transfer to the savings account
- **WHEN** the statement of "Savings" has +500.00 from the IBAN of "Joint EUR"
- **THEN** the row is a transfer, as before

### Requirement: Reason from history
For an entry of a tracking account, the system SHALL use the reason of the latest value update in that account with the same payee, compared as payees are compared for categories, when that reason fits the amount. A market change SHALL NOT be learned, because it is not written by the bank.

#### Scenario: Dividends from a broker
- **WHEN** the latest value update in "Brokerage" with the payee "Broker N.V." is a dividend, and a statement of "Brokerage" has +40.00 from "BROKER N.V."
- **THEN** the row is a dividend of +40.00

#### Scenario: Reason that does not fit
- **WHEN** the latest value update with a payee is a dividend, and an entry of money out has that payee
- **THEN** the row is costs

### Requirement: Duplicates of tracking entries
An entry of a tracking account SHALL be a possible duplicate under the rule for change rows: an existing value update in the same account with the same date, amount and payee, whatever its reason.

#### Scenario: Overlapping statements of the savings account
- **WHEN** a user imported the statement of "Savings" for November and then checks a statement of 15 November to 15 December
- **THEN** the interest and costs of 15 to 30 November are possible duplicates

### Requirement: Rows to sort
A row whose payee has no usable history, or that has no payee, SHALL be an expense without a category for money out, and income without a category for money in. The import MUST NOT create a category for such rows. When the row is imported, its missing category SHALL be an error in its column Category, which the user fixes by choosing a category on the Import page. A row skipped as a possible duplicate SHALL have no such error.

#### Scenario: New shop
- **WHEN** a row of money out has a payee that no transaction in the app has
- **THEN** the row is an expense without a category, with the error "Choose a category." in its column Category, and the file cannot be imported

#### Scenario: Sorted on the page
- **WHEN** the only error of a statement is a row of money out without a category, and the user chooses "Groceries" for it
- **THEN** the file has no errors, and importing saves the row as an expense in "Groceries"

#### Scenario: No category is created
- **WHEN** no category "To sort" exists and a statement has rows without history, which the user sorts and imports
- **THEN** the check lists no new category for them, and no category "To sort" is created

#### Scenario: An overlapping statement
- **WHEN** a statement has 3 rows without history that are skipped as possible duplicates of transactions entered by hand
- **THEN** those 3 rows have no error, and when the user includes one of them, it has the error until it gets a category
