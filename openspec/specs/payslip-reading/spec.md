# payslip-reading Specification

## Purpose

Reads the amounts of a payslip from its PDF, so that the household does not have to type them, and leaves everything it is not sure of to the user.

## Requirements

### Requirement: Read a payslip
The user SHALL be able to choose one or more PDF files on the Deductions page. For each payslip in the supported layout, the system SHALL read the employer, the period, the processing date and each payment and deduction. Nothing SHALL be saved before the user confirms. A file SHALL be read by the household's own server and MUST NOT be sent anywhere else.

#### Scenario: Payslip of a month
- **WHEN** a user chooses a payslip of March 2026 with "Salary 5000,00", "Correction 30% 1500,00-" and "Wage tax 1400,00"
- **THEN** the form shows the employer, "March 2026", and these lines with 5000.00, -1500.00 and 1400.00 EUR

#### Scenario: Other columns
- **WHEN** a line also has amounts that are taxable or for the year to date
- **THEN** neither of them is read

#### Scenario: Line without an amount of this period
- **WHEN** a payment has an amount only for the year to date
- **THEN** it is not read as a line

#### Scenario: Lines that are not money paid
- **WHEN** the payslip lists worked days, taxable wages or a tax credit below the deductions
- **THEN** they are not read as lines

#### Scenario: Several files
- **WHEN** a user chooses the payslips of three months
- **THEN** each is shown with its own lines and is saved by itself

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

### Requirement: File that cannot be read
The system SHALL reject a file that is not a PDF, is damaged, is larger than 2 MB, has no text, or has another layout, with a message that says why. It SHALL offer to enter the pay details by hand. Other files that were chosen at the same time SHALL still be read.

#### Scenario: Scanned payslip
- **WHEN** a user chooses a PDF that contains only a picture
- **THEN** the message says that it has no text to read

#### Scenario: Payslip of another payroll service
- **WHEN** a user chooses a payslip with an unknown layout
- **THEN** the message says that the layout is not supported, and nothing is guessed

### Requirement: Group of a line
The system SHALL suggest a group for each line that was read: the one that the latest payslip of the same employer has for the same description among payments or deductions, or else the usual one of a known description. A line without a suggestion SHALL be left open, and saving MUST be unavailable until the user chooses its group.

#### Scenario: Known descriptions
- **WHEN** the first payslip has "Salary", "Travel allowance" and "Wage tax"
- **THEN** they are suggested as pay, allowances and taxes

#### Scenario: Unknown deduction
- **WHEN** a payslip has a deduction "Sports club" that no earlier payslip had
- **THEN** it is marked as open, and the user chooses its group before saving

#### Scenario: Learned group
- **WHEN** the user chose pension for "Contribution fund" in March
- **THEN** the payslip of April suggests pension for it

#### Scenario: Same words on both sides
- **WHEN** "Canteen lunch" is both a payment and a deduction
- **THEN** each has its own group

#### Scenario: Description with a percentage
- **WHEN** "Spec tax rate 50,00%" was in the group taxes and the next payslip has "Spec tax rate 49,50%"
- **THEN** taxes are suggested for it

### Requirement: The same payslip twice
The system SHALL recognize a payslip that is already saved by its employer, employee number, period and run number, and MUST NOT save it again. It SHALL lead to the saved one.

#### Scenario: Choose a file again
- **WHEN** a user chooses the payslip of March for the second time
- **THEN** it is shown as already saved, with a link to it

#### Scenario: Second payslip of a month
- **WHEN** March has another payslip with a different run number, for a bonus
- **THEN** it can be saved too

### Requirement: Personal data of a payslip
The system SHALL keep only the employer, the period, the date, the lines and what is needed to recognize the payslip. The file, the address, the date of birth, the citizen service number and the bank account number MUST NOT be saved or written to the log.

#### Scenario: After saving
- **WHEN** a payslip was read and saved
- **THEN** neither the database nor the log contains its file, its address or its bank account number
