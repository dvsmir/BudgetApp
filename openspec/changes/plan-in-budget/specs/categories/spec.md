# Spec Delta

## MODIFIED Requirements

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
