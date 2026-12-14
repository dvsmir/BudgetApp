# Spec Delta

## MODIFIED Requirements

### Requirement: Budget screen
The web app SHALL show the budget of one month and one currency at a time, with categories in their groups and order, and group totals. It SHALL offer every currency that has an on-budget account, show the Ready to Assign amount of each, and work on a screen 360 pixels wide without horizontal scrolling.

#### Scenario: Open the app
- **WHEN** a user opens the app in a month after budgeting started and chooses the budget in the menu
- **THEN** it shows the budget of the current month

#### Scenario: Problem in another currency
- **WHEN** a user views the EUR budget while too much is assigned in RUB
- **THEN** the negative RUB amount is visible without switching to the RUB budget

#### Scenario: Few categories in one currency
- **WHEN** only two of twenty categories are used in RUB and the user chooses to hide unused categories
- **THEN** the RUB budget lists those two, and the choice is remembered on that device
