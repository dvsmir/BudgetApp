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

## Budget

`server/src/budget.rs` stores only what is assigned, and `server/src/plans.rs` only what is planned: income by
category and savings by account. Everything else is calculated at each request, per currency. The device sends
the current month, because the service does not know it.

- **Still expected**: planned − received, from 0 to the planned amount.
- **Still to move**: planned − moved, at least 0. Moved is what left on-budget accounts in transfers to the
  account without a category. Money that comes back does not count.
- Both are 0 in months before the current one, and for something archived.
- **Without plans**, Ready to Assign is `base`: the balances of on-budget accounts − the available money of all
  categories, with all recorded months.

What is free at the end of a month is `base` + what is assigned after it + the expected income and − the savings
still to move, from the current month to that one. Only positive assignments are added back, because a negative
one returns money that is there already.

- **Left to Assign** of a month is the smallest amount that is free at its end or at the end of any later month.
  So a month that needs more than it gets has its money reserved in all months before.
- **Ready to Assign** is Left to Assign of the current month − the income still expected in it. When that is below
  zero but Left to Assign is not, it is 0, and the difference waits for planned income.

An average is the total of the last 12 complete months, or of those since the first month with income, costs or
repayments, divided by their number.

## Gross pay

Pay details (`server/src/pay.rs`) say what a payment was before taxes and other deductions. They are
beside the ledger and explain income that is in it, so they change neither the dashboard nor the
budget:

| Table | Content |
| --- | --- |
| `pay_details` | Who paid, when, in which currency, and for a payslip the `reference` that recognizes it |
| `pay_lines` | Descriptions and amounts. The groups pay and allowance are the gross amount, and the others are deductions |
| `pay_transactions` | The income with which the net amount arrived. A transaction belongs to at most one |

The ledger does not know about them. A connected transaction can be changed or deleted at any time,
so the state is calculated each time and never saved:

| State | Rule |
| --- | --- |
| Waiting | No connected transaction |
| Matching | All connected transactions have income in the currency, in one month, and together the net amount |
| Not matching | Anything else |

The Deductions page (`server/src/deductions.rs`) covers only payments of which something is deducted.
These are the income connected to pay details, and all other income with the same payee, category and
currency. A category with taxes in its pay details is a salary: all its income in the currency counts,
from any payee or none. Each category in a currency is a source with its own table. Matching pay details count in
the month in which the money arrived. So, for each source and month:

- gross − taxes − pension − commissions − other deductions = net
- net + payments without details = arrived

The breakdown has the same amounts by group and description. `kind` in `pay.rs` decides which
descriptions are the same row. The randomised test checks all of this too.

### Payslips

A payslip is read in `server/src/payslip/`, and only what is needed goes on. The file has personal
data, so nothing of it may be saved or logged. For this reason the service does not collect messages
of libraries that use the crate `log`, and does not print a panic of the library that reads the PDF.

To support another layout:

1. Look at its rows, which `rows` in `text.rs` makes from the PDF. The library does not know the widths
   of every font, so rows keep their spaces, and columns are better counted in characters than measured.
2. Add a file next to `fixed.rs` with a function `read`. It returns `None` for any other layout. For its
   own it returns a `Payslip`, or a message for the user when the lines do not add up to the totals.
3. Add the function to `LAYOUTS` in `mod.rs`, and its descriptions to `usual_group`.
4. Add a made-up payslip to `server/tests/api/payslips.rs`. Never use a real one.

## Trends

The Trends page (`server/src/trends.rs`) has all years in one request. It has no rules of its own, so
it cannot disagree with the other pages:

| Part | Comes from |
| --- | --- |
| Wealth of each month, growth and its reasons | `of_all_years` in `wealth.rs`. `Flows::add` decides the reason of a line, as for the dashboard |
| Pay of each source and year | `Payments` in `deductions.rs`, which reads all years once, as for the Deductions page |
| Totals | Both of them |
| Income, costs and repayments of each year | `by_year.rs`, see below |

