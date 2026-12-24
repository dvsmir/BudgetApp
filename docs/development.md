# Development

| Folder | Content |
| --- | --- |
| `server/` | The service in Rust: API, database and web files |
| `web/` | The web app in React and TypeScript |
| `api/openapi.json` | Description of the API, generated from the service. The web app's types come from it |
| `openspec/` | Specifications and plans |

You need Docker and Node 24. Rust is optional, because it can run in a container. The commands work
in PowerShell and in a Linux or macOS terminal. In Git Bash on Windows, run
`export MSYS_NO_PATHCONV=1` first. Run them in the root folder of the repository unless noted.

## Service

With Rust installed, run the `cargo` commands below directly in `server/`. Without it, build an
image with Rust once:

```sh
docker build --target toolchain -t budgetapp-toolchain .
```

Then start a shell in it. The volumes keep compiled files between runs.

```sh
docker run --rm -it -v "${PWD}:/src" -v budgetapp-target:/target -v budgetapp-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/target -w /src/server budgetapp-toolchain bash
```

In that shell:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

After a change to the API, generate its description. A test fails until you do:

```sh
cargo run --quiet -- openapi > ../api/openapi.json
```

## Web app

Run these in `web/`. The types from `api/openapi.json` are generated each time.

```sh
npm ci
npm test
npm run build
```

To see changes while you work, start the service as described in [operations](operations.md), then
start the development server in `web/` and open the address that it prints:

```sh
npm run dev
```

It passes API requests to `https://localhost:8443`.

## Browser tests

They test the real image in Chrome, which must be installed. They create a container and a volume
named `budgetapp-e2e` and `budgetapp-e2e-data`, use port 18443, and delete both at the end. Each
further worker has its own, such as `budgetapp-e2e-1` on port 18444. The
image is named `budgetapp:test`, so the image `budgetapp` of the app you use does not change. Build
it first, then run the tests in `web/`:

```sh
docker build -t budgetapp:test .
```

```sh
npm run e2e                  # one file after the other
npm run e2e -- --workers=4   # four files at a time
```

## How the dashboard is calculated

The dashboard has two calculations, both per currency and never converted. The service does them, and
the web app only shows the amounts:

- **Cash flow** (`server/src/dashboard.rs`): the lines of on-budget accounts.
- **Wealth** (`server/src/wealth.rs`): the lines of all accounts.

### Cash flow

Every kind of line that the database allows goes into exactly one column:

| Line | Column | In the lists by category |
| --- | --- | --- |
| Income | Income | Its category |
| Expense | Costs | Its category |
| Refund | Costs, as a negative amount | Its category, which it lowers |
| Transfer that pays an account with regular repayments | Repayments | Not by category, but by that account |
| Any other transfer, whatever the other account is | Transfers | Not listed, also when it has a category |
| Opening balance | Opened | Not listed |
| Revaluation | Not counted, because it is only in tracking accounts | Not listed |

So, in each currency and month (the API calls available money `funds` and what is left `balance`):

- available = available at the end of the month before + income − costs − repayments + transfers + opened
- left = income − costs − repayments
- change = available − available at the end of the month before

Regular repayments are a setting of a tracking account. The setting counts for every year, because
every year is calculated from the entries. Only money that leaves an on-budget account is a
repayment. Money from such an account, such as a larger loan, is a transfer. A year without
repayments has neither the column nor the list.

The table shows costs and repayments as negative amounts. The start of a year is the sum of all on-budget lines
before it. "Per month" in the lists is the total divided by the months from January, or from the
first month with income, costs or repayments, to the last month that has started. A month has started when it
is not after today's month, or not after the latest entry of any account. The averages use the latest entry of an on-budget account
instead, so that a value stated ahead does not lower them.

The "now" panels are different: available money is the balances of on-budget accounts, debts the
negative balances of tracking accounts, assets their positive balances, and wealth all three together.
Its changes are those of the current month and year, whatever year is shown.

### Transfers of a month

The cash flow of one month divides its transfers. Each belongs to the first row that fits:

| Transfer between an on-budget account and | Shown as |
| --- | --- |
| A tracking account that is below zero at the start or the end of the month | Borrowed, or paid back |
| Any other tracking account | From or to that account |
| An on-budget account in another currency | Exchanged |
| An on-budget account in the same currency, with the other side in another month | On its way between accounts |

Together they are the column Transfers. When the repayments of a month have calculated interest, the
cash flow also says how much is interest and how much was paid off. It does not when one of them went to
an account in another currency.

### Wealth

Wealth is what all accounts have together, so debts lower it. Every kind of line is in exactly one
reason why it changed:

| Line | Reason | Column by account |
| --- | --- | --- |
| Income, expense, refund | Income less costs | In/out |
| Transfer to or from an account in another currency | Exchanged | In/out |
| Any other transfer | On its way. Both sides cancel out when they are in the same period | In/out |
| Opening balance | Opened accounts | Opened |
| Revaluation with the reason interest, above zero | Interest and dividends | Interest |
| Revaluation with the reason interest, below zero | Interest on debts | Interest |
| Calculated interest of a repayment | Interest on debts | Interest |
| Revaluation with the reason dividend | Interest and dividends | Dividends |
| Revaluation with the reason costs | Fees | Fees |
| Revaluation with the reason market | Market changes | Market change |

So, for wealth and for each account, end = start + all columns, and the wealth of a currency is the sum
of its accounts. The randomised test in `server/tests/api/random.rs` checks this for every month.

### Interest of repayments

An account with regular repayments can have interest percentages (`repayment_interest`), each valid
from a date. Interest is never saved. Two views calculate it:

| View | Content |
| --- | --- |
| `repayments` | Each payment from an on-budget account to an account with regular repayments, with its interest |
| `ledger_lines` | The lines of all entries, and the interest of each payment as a line with the reason `interest` |

A balance of an account that can be a tracking account is always a sum of `ledger_lines`, not of
`transactions`. On-budget accounts have no calculated interest, so the cash flow and the budget read the
tables. The check of a file has rows that are not saved yet, so `server/src/interest.rs` does the same
calculation for them. A migration that changes a table of the views has to drop and create them again.

The colours, fonts and shapes are described in [style](style.md).
