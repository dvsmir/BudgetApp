# Proposal

## Why

To get the app, a user has to download the source code and build it. The start command also asks for the address of the user's own computer, and the certificate stops fitting when the router changes that address.

This serves none of the questions about wealth, costs and cash flow. It changes how the app is installed, and no amount.

## What Changes

- A ready-made image in the GitHub registry, `ghcr.io/dvsmir/budgetapp`, for computers with Intel, AMD and ARM processors. The first version is 1.0.0.
- The certificate covers the name of the computer, which the start command passes on, for example `homepc` and `homepc.local`. The command is the same for everyone and has no address.
- `BUDGET_TLS_NAMES` is only for more names, such as an own domain. `localhost` is always covered.
- The log says the version and the address to open.
- The README and the operations guide use the ready-made image. Building it is described for developers.

### Out of scope

- Building or publishing the image automatically on GitHub. Versions are published by hand for now.
- A certificate that devices trust without installing it.
- A Compose file. It cannot look up the name of the computer.
- Installers without Docker.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `service-hosting`: a ready-made image, and a certificate for the name of the computer

## Impact

- Service: the settings and the log at start. The API and the database stay as they are.
- `Dockerfile`: builds for another processor too.
- Existing installations: a certificate whose names already include `localhost` stays the same until the container is started with a name.
