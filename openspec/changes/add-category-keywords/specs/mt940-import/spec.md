# Spec Delta

## MODIFIED Requirements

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
