# tags Specification

## Purpose

Attributes spending to projects, such as a renovation or a trip, across categories, accounts and currencies, without changing what the spending is.

## Requirements

### Requirement: Maintain tags
The system SHALL let a user create and rename tags. Tag names MUST be unique, ignoring letter case.

#### Scenario: Create a tag
- **WHEN** a user creates the tag "Renovation"
- **THEN** it can be added to expenses and refunds

#### Scenario: Duplicate name
- **WHEN** a user creates "renovation" while "Renovation" exists
- **THEN** the request is rejected with a message that the name is taken

#### Scenario: Rename a used tag
- **WHEN** a user renames a tag that is on existing entries
- **THEN** all those entries show the new name

### Requirement: Tag expense and refund lines
The system SHALL let a user add any number of tags to each expense line and refund line, and remove them later. Tags are optional. Lines of other types MUST NOT have tags.

#### Scenario: Tag part of a receipt
- **WHEN** a receipt has a 60.00 line for Groceries and a 27.40 line for Household, and the user adds "Renovation" only to the second line
- **THEN** only 27.40 is attributed to "Renovation"

#### Scenario: Several projects
- **WHEN** a user adds two tags to one expense line
- **THEN** the full amount of the line is attributed to each of the two tags

#### Scenario: Refund for a project
- **WHEN** a user adds a tag to a refund line
- **THEN** the refund reduces the spending attributed to that tag

#### Scenario: Tag on income
- **WHEN** a request adds a tag to an income line
- **THEN** the request is rejected

### Requirement: Tags do not affect money
Adding, removing, renaming or archiving a tag MUST NOT change an entry's type, category or amount, any account balance, or any total that is not filtered by tag.

#### Scenario: Add a tag to an existing expense
- **WHEN** a user adds a tag to an expense of 50.00 in the category "Household"
- **THEN** it is still an expense of 50.00 in "Household", and the account balance and the month's spending do not change

### Requirement: Archive a tag
The system SHALL let a user archive a tag and restore it. An archived tag SHALL stay on its existing lines and remain available for filtering, and MUST NOT be available for new lines.

#### Scenario: Finish a project
- **WHEN** a user archives the tag of a finished project
- **THEN** it is no longer offered when adding expenses, and the user can still filter by it to see what the project cost

### Requirement: Delete an unused tag
The system SHALL let a user delete a tag only when no line uses it.

#### Scenario: Delete a used tag
- **WHEN** a user tries to delete a tag that is on an expense line
- **THEN** the deletion is rejected with a message that suggests archiving
