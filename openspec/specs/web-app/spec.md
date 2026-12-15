# web-app Specification

## Purpose

Describes what all pages of the web app have in common, so that both people find their way, read amounts easily and can work on a computer as well as on a phone.

## Requirements

### Requirement: Main menu
Every page SHALL show the same menu at the top, on every device. It SHALL contain the pages for daily use, mark the current one and contain the settings menu. It MUST NOT contain an action such as adding a transaction.

#### Scenario: Go to another page
- **WHEN** a user on the budget chooses "Transactions" in the menu
- **THEN** the Transactions page opens and is marked as the current one

#### Scenario: Menu on a phone
- **WHEN** a user opens the app on a screen 360 pixels wide
- **THEN** all pages for daily use and the settings menu are visible on one line without scrolling

### Requirement: Settings menu
The settings menu SHALL contain accounts, categories and tags, the name of the logged-in user, and logging out. These pages MUST NOT be in the main menu itself.

#### Scenario: Add a category
- **WHEN** a user opens the settings menu and chooses "Categories"
- **THEN** the page for maintaining categories opens, and the settings menu is closed and marked as the current place

#### Scenario: Use the keyboard
- **WHEN** a user opens the settings menu with the keyboard and presses Escape
- **THEN** the menu closes and the keyboard is back on the button that opened it

#### Scenario: Start with an empty ledger
- **WHEN** a user opens the Transactions page or the budget while no account exists
- **THEN** the page leads directly to adding an account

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
Addresses from earlier versions SHALL lead to the page that replaced them, with their filter.

#### Scenario: Saved link to filtered entries
- **WHEN** a user opens a saved link to the old entries page with an account and a month
- **THEN** the Transactions page opens with that account and month
