# Spec Delta

## MODIFIED Requirements

### Requirement: Save the configuration
The Settings page SHALL save every category and account that is not archived as a configuration file with all its columns: expense categories in the order of the page with their groups, then income categories, then accounts in the order of the accounts list, each with its keywords, and each account with its currency, type, opening balance and date, and number.

#### Scenario: Set up another app
- **WHEN** a user saves the configuration of an app and loads the file into an empty app
- **THEN** the empty app has the same groups, categories and accounts in the same order, with the same keywords, numbers, currencies, types and opening balances and dates
