# BudgetApp

A self-hosted budget for one household. It runs as one container on a computer at home, and everyone
opens it in a browser on a computer or a phone, over HTTPS on the local network. It needs no internet
access and no cloud service.

It is made for money in more than one currency: euros, US dollars and rubles. Amounts are never
converted. Every total, budget and graph is shown per currency.

## What it does

- **Ledger.** Accounts are on-budget (everyday money) or tracking (assets, investments and loans).
  A transaction mirrors one row of a bank statement and can be split into lines, each with its own
  category and tags. Transfers between your own accounts, also into another currency, are never
  counted as income or spending.
- **Zero-based budget.** Each month and in each currency, you give every unit of money a category
  until nothing is left to assign. What is not spent stays in its category, and overspending is
  shown clearly.
- **Dashboard.** One page in each currency: what you have, owe and are worth now, then the year and one
  month with the same parts: why your wealth changed, the cash flow, and income and costs by category.
  Graphs show wealth, balance and available money.
- **Deductions.** Payslips are read from their PDF files, and commissions are entered by
  hand. The Deductions page shows each kind of pay, tax and commission before the money arrived, as
  [docs/deductions.md](docs/deductions.md) describes. The files are read at home and not kept.
- **CSV import.** History from bank exports and spreadsheets comes in through one CSV format of the
  app's own, described in [docs/import.md](docs/import.md). That description is written so that it
  can be given to an AI together with an export. The whole file is checked before anything is saved,
  and an import can be undone as a whole.
- **MT940 from ABN AMRO.** Bank statements are imported as they are. Accounts are found by their
  bank account number, categories are learned from earlier transactions with the same payee, and
  transfers between your own accounts are found by IBAN. What history does not explain gets no
  category, and is sorted on the Import page before importing: choosing a category for one row
  offers it for the other rows of the same payee.
- **Settings.** Accounts, categories, tags and the configuration file are on one page.
- **Configuration file.** Categories, groups, accounts and keywords can be saved as one CSV file and
  loaded into another app, also an empty one. [docs/configuration.md](docs/configuration.md)
  describes it.
- **Users.** Each person logs in with a name and a password. Users are created with a command in the
  container, and there is no sign-up page. Everyone sees and changes the same data.
- **Backups.** A copy of the database every day. The latest 30 are kept.

## Start

You need Docker. Replace `192.168.1.10` with the address of the computer that runs the app:

```sh
docker build -t budgetapp .
docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -e BUDGET_TLS_NAMES=localhost,192.168.1.10 budgetapp
docker exec -it budgetapp budget user add anna
```

Then open `https://192.168.1.10:8443`. The app makes its own certificate, so the browser warns about
it until you accept or install it. [docs/operations.md](docs/operations.md) has every step, the
settings, how to install the certificate, backups and upgrades.

## Documentation

| File | Content |
| --- | --- |
| [docs/operations.md](docs/operations.md) | Running the app: start, settings, users, certificate, backups, upgrade |
| [docs/development.md](docs/development.md) | Building and testing, and how the dashboard is calculated |
| [docs/import.md](docs/import.md) | The CSV format for imports, and MT940 from ABN AMRO |
| [docs/deductions.md](docs/deductions.md) | Gross pay: payslips, commissions and the Deductions page |
| [docs/configuration.md](docs/configuration.md) | The configuration file: categories, groups, accounts and keywords |
| [docs/style.md](docs/style.md) | Colors, fonts and components |
| [openspec/specs/](openspec/specs/) | What the app does, as requirements with scenarios |
| [api/openapi.json](api/openapi.json) | The HTTP API |

## How it is built

- **Service**: Rust with axum, and SQLite through sqlx. It also serves the web app.
- **Web app**: React and TypeScript, built with Vite. Its API types are generated from
  `api/openapi.json`.
- **Tests**: API tests in Rust, unit tests with Vitest, and browser tests with Playwright against the
  real container image.

The app is built spec-first with [OpenSpec](https://github.com/Fission-AI/OpenSpec) and Claude Code.
Each version started as a proposal, a design and a list of tasks in `openspec/changes/`. When it was
done, the change moved to `openspec/changes/archive/` and its requirements to `openspec/specs/`. The
folders `.claude/` and `.agents/` hold the OpenSpec skills for coding agents. Some archived designs
link to mockups on claude.ai, which only the author can open.

So far: v1 manual ledger, v2 zero-based budget, v3 style and navigation, v4 dashboard, v5 CSV import.

## License

[MIT](LICENSE)