- growth = the change of wealth without opened accounts
- end of a year = start + growth + opened accounts
- earned − taxed − other deductions − spent = left, which is the income less costs of all years

A year is a total, also when it is not over. Only income, costs and repayments have averages too. The randomised test compares every month and year with
the dashboard and the Deductions page.

### Income, costs and repayments by year

`server/src/by_year.rs` has income and costs by category, and repayments by account, for each currency and
year. All three have the same years in a currency. They share these rules, so that they cannot disagree
with other pages:

- amount of a category or account in a year = that of the dashboard
- average = total of the year ÷ its months that count, which `AverageMonths` in `dashboard.rs` decides
- rows add up to their groups and to the sum, and the costs of all years = spent in the totals
- change = average − average of the year before, both rounded as they are shown

The average of a group is its own total divided by the months. It can differ by a few cents from the
sum of the averages of its categories.

### Saving of the 30% ruling

`server/src/ruling.rs` estimates the income tax that the Dutch 30% ruling saved. No other amount uses
it. It takes the matching payslips of one payer, category and year that have both of these lines:

| Line | Meaning |
| --- | --- |
| "Correction 30%" or "Correct. 30% spec." | Takes the tax-free part out of the taxed pay |
| "Exempt all." | Pays the same part tax-free. This is the amount that is used |

Lines for earlier months, marked "(retroactive)", count too. The payslips do not say which other lines
are taxed, so the calculation starts from the tax:

1. The tax-free part and the withheld taxes are scaled to a whole year, by the months in which such
   payslips were paid.
2. It finds the yearly income with exactly this tax.
3. It adds the tax-free part to this income. The tax on both, less the withheld tax, is what the
   ruling saved in a year. The part of the months counts.

Only the sum of all years is rounded, to 100 EUR.

The rates are constants in `RATES`, for someone below the pension age. A year without rates is not
estimated, and the page names it. To add a year:

1. Find the tax brackets (box 1), the general tax credit ("algemene heffingskorting") and the labour
   tax credit ("arbeidskorting") of the year on belastingdienst.nl. For older years they are in its
   bulletin "Tarieven, bedragen en percentages loonheffingen".
2. Add them to `RATES`. A limit belongs to the part below it.
3. Add the tax at each limit to `TAXES` in the tests of the file. Calculate it without the module.

The colours, fonts and shapes are described in [style](style.md).

## Build and publish the image

To run your own build, build the image and use `budgetapp` instead of `ghcr.io/dvsmir/budgetapp:1` in
the commands of [operations](operations.md):

```sh
docker build -t budgetapp .
```

Versions are published by hand to `ghcr.io/dvsmir/budgetapp`, for x86-64 and 64-bit ARM. A new version is
also needed now and then for security fixes of the base image, without a change to the app. For a version,
here `1.0.0`:

1. Set the version in `server/Cargo.toml`, generate the API description, and commit. The first number goes
   up when users have to do something for the upgrade.

2. Start from that commit, without other changes, and create a builder once:

   ```sh
   git status --short
   docker buildx create --name budgetapp-publish --driver docker-container
   ```

3. Build it for this computer and run all tests. The browser tests use `budgetapp:test`:

   ```sh
   docker buildx build --builder budgetapp-publish --pull --load -t budgetapp:test .
   ```

4. Log in with a GitHub token that may write packages, and publish. What was tested is not built again:

   ```sh
   docker login ghcr.io
   docker buildx build --builder budgetapp-publish --platform linux/amd64,linux/arm64 --provenance=false --label "org.opencontainers.image.version=1.0.0" --label "org.opencontainers.image.revision=$(git rev-parse HEAD)" -t ghcr.io/dvsmir/budgetapp:1.0.0 -t ghcr.io/dvsmir/budgetapp:1 -t ghcr.io/dvsmir/budgetapp:latest --push .
   ```

5. Tag the commit:

   ```sh
   git tag v1.0.0
   git push origin main v1.0.0
   ```
