# Tasks

## 1. Service

- [ ] 1.1 Cover the name of the computer in the certificate, and verify with unit tests for a plain name, a name from macOS, a longer name, the random name of a container, a name that is not valid, and more names from the settings
- [ ] 1.2 Say the version and the address in the log, set the version to 1.0.0, and verify with a browser test that starts the container with a name and without one, and compares the names in the certificate and the certificate after a replacement

## 2. Image

- [ ] 2.1 Build for ARM too, and verify that the ARM image starts, creates a user and serves the web app
- [ ] 2.2 Verify that the image has no certificate, key or data

## 3. Documentation

- [ ] 3.1 Use the ready-made image and the name of the computer in `README.md` and `docs/operations.md`, and move building to `docs/development.md` with the steps to publish a version. Verify that no command has an address of a computer
- [ ] 3.2 Verify that the documented start command works on this computer with a test name, port and volume

## 4. Publish

- [ ] 4.1 Publish 1.0.0 and verify that both processors are there, and that it can be downloaded without an account
