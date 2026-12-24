# Design

## Context

See `proposal.md` for the reason. A container has its own name, by default the first 12 characters of its random id. It cannot see the name of the computer.

## Goals / Non-Goals

**Goals:** one start command that everyone can copy, and a certificate that stays the same after an upgrade.

**Non-Goals:** finding out at run time which address a browser used.

## Decisions

### 1. The start command passes the name with `--hostname "$(hostname)"`

This works in PowerShell and in Linux and macOS terminals. Docker gives the name to the service in `HOSTNAME`.

*Alternative:* put the name in `BUDGET_TLS_NAMES`. Rejected because the user would have to add `.local` and `localhost` too.

*Alternative:* issue a certificate for whatever name the browser asks for. Rejected because devices trust this certificate, so it should cover as little as possible.

### 2. Which names are covered

From the name `homepc`: `homepc`, `homepc.local` and `localhost`. macOS already ends its name with `.local`. A longer name, such as `homepc.example.lan`, is covered as well as its first part.

A name of 12 hexadecimal characters is the random one from Docker. It is ignored, because each upgrade would otherwise create a new certificate, which every device has to install again. A name that is not valid in a certificate is ignored with a warning, because the app still works on the computer itself.

### 3. Build for ARM on an Intel computer

The Rust compiler runs on the processor of the computer that builds, and compiles for the other one. Running the compiler itself in emulation would take many times longer. Only the last small stage runs in emulation.

### 4. Publish by hand

`docs/development.md` has the commands. The image gets the tags `1.0.0`, `1` and `latest`. Tests run against the image before it is published.

## Risks / Trade-offs

- [A device does not find names that end with `.local`] → The guide says what to do: use the address of the computer, or set `BUDGET_TLS_NAMES`.
- [Without GitHub Actions, an image could have changes that are not in the repository] → The steps start from a commit without local changes, and the image names the commit.
- [Security fixes of the base image need a new version] → `docs/development.md` says so.
