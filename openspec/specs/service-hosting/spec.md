# service-hosting Specification

## Purpose

Lets the household run the app on its own machine as one container, reach it securely from its own devices, and not lose data.

## Requirements

### Requirement: Single container
The system SHALL run as one container that serves both the web app and the API on one port. It MUST NOT need another service, such as a separate database or proxy, or internet access to work.

#### Scenario: Start without other services
- **WHEN** the operator starts the container with a mounted data folder on a network without internet access
- **THEN** the web app opens from another device on the same network and all features work

### Requirement: Data survives replacement of the container
The system SHALL keep the database, certificates and backups in one data folder outside the container.

#### Scenario: Replace the container
- **WHEN** the operator removes the container and starts a new one with the same data folder
- **THEN** all entries, users and certificates are still there

### Requirement: HTTPS only
The system SHALL serve the web app and the API only over HTTPS.

#### Scenario: Request over plain HTTP
- **WHEN** a device sends a plain HTTP request to the service
- **THEN** it receives no app content and no household data

### Requirement: Self-signed certificate by default
When the operator has not provided a certificate, the system SHALL create a self-signed one and SHALL reuse it on later starts. It SHALL cover `localhost`, the name of the computer when it is passed on, alone and with `.local`, and any more host names and IP addresses from the settings. A random name that the container got by itself MUST NOT be covered. The system SHALL create a new certificate at start when these names have changed or the certificate expires within 30 days.

#### Scenario: First start
- **WHEN** the service starts for the first time without a provided certificate and with the computer name "homepc"
- **THEN** it serves HTTPS with a self-signed certificate that is valid for homepc, homepc.local and localhost

#### Scenario: More names
- **WHEN** the settings also have budget.example.com
- **THEN** the certificate is valid for that name too

#### Scenario: Restart
- **WHEN** the service restarts with the same settings
- **THEN** it uses the same certificate, so devices that accepted it are not asked again

#### Scenario: Upgrade without a computer name
- **WHEN** a new container replaces the old one, and neither got the name of the computer
- **THEN** the certificate stays the same, although the containers have different random names

### Requirement: Certificate provided by the operator
The system SHALL use the operator's own certificate and key when they are set. If they are missing or invalid, the service MUST refuse to start with a clear message and MUST NOT fall back to a self-signed certificate.

#### Scenario: Own certificate
- **WHEN** the operator sets a valid certificate and key
- **THEN** the service uses them

#### Scenario: Wrong file path
- **WHEN** the operator sets a certificate path that does not exist
- **THEN** the service does not start and the message names the missing file

### Requirement: Daily backups
The system SHALL save a complete, consistent copy of the database to the data folder at least once every 24 hours while it runs, without interrupting use. It SHALL keep the latest 30 copies and delete older ones only after a new copy succeeds.

#### Scenario: Start after a long stop
- **WHEN** the service starts and the latest backup is more than 24 hours old
- **THEN** it makes a new backup

#### Scenario: More than 30 copies
- **WHEN** the 31st backup succeeds
- **THEN** the oldest one is deleted and 30 remain

#### Scenario: Backup fails
- **WHEN** a backup cannot be written
- **THEN** the failure is logged, the app keeps working and no older backup is deleted

### Requirement: Restore from a backup
The system SHALL start from a backup that the operator has put in place of the database, and SHALL show the data as it was when the backup was made.

#### Scenario: Restore
- **WHEN** the operator stops the service, replaces the database with a backup by following the documented steps, and starts the service
- **THEN** the app shows the entries and balances from the time of the backup

### Requirement: Ready-made image
Each version of the app SHALL be available as a container image that anyone can download without an account, for computers with x86-64 and with 64-bit ARM processors. The image MUST NOT have a certificate, a key, a user or household data.

#### Scenario: Install without the source code
- **WHEN** a user with Docker runs the documented start command
- **THEN** Docker downloads the image and the app starts, and the user needs neither the source code nor an own address in the command

#### Scenario: Which version runs
- **WHEN** the service starts
- **THEN** its log says the version

### Requirement: Address to open
At start, the log SHALL say the address with which the app can be opened. Without the name of the computer, it SHALL name `localhost` and say how to pass the name for other devices.

#### Scenario: Name of the computer is known
- **WHEN** the service starts with the computer name "homepc"
- **THEN** the log names `https://homepc.local:8443`
