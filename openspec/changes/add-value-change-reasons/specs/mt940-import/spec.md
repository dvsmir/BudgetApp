# Spec Delta

## ADDED Requirements

### Requirement: Entries of a tracking account
In a statement of a tracking account, an entry that is not a transfer between own accounts SHALL become a change row of its amount, with the payee and note read as for other entries. Money in SHALL be interest and money out SHALL be costs, unless history gives another reason. Income, expenses and refunds SHALL NOT be made for a tracking account.

#### Scenario: Interest on the savings account
- **WHEN** the statement of the tracking account "Savings" has an entry of +12.34 with the payee "ABN AMRO BANK N.V." and no history
- **THEN** the row is interest of +12.34 in "Savings", and importing raises its balance without changing income

#### Scenario: Costs of the savings account
- **WHEN** the statement of "Savings" has an entry of -1.50 from the bank
- **THEN** the row is costs of -1.50 in "Savings"

#### Scenario: Transfer to the savings account
- **WHEN** the statement of "Savings" has +500.00 from the IBAN of "Joint EUR"
- **THEN** the row is a transfer, as before

### Requirement: Reason from history
For an entry of a tracking account, the system SHALL use the reason of the latest value update in that account with the same payee, compared as payees are compared for categories, when that reason fits the amount. A market change SHALL NOT be learned, because it is not written by the bank.

#### Scenario: Dividends from a broker
- **WHEN** the latest value update in "Brokerage" with the payee "Broker N.V." is a dividend, and a statement of "Brokerage" has +40.00 from "BROKER N.V."
- **THEN** the row is a dividend of +40.00

#### Scenario: Reason that does not fit
- **WHEN** the latest value update with a payee is a dividend, and an entry of money out has that payee
- **THEN** the row is costs

### Requirement: Duplicates of tracking entries
An entry of a tracking account SHALL be a possible duplicate under the rule for change rows: an existing value update in the same account with the same date, amount and payee, whatever its reason.

#### Scenario: Overlapping statements of the savings account
- **WHEN** a user imported the statement of "Savings" for November and then checks a statement of 15 November to 15 December
- **THEN** the interest and costs of 15 to 30 November are possible duplicates
