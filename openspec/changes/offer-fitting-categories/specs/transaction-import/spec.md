# Spec Delta

## MODIFIED Requirements

### Requirement: Change the category of a row
The Import page SHALL let the user choose the category of an income, expense, refund or transfer row, for a file in any format. Money out SHALL offer expense categories. Money in SHALL offer the categories of its selected type: an income category makes the row income, and an expense category makes it a refund. A transfer SHALL offer expense categories only where a transfer allows one, and no category. Value rows SHALL NOT change.

#### Scenario: Sort a card payment
- **WHEN** a row of -42.10 at "ALBERT HEIJN 1234" has no category and the user chooses "Groceries"
- **THEN** the row is an expense in "Groceries", and importing saves it so

#### Scenario: Money back
- **WHEN** a row of +35.00 from "ZALANDO" is income without a category and the user selects Refund and chooses the expense category "Clothes"
- **THEN** the row is a refund in "Clothes"

#### Scenario: Transfer between two budget accounts
- **WHEN** a row is a EUR transfer between two on-budget EUR accounts
- **THEN** the page offers no category for it

## ADDED Requirements

### Requirement: Income or refund for money in
For a row of money in, the Import page SHALL let the user select income or refund, starting with the type of the row. Income SHALL offer only income categories, and refund only expense categories. A new category typed for the row SHALL have the type that is offered. Selecting a type SHALL NOT change the row until a category is chosen.

#### Scenario: Income offers income categories
- **WHEN** the user opens the category of an income row, and the app has the income category "Salary" and the expense category "Groceries"
- **THEN** Income is selected, "Salary" is offered and "Groceries" is not

#### Scenario: Refund offers expense categories
- **WHEN** the user opens the category of a refund row
- **THEN** Refund is selected and only expense categories are offered

#### Scenario: Select a type without choosing a category
- **WHEN** an income row is in "Salary", and the user selects Refund and closes the editor
- **THEN** the row is still income in "Salary"

#### Scenario: New category for a refund
- **WHEN** the user selects Refund for a row of money in and types the new category "Bikes"
- **THEN** the row is a refund in "Bikes", and the check lists "Bikes" as a new expense category

#### Scenario: Undo a change of the type
- **WHEN** the user has made an income row a refund in "Clothes" and undoes the change
- **THEN** the row is income again, and the editor selects Income and offers only income categories
