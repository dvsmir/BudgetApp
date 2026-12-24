# web-app Specification

## Purpose

Describes what all pages of the web app have in common, so that both people find their way, read amounts easily and can work on a computer as well as on a phone.

## Requirements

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

### Requirement: One look
The web app SHALL use one dark theme with the colors and fonts of the household's other sites, whatever the device prefers. Color alone MUST NOT carry a meaning. Normal text SHALL have a contrast of at least 4.5 to 1 with its background.

#### Scenario: Device with a light theme
- **WHEN** a user opens the app on a device that prefers light colors
- **THEN** the app is dark, including form fields, date pickers and scroll bars

#### Scenario: Overspent category
- **WHEN** a category is overspent
- **THEN** a word says so, not only the color of the amount

### Requirement: Same letters in every language
The web app SHALL show Latin and Cyrillic letters and the signs of all three currencies in its own fonts. It MUST NOT load fonts from another site.

#### Scenario: Russian name
- **WHEN** an account is named "Карта" and has a balance in rubles
- **THEN** the name and the ruble sign have the same fonts as the text around them, also when the household has no internet connection

### Requirement: Computer and phone
Every page SHALL work from 360 pixels wide, and the page as a whole MUST NOT scroll sideways. On a screen at least 1024 pixels wide, a form for one item of a list SHALL open beside the list. On a screen wide enough for both, the list SHALL keep its width and place when the form opens or closes. On a narrower screen the form SHALL take the place of the list.

#### Scenario: Form on a computer
- **WHEN** a user opens a transaction on a screen 1440 pixels wide
- **THEN** the form is to the right of the list, and the list keeps its width, its place and its filter

#### Scenario: Form on a phone
- **WHEN** a user opens a transaction on a phone and then goes back
- **THEN** the form was shown alone, and the list appears again with the same filter

#### Scenario: Text field on a phone
- **WHEN** a user taps a text field on an iPhone
- **THEN** the page does not zoom in

### Requirement: Old addresses
Addresses from earlier versions SHALL lead to the page that replaced them, with their filter. The addresses of the pages of accounts, categories and tags SHALL lead to their sections on the Settings page.

#### Scenario: Saved link to filtered entries
- **WHEN** a user opens a saved link to the old entries page with an account and a month
- **THEN** the Transactions page opens with that account and month

#### Scenario: Saved link to the categories
- **WHEN** a user opens a saved link to the old Categories page
- **THEN** the Settings page opens at the categories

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
