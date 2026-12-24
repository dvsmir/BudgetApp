# Spec Delta

## MODIFIED Requirements

### Requirement: Main menu
Every page SHALL show the same menu at the top, on every device. It SHALL contain the pages for daily use and the Settings page, and mark the current one. The page of an account SHALL count as the Settings page. The Deductions page SHALL have a place of its own after the transactions, and the Trends page after the Deductions page. On a narrow phone, Settings MAY be a symbol with that name for screen readers. The menu MUST NOT contain an action such as adding a transaction.

#### Scenario: Go to another page
- **WHEN** a user on the budget chooses "Transactions" in the menu
- **THEN** the Transactions page opens and is marked as the current one

#### Scenario: Open the settings
- **WHEN** a user chooses "Settings" in the menu
- **THEN** the Settings page opens and is marked as the current one, also while the user is on the page of an account

#### Scenario: Deductions page
- **WHEN** a user chooses "Deductions" in the menu, or the link in the list of income on the dashboard
- **THEN** the Deductions page opens and is marked as the current one

#### Scenario: Menu on a phone
- **WHEN** a user opens the app on a screen 360 pixels wide
- **THEN** all pages for daily use, Trends and Settings are visible on one line without scrolling, with Settings as a symbol

#### Scenario: Trends page
- **WHEN** a user chooses "Trends" in the menu
- **THEN** the Trends page opens and is marked as the current one
