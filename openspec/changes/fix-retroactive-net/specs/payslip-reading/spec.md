# Spec Delta

## MODIFIED Requirements

### Requirement: Retroactive amounts
A payslip can correct earlier months in a column of its own. Each such amount SHALL be read as a separate line that is marked as retroactive, in addition to the amount of this period. When the payments of this period also have the net of all these amounts, as "Net res retroactive", that net MUST NOT be a line. The amounts of wealth, costs and cash flow do not depend on this.

#### Scenario: Allowance raised for earlier months
- **WHEN** "Insurance allow." has 700.00 EUR for this period and a retroactive difference of 240.00 EUR, and "Spec tax rate 50,00%" has 470.00 and 240.00 EUR
- **THEN** there are four lines, gross pay and taxes are each 240.00 EUR higher than for this period alone, and the net amount is the same

#### Scenario: Net of the corrections among the payments
- **WHEN** an earlier month is corrected by 300.00 EUR of salary and 120.00 EUR of tax, and "Net res retroactive" is a payment of 180.00 EUR
- **THEN** the two corrections are lines, the 180.00 EUR is not, and the lines add up to the amount paid

#### Scenario: Net that does not equal the corrections
- **WHEN** the corrections are the same, but "Net res retroactive" is 170.00 EUR
- **THEN** nothing is left out, and the file is rejected with the sum of the lines and the amount paid

#### Scenario: No corrections
- **WHEN** the column of retroactive differences is empty
- **THEN** only the amounts of this period are lines

### Requirement: A payslip adds up
The amounts that were read MUST add up to the totals of payments and deductions printed on the payslip, for this period and for retroactive differences. All lines together, without the net of retroactive amounts, MUST add up to the amount paid to the bank account. Otherwise the system SHALL reject the file and say which total differs.

#### Scenario: Total differs
- **WHEN** the deductions that were read add up to 1600.00 and the payslip says 1620.00
- **THEN** the file is rejected, and the message has both amounts

#### Scenario: Other amount paid
- **WHEN** all lines add up to 3880.00 EUR and the payslip says that 3900.00 EUR was paid
- **THEN** the file is rejected, and the message has both amounts
