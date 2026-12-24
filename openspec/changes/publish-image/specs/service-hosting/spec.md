# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
