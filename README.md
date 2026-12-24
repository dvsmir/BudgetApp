# Budget app

**A budget for your household that stays at home.** See what you have, plan what you spend, and
understand why your wealth changes. The app runs on your own computer, and everyone at home opens it in
a browser, on a computer or a phone. There is no cloud service, and it works without internet access.

![The dashboard: available money, assets, debts and wealth, with graphs of the year](docs/images/dashboard.png)

## What you can do with it

- **See the whole picture.** What you have, owe and are worth now, and for each year and month why it
  changed: income, costs, repayments, interest and markets.
- **Give every euro a job.** Each month, assign your money to categories until nothing is left. What you
  do not spend stays in its category, and overspending is shown clearly.
- **Import instead of typing.** Bank statements from ABN AMRO are read as they are, and other banks and
  spreadsheets come in as CSV. The app learns categories from your earlier transactions, and you can undo
  an import as a whole.
- **Know where your pay goes.** Add your payslips to see gross pay, taxes, pension and commissions behind
  the money that arrives. One PDF layout is read so far, and any other payslip can be entered by hand. The
  files are not kept.
- **Look back over the years.** Totals of what you earned, paid in taxes and spent, your wealth over time,
  growth by year with its reasons, and pay by year from gross to net.
- **Use several currencies.** Euros, US dollars and rubles are kept apart and never converted, so every
  total is an amount you really have.
- **Share it at home.** Each person has their own login, and everyone sees and changes the same budget.

| Plan the month | On a phone |
| --- | --- |
| <img src="docs/images/budget.png" alt="The budget of a month, with categories in groups" width="560"> | <img src="docs/images/phone.png" alt="The budget on a phone" width="190"> |

## Get it

You need [Docker](https://docs.docker.com/get-started/get-docker/) and [Git](https://git-scm.com/downloads).
There is no ready-made image yet, so you build it once from this repository.

1. Download and build the app:

   ```sh
   git clone https://github.com/dvsmir/BudgetApp.git
   cd BudgetApp
   docker build -t budgetapp .
   ```

2. Start it. Replace `192.168.1.10` with the address of your computer on the home network:

   ```sh
   docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -e BUDGET_TLS_NAMES=localhost,192.168.1.10 budgetapp
   ```

3. Create a user for each person. The command asks for a password:

   ```sh
   docker exec -it budgetapp budget user add anna
   ```

4. Open `https://localhost:8443` on the same computer, or `https://192.168.1.10:8443` on any device at
   home. The browser warns about the certificate, because the app makes its own. Accept it, or
   [install the certificate](docs/operations.md#install-the-certificate) once on each device.

Then add your accounts and categories in Settings, or [load them from a file](docs/configuration.md), and
[import your history](docs/import.md).

## Your data

Everything is in one place on your computer, the Docker volume `budgetapp-data`. The app saves a copy of
the database there every day and keeps the latest 30. [Running the app](docs/operations.md) describes
backups, restoring, upgrades and settings.

## Guides

- [Running the app](docs/operations.md): settings, users, the certificate, backups and upgrades
- [Importing](docs/import.md): bank statements and the CSV format
- [Deductions](docs/deductions.md): payslips and commissions
- [Configuration file](docs/configuration.md): accounts, categories and keywords in one file

## Technical details

The service is written in Rust (axum, SQLite), and the web app in React and TypeScript. Both are in one
container. The app is built spec-first with [OpenSpec](https://github.com/Fission-AI/OpenSpec) and Claude
Code: [openspec/specs](openspec/specs/) says what it does. To build and test it, see
[development](docs/development.md). There is also a description of the [HTTP API](api/openapi.json) and of
the [style](docs/style.md).

## License

[MIT](LICENSE)
