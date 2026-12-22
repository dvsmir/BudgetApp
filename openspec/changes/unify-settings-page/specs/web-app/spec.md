# Spec Delta

## ADDED Requirements

### Requirement: Settings page
One page SHALL hold everything that the household configures, in the sections accounts, categories, tags and configuration file, in this order. Links at the top of the page SHALL lead to each section. After the sections, the page SHALL show the name of the logged-in user and logging out.

#### Scenario: Configure without changing the page
- **WHEN** a user on the Settings page adds a category, renames a tag and archives a category
- **THEN** each change shows in its section, and the user is still on the Settings page

#### Scenario: Go to a section
- **WHEN** a user on a phone opens Settings and chooses "Tags" at the top
- **THEN** the page scrolls to the tags

#### Scenario: Load a configuration file
- **WHEN** a user loads a configuration file that creates categories and accounts
- **THEN** the sections of accounts and categories on the same page show them without reloading it

#### Scenario: Log out
- **WHEN** a user chooses "Log out" on the Settings page
- **THEN** the login screen appears

### Requirement: Accounts on the Settings page
The section of accounts SHALL list on-budget and tracking accounts with their balances and numbers, and archived ones folded with their count. Choosing an account SHALL open its own page, and saving or deleting it there SHALL lead back to the section.

#### Scenario: Change an account
- **WHEN** a user chooses "Savings" on the Settings page, renames it to "Reserve" and saves
- **THEN** the Settings page is shown at its accounts, with "Reserve" in the list

#### Scenario: An archived account
- **WHEN** one account is archived
- **THEN** the section says "Archived (1)", and shows the account after a click on it

### Requirement: Start with an empty ledger
While no account exists, the Transactions page and the budget SHALL lead directly to adding an account, and the section of accounts on the Settings page SHALL offer adding an account and loading a configuration file.

#### Scenario: Transactions without an account
- **WHEN** a user opens the Transactions page or the budget while no account exists
- **THEN** the page leads directly to adding an account

#### Scenario: Settings without an account
- **WHEN** a user opens the Settings page while no account exists
- **THEN** the section of accounts leads to adding an account and to the section of the configuration file

## MODIFIED Requirements

### Requirement: Main menu
Every page SHALL show the same menu at the top, on every device. It SHALL contain the pages for daily use and the Settings page, and mark the current one. The page of an account SHALL count as the Settings page. The menu MUST NOT contain an action such as adding a transaction.

#### Scenario: Go to another page
- **WHEN** a user on the budget chooses "Transactions" in the menu
- **THEN** the Transactions page opens and is marked as the current one

#### Scenario: Open the settings
- **WHEN** a user chooses "Settings" in the menu
- **THEN** the Settings page opens and is marked as the current one, also while the user is on the page of an account

#### Scenario: Menu on a phone
- **WHEN** a user opens the app on a screen 360 pixels wide
- **THEN** all pages for daily use and Settings are visible on one line without scrolling

### Requirement: Old addresses
Addresses from earlier versions SHALL lead to the page that replaced them, with their filter. The addresses of the pages of accounts, categories and tags SHALL lead to their sections on the Settings page.

#### Scenario: Saved link to filtered entries
- **WHEN** a user opens a saved link to the old entries page with an account and a month
- **THEN** the Transactions page opens with that account and month

#### Scenario: Saved link to the categories
- **WHEN** a user opens a saved link to the old Categories page
- **THEN** the Settings page opens at the categories

## REMOVED Requirements

### Requirement: Settings menu
**Reason**: The Settings page takes its place, so there is no menu to open. Its scenario "Start with an empty ledger" is a requirement of its own now.
**Migration**: **Settings** in the main menu opens the page with accounts, categories and tags. The name of the user and logging out are at its end.
