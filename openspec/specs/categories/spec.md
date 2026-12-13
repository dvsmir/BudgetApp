# categories Specification

## Purpose

Describes where the household's money comes from and what it is for, so that income and spending can be grouped now and spending can be budgeted later.

## Requirements

### Requirement: Maintain categories
The system SHALL let a user create and rename income categories and expense categories in the same way. Names MUST be unique within each of the two lists, ignoring letter case. A category is not tied to a currency.

#### Scenario: Create an expense category
- **WHEN** a user creates the expense category "Groceries"
- **THEN** it can be chosen for expenses and refunds in EUR, USD and RUB accounts

#### Scenario: Create an income category
- **WHEN** a user creates the income category "Salary"
- **THEN** it can be chosen for income in EUR, USD and RUB accounts

#### Scenario: Duplicate name
- **WHEN** a user creates the expense category "groceries" while the expense category "Groceries" exists
- **THEN** the request is rejected with a message that the name is taken

#### Scenario: Same name in both lists
- **WHEN** a user creates the income category "Gifts" while the expense category "Gifts" exists
- **THEN** both categories exist independently

#### Scenario: Rename a used category
- **WHEN** a user renames "Groceries" to "Food"
- **THEN** all existing entries in that category show "Food"

### Requirement: A category stays in its list
The system MUST NOT allow an income category to become an expense category, or the reverse.

#### Scenario: Change the list of a category
- **WHEN** a request changes the income category "Interest" to an expense category
- **THEN** the request is rejected and the category is unchanged

### Requirement: Archive a category
The system SHALL let a user archive a category and restore it. An archived category SHALL stay on its existing entries and MUST NOT be available for new ones.

#### Scenario: Archive a used category
- **WHEN** a user archives a category that has expenses
- **THEN** those expenses keep the category, and it is no longer offered for new expenses

### Requirement: Delete an unused category
The system SHALL let a user delete a category only when no entry uses it.

#### Scenario: Delete a used category
- **WHEN** a user tries to delete a category that an expense uses
- **THEN** the deletion is rejected with a message that suggests archiving
