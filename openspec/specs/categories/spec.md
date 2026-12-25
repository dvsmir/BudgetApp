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
The system SHALL let a user archive a category and restore it. An archived category SHALL stay on its existing entries and MUST NOT be available for new ones. The system MUST reject archiving an expense category that has an available amount other than zero in any currency, with all recorded months included.

#### Scenario: Archive a used category
- **WHEN** a user archives a category that has expenses
- **THEN** those expenses keep the category, and it is no longer offered for new expenses

#### Scenario: Money is left
- **WHEN** a user tries to archive "Renovation" while it has 120.00 EUR available
- **THEN** it is not archived, and the message says that 120.00 EUR must be moved first

#### Scenario: Category is overspent
- **WHEN** a user tries to archive a category that has -2000.00 RUB available
- **THEN** it is not archived, and the message says that 2000.00 RUB must be covered first

### Requirement: Delete an unused category
The system SHALL let a user delete a category only when no entry, no assignment and no planned income uses it.

#### Scenario: Delete a used category
- **WHEN** a user tries to delete a category that an expense uses
- **THEN** the deletion is rejected with a message that suggests archiving

#### Scenario: Delete a category with assigned money
- **WHEN** a user tries to delete a category that has 100.00 EUR assigned and no entries
- **THEN** the deletion is rejected and the assignment is kept

#### Scenario: Delete a category with planned income
- **WHEN** a user tries to delete the income category "Bonus", which has 500.00 EUR planned and no entries
- **THEN** the deletion is rejected and the plan is kept

### Requirement: Group expense categories
The system SHALL let a user create, rename and delete groups for expense categories, and put each expense category in one group or in none. Group names MUST be unique, ignoring letter case. Income categories have no groups. Groups do not affect amounts.

#### Scenario: Put categories in a group
- **WHEN** a user creates the group "Home" and puts "Household" and "Repairs" in it
- **THEN** both are listed under "Home", and their entries and budget amounts do not change

#### Scenario: Delete a group
- **WHEN** a user deletes the group "Home", which has two categories
- **THEN** both categories are kept without a group

#### Scenario: Group for income
- **WHEN** a request puts the income category "Salary" in a group
- **THEN** the request is rejected

### Requirement: Order of expense categories
The system SHALL let a user change the order of groups and of the expense categories in a group. Every list of expense categories in the web app SHALL use these groups and this order, with categories without a group at the end. A new category SHALL be added at the end of its group.

#### Scenario: Move a category up
- **WHEN** a user moves "Groceries" above "Going out"
- **THEN** "Groceries" comes first in the budget, on the categories screen and when choosing a category for an expense, for both users

#### Scenario: After the upgrade
- **WHEN** a household that already has categories upgrades to this version
- **THEN** all expense categories are without a group and in alphabetical order
