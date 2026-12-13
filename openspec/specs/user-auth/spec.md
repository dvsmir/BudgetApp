# user-auth Specification

## Purpose

Makes sure only members of the household can see or change the household's financial data, and shows which member entered each record.

## Requirements

### Requirement: Users are created by the operator
The system SHALL let the person who runs the service create a user with a name and password through a command in the container. The system MUST NOT offer sign-up through the web app or the API.

#### Scenario: Create a user
- **WHEN** the operator runs the command with a new user name and enters a password
- **THEN** that person can log in with the name and password

#### Scenario: Name already taken
- **WHEN** the operator runs the command with a user name that already exists
- **THEN** the command fails with a clear message and the existing user is unchanged

### Requirement: Operator can reset a password
The system SHALL let the operator set a new password for an existing user through a command in the container. Setting a new password MUST end all of that user's sessions.

#### Scenario: Reset a forgotten password
- **WHEN** the operator sets a new password for a user who is logged in on a phone
- **THEN** the old password stops working and the phone must log in again

### Requirement: Login with name and password
The system SHALL start a session when a user submits a correct name and password. A failed login MUST NOT reveal whether the name or the password was wrong.

#### Scenario: Successful login
- **WHEN** a user submits the correct name and password
- **THEN** the user is logged in and sees the household's data

#### Scenario: Failed login
- **WHEN** someone submits an unknown name, or a known name with a wrong password
- **THEN** the login is rejected with the same message in both cases

### Requirement: Sessions last across visits
The system SHALL keep a user logged in on a device until the user logs out or does not use the app on that device for 30 days. Sessions MUST survive a restart of the service.

#### Scenario: Return after a restart
- **WHEN** a logged-in user opens the app after the service was restarted
- **THEN** the user is still logged in

#### Scenario: Long inactivity
- **WHEN** a user opens the app on a device where it was not used for more than 30 days
- **THEN** the user is asked to log in

#### Scenario: Logout
- **WHEN** a user logs out
- **THEN** the session on that device ends and cannot be used again

### Requirement: Data requires login
The system SHALL reject every request to read or change household data without a valid session.

#### Scenario: Request without a session
- **WHEN** a request for accounts arrives without a valid session
- **THEN** it is rejected as unauthenticated and returns no household data

### Requirement: Household data is shared
The system SHALL let every user see and change all household data, and SHALL record which user created each transaction and transfer.

#### Scenario: See an entry made by someone else
- **WHEN** one user adds an expense and another user opens the transaction list
- **THEN** the other user sees the expense with the name of the person who added it, and can edit it
