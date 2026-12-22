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
named `budgetapp-e2e` and `budgetapp-e2e-data`, use port 18443, and delete both at the end. The
image is named `budgetapp:test`, so the image `budgetapp` of the app you use does not change. Build
it first, then run the tests in `web/`:

```sh
docker build -t budgetapp:test .
```

```sh
npm run e2e
```

## How the dashboard is calculated

The dashboard counts only the lines of on-budget accounts, per currency. The service does all the
calculations in `server/src/dashboard.rs`. The web app only shows the amounts. Every kind of line
that the database allows goes into exactly one column:

| Line | Column | In the lists by category |
| --- | --- | --- |
| Income | Income | Its category |
| Expense | Costs | Its category |
| Refund | Costs, as a negative amount | Its category, which it lowers |
| Transfer that pays an account with regular repayments | Repayments | Not by category, but by that account |
| Any other transfer, whatever the other account is | Transfers | Not listed, also when it has a category |
| Opening balance | Opened | Not listed |
| Revaluation | Not counted, because it is only in tracking accounts | Not listed |

So, in each currency and month:

- funds = funds at the end of the month before + income − costs − repayments + transfers + opened
- balance = income − costs − repayments
- change = funds − funds at the end of the month before

Regular repayments are a setting of a tracking account. The setting counts for every year, because
every year is calculated from the entries. Only money that leaves an on-budget account is a
repayment. Money from such an account, such as a larger loan, is a transfer. A year without
repayments has neither the column nor the list.

The table shows costs and repayments as negative amounts. The start of a year is the sum of all on-budget lines
before it. "Per month" in the lists is the total divided by the months from January, or from the
first month with income, costs or repayments, to the last month that has started. A month has started when it
is not after today's month, or not after the latest entry of an on-budget account.

The "now" panels are different: funds are the balances of on-budget accounts, debts the negative
balances of tracking accounts, and assets their positive balances.

The colours, fonts and shapes are described in [style](style.md).
