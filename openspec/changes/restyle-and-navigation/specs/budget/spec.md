# Spec Delta

## ADDED Requirements

### Requirement: Type assigned amounts in the table
On a screen at least 1024 pixels wide, the budget SHALL let a user type the assigned amount of a category directly in its row. The amount is saved when the user presses Enter or leaves the field, and Enter goes to the next category. Escape SHALL restore the saved amount. The existing rules for assignments apply.

#### Scenario: Plan a month with the keyboard
- **WHEN** a user types 400 for "Groceries", presses Enter, and types 120 for the next category and presses Enter
- **THEN** both amounts are saved, and Ready to Assign is 520.00 lower

#### Scenario: Not an amount
- **WHEN** a user types "4oo" and leaves the field
- **THEN** nothing is saved, the typed text stays, and a message at the field says what is wrong

#### Scenario: The other person was faster
- **WHEN** the assigned amount was changed by the other user after the page was loaded
- **THEN** the typed amount is not saved, and a message at the field offers to load the newer amount

#### Scenario: Leave without a change
- **WHEN** a user goes through the fields without changing anything
- **THEN** nothing is saved

### Requirement: Category beside the table
On a screen at least 1024 pixels wide, choosing a category in the budget SHALL show it beside the table: how its available amount is made up, a link to its entries, and moving money to or from it.

#### Scenario: Cover an overspent category
- **WHEN** a user chooses the overspent category "Going out" and covers it from "Household"
- **THEN** both rows and Ready to Assign show the new amounts, and "Going out" stays open beside the table

#### Scenario: Phone
- **WHEN** a user opens the budget on a phone
- **THEN** assigning and moving money open below the category, as before
