# Spec Delta

## MODIFIED Requirements

### Requirement: Keywords of a category
The Settings page SHALL let the user add keywords to each income and expense category and remove them. A keyword MUST NOT be empty, and a category MUST NOT have the same keyword twice, ignoring letter case and repeated spaces. The same keyword MAY belong to several categories.

#### Scenario: Keywords of a food category
- **WHEN** a user adds the keywords "ALBERT HEIJN", "JUMBO" and "VOMAR" to the expense category "Groceries"
- **THEN** the category lists these keywords

#### Scenario: The same keyword twice
- **WHEN** a user adds "jumbo" to "Groceries", which has "JUMBO"
- **THEN** the keyword is rejected with a message that the category has it

### Requirement: The longest keyword wins
When keywords of several categories or accounts match a row, the longest keyword SHALL decide. With keywords of equal length, categories in the order of the Settings page SHALL come before accounts, and accounts in the order of the accounts list.

#### Scenario: A more precise keyword
- **WHEN** "Groceries" has "ALBERT HEIJN" and "Delivery" has "ALBERT HEIJN ONLINE"
- **THEN** a row with the payee "ALBERT HEIJN ONLINE" is in "Delivery", and one with "ALBERT HEIJN 1391" is in "Groceries"

#### Scenario: Payee and note
- **WHEN** "Transport" has "WWW.OVPAY.NL" and "Groceries" has "AH", and a row has the payee "AH TO GO" and the note "WWW.OVPAY.NL"
- **THEN** the row is in "Transport"
