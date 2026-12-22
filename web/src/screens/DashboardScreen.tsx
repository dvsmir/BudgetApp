import { Link, useSearchParams } from "react-router";
import type {
  Account,
  CurrencyYear,
  Dashboard,
  InvestmentColumns,
  Investments,
  MonthRow,
  Series,
} from "../api";
import { type Lists, nameOf, useDashboard, useLists } from "../data";
import { currentMonth, formatMonth, shortMonth } from "../dates";
import {
  CURRENCIES,
  compareAmounts,
  formatShown,
  isNegative,
  isPositive,
  isZero,
  negated,
} from "../money";
import { Loading } from "../ui";
import { FundsGraph } from "./FundsGraph";

const COLUMNS = [
  "income",
  "costs",
  "repayments",
  "balance",
  "transfers",
  "opened",
  "funds",
] as const;
type Column = (typeof COLUMNS)[number];
const TITLES: Record<Column, string> = {
  income: "Income",
  costs: "Costs",
  repayments: "Repayments",
  balance: "Balance",
  transfers: "Transfers",
  opened: "Opened",
  funds: "Funds",
};

/** The year and the chosen month are part of the address, so going back returns to them. */
export const dashboardAddress = (year: number, detail?: number | null) =>
  `/?year=${year}${detail == null ? "" : `&detail=${String(detail + 1).padStart(2, "0")}`}`;

export function DashboardScreen() {
  const [search, setSearch] = useSearchParams();
  const current = currentMonth();
  const year = Number(search.get("year")) || Number(current.slice(0, 4));
  const detailNumber = Number(search.get("detail"));
  const detail = detailNumber >= 1 && detailNumber <= 12 ? detailNumber - 1 : null;
  const { lists, error } = useLists();
  const board = useDashboard(year, current);
  if (!lists || !board.data) {
    return <Loading error={error ?? board.error} />;
  }
  if (lists.accounts.length === 0) {
    return (
      <>
        <h1>Dashboard</h1>
        <p className="empty">
          Start by <Link to="/accounts/new">adding an account</Link>. The dashboard then shows how
          the year is going.
        </p>
      </>
    );
  }
  const { firstYear, lastYear, currencies } = board.data;
  const choose = (month: number | null) =>
    setSearch(dashboardAddress(year, month).slice(2), { replace: true });
  const started = currencies[0]?.months.map((month) => month.started) ?? [];
  const chosen = detail !== null && started[detail] ? detail : null;
  return (
    <>
      <Now lists={lists} now={board.data.now} />
      <div className="months year">
        {year > firstYear ? (
          <Link to={dashboardAddress(year - 1)} className="button" aria-label="Previous year">
            ‹
          </Link>
        ) : (
          <span />
        )}
        <h1>
          <span className="unseen">Dashboard of</span> {year}
        </h1>
        {year < lastYear ? (
          <Link to={dashboardAddress(year + 1)} className="button" aria-label="Next year">
            ›
          </Link>
        ) : (
          <span />
        )}
      </div>
      {currencies.length === 0 && board.data.investments.length === 0 && (
        <p className="empty">Nothing was recorded in {year}.</p>
      )}
      {currencies.length > 0 && (
        <div className="overview">
          <YearTable currencies={currencies} chosen={chosen} onChoose={choose} />
          <FundsGraph year={year} currencies={currencies} chosen={chosen} current={current} />
        </div>
      )}
      {board.data.investments.length > 0 && (
        <InvestmentTable year={year} investments={board.data.investments} />
      )}
      {currencies.length > 0 && (
        <>
          <div className="period">
            <h2 id="period">By category</h2>
            <div role="group" aria-labelledby="period" className="choice">
              <button type="button" aria-pressed={chosen === null} onClick={() => choose(null)}>
                Year
              </button>
              {started.map((isStarted, index) => (
                <button
                  key={index}
                  type="button"
                  aria-pressed={chosen === index}
                  disabled={!isStarted}
                  onClick={() => choose(index)}
                >
                  {shortMonth(index + 1)}
                </button>
              ))}
            </div>
          </div>
          <div className="breakdown">
            <Sources
              title="Income"
              which="income"
              currencies={currencies}
              lists={lists}
              chosen={chosen}
              period={chosen === null ? String(year) : formatMonth(monthOf(year, chosen), "name")}
            />
            <Sources
              title="Costs"
              which="costs"
              currencies={currencies}
              lists={lists}
              chosen={chosen}
              period={chosen === null ? String(year) : formatMonth(monthOf(year, chosen), "name")}
            />
            {currencies.some((c) => c.repayments.length > 0) && (
              <Sources
                title="Repayments"
                which="repayments"
                currencies={currencies}
                lists={lists}
                chosen={chosen}
                period={
                  chosen === null ? String(year) : formatMonth(monthOf(year, chosen), "name")
                }
              />
            )}
          </div>
        </>
      )}
    </>
  );
}

const monthOf = (year: number, index: number) =>
  `${String(year).padStart(4, "0")}-${String(index + 1).padStart(2, "0")}`;

const PARTS = [
  {
    title: "Funds",
    key: "funds",
    empty: "No on-budget account.",
    holds: (a: Account) => a.type === "onBudget" && (!a.archived || !isZero(a.balance)),
  },
  {
    title: "Debts",
    key: "debts",
    empty: "No debts.",
    holds: (a: Account) => a.type === "tracking" && isNegative(a.balance),
  },
  {
    title: "Assets",
    key: "assets",
    empty: "No assets.",
    holds: (a: Account) => a.type === "tracking" && isPositive(a.balance),
  },
] as const;

/** What there is now, whatever year is shown. */
function Now(props: { lists: Lists; now: Dashboard["now"] }) {
  return (
    <div className="now">
      {PARTS.map((part) => {
        const accounts = CURRENCIES.flatMap((currency) =>
          props.lists.accounts.filter((a) => a.currency === currency && part.holds(a)),
        );
        const used = CURRENCIES.filter((c) => accounts.some((a) => a.currency === c));
        return (
          <section key={part.key} className="panel" aria-labelledby={`now-${part.key}`}>
            <h2 id={`now-${part.key}`}>{part.title} now</h2>
            {accounts.length === 0 ? (
              <p className="empty">{part.empty}</p>
            ) : (
              <>
                <p className="sums">
                  {used.map((currency) => {
                    const found = props.now.find((n) => n.currency === currency);
                    return (
                      <span key={currency} className="money">
                        {formatShown(found?.[part.key] ?? "0.00", currency)}
                      </span>
                    );
                  })}
                </p>
                <ul className="accounts">
                  {accounts.map((account) => (
                    <li key={account.id}>
                      <Link to={`/accounts/${account.id}`}>
                        <span>{account.name}</span>
                        <span className="money">
                          {formatShown(account.balance, account.currency)}
                        </span>
                      </Link>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </section>
        );
      })}
    </div>
  );
}

/** An amount of the table. Costs and repayments are shown as money that went out. */
function Cell(props: { amount: string; currency: CurrencyYear["currency"]; column: Column }) {
  const { amount, currency, column } = props;
  if (isZero(amount) && column !== "funds") {
    return <span className="money nil">·</span>;
  }
  const shown = column === "costs" || column === "repayments" ? negated(amount) : amount;
  return <span className="money">{formatShown(shown, currency)}</span>;
}

function YearTable(props: {
  currencies: CurrencyYear[];
  chosen: number | null;
  onChoose: (month: number | null) => void;
}) {
  const { currencies } = props;
  // Repayments and opened accounts only have a column in years that have them.
  const has = (column: "repayments" | "opened") =>
    currencies.some((c) => c.months.some((month) => !isZero(month[column])));
  const repayments = has("repayments");
  const columns = COLUMNS.filter(
    (column) => (column !== "repayments" && column !== "opened") || has(column),
  );
  const months = currencies[0]!.months;
  const cells = (
    rows: { currency: CurrencyYear["currency"]; row: Pick<MonthRow, Column> }[],
    column: Column,
  ) => (
    <td key={column}>
      {rows.map(({ currency, row }) => (
        <Cell key={currency} amount={row[column]} currency={currency} column={column} />
      ))}
    </td>
  );
  return (
    <section className="panel" aria-labelledby="year-table">
      <h2 id="year-table">Month by month</h2>
      <div className="scroll">
        <table className="year-table">
          <thead>
            <tr>
              <th scope="col">
                <span className="unseen">Month</span>
              </th>
              {columns.map((column) => (
                <th key={column} scope="col">
                  {TITLES[column]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            <tr className="start">
              <th scope="row">Start</th>
              {columns.map((column) =>
                column === "funds" ? (
                  <td key={column}>
                    {currencies.map(({ currency, start }) => (
                      <Cell key={currency} amount={start} currency={currency} column="funds" />
                    ))}
                  </td>
                ) : (
                  <td key={column} />
                ),
              )}
            </tr>
            {months.map((month, index) => {
              const rows = month.started
                ? currencies
                    .filter((c) => c.months[index]!.inUse)
                    .map((c) => ({ currency: c.currency, row: c.months[index]! }))
                : [];
              const chosen = props.chosen === index;
              return (
                <tr key={month.month} aria-current={chosen ? "true" : undefined}>
                  <th scope="row">
                    {month.started ? (
                      <button
                        type="button"
                        className="bare"
                        aria-pressed={chosen}
                        onClick={() => props.onChoose(chosen ? null : index)}
                      >
                        {formatMonth(month.month, "name")}
                      </button>
                    ) : (
                      <span className="later">{formatMonth(month.month, "name")}</span>
                    )}
                  </th>
                  {columns.map((column) => cells(rows, column))}
                </tr>
              );
            })}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">Total</th>
              {columns.map((column) =>
                cells(
                  currencies.map((c) => ({ currency: c.currency, row: c.total })),
                  column,
                ),
              )}
            </tr>
          </tfoot>
        </table>
      </div>
      <p className="hint">
        {repayments
          ? "Balance is income without costs and repayments: what is left of the month. Repayments are what you paid to accounts with regular repayments. "
          : "Balance is income without costs. "}
        Transfers are neither income nor costs. The column shows what {repayments && "the other "}
        {repayments ? "transfers" : "they"} changed the funds by: money moved to or from debts and
        assets, and money exchanged into another currency.
      </p>
    </section>
  );
}

const INVESTMENT_COLUMNS = [
  ["start", "Start"],
  ["transfers", "In/out"],
  ["interest", "Interest"],
  ["dividend", "Dividends"],
  ["costs", "Costs"],
  ["market", "Market change"],
  ["end", "End"],
  ["result", "Result"],
] as const;

/** Tracking accounts in the whole year, per currency, whatever month is chosen for the lists. */
function InvestmentTable(props: { year: number; investments: Investments[] }) {
  const cells = (row: InvestmentColumns, currency: Investments["currency"]) =>
    INVESTMENT_COLUMNS.map(([key]) => (
      <td key={key}>
        {isZero(row[key]) && key !== "start" && key !== "end" ? (
          <span className="money nil">·</span>
        ) : (
          <span className="money">{formatShown(row[key], currency)}</span>
        )}
      </td>
    ));
  return (
    <section className="panel" aria-labelledby="investments">
      <h2 id="investments">Investments and interest</h2>
      <div className="scroll">
        <table className="investments">
          <thead>
            <tr>
              <th scope="col">
                <span className="unseen">Account</span>
              </th>
              {INVESTMENT_COLUMNS.map(([key, title]) => (
                <th key={key} scope="col">
                  {title}
                </th>
              ))}
            </tr>
          </thead>
          {props.investments.map((section) => (
            <tbody key={section.currency} aria-label={section.currency}>
              {section.rows.map((row) => (
                <tr key={row.accountId}>
                  <th scope="row">
                    <Link to={`/accounts/${row.accountId}`}>{row.name}</Link>
                    {row.archived && <span className="later"> (archived)</span>}
                  </th>
                  {cells(row, section.currency)}
                </tr>
              ))}
              <tr className="total">
                <th scope="row">Total {section.currency}</th>
                {cells(section.total, section.currency)}
              </tr>
            </tbody>
          ))}
        </table>
      </div>
      <p className="hint">
        The tracking accounts in {props.year}. End is Start with In/out and Result, and Result is
        interest, dividends, costs and market changes together. None of it counts as income or
        costs above.
      </p>
    </section>
  );
}

/** Income or costs by category, or repayments by account, per currency, for the year or one month. */
function Sources(props: {
  title: string;
  which: "income" | "costs" | "repayments";
  currencies: CurrencyYear[];
  lists: Lists;
  chosen: number | null;
  period: string;
}) {
  const { chosen } = props;
  const amountOf = (series: Series) => (chosen === null ? series.total : series.months[chosen]!);
  const shown = props.currencies.filter((c) => c[props.which].length > 0);
  return (
    <section className="panel" aria-labelledby={`sources-${props.which}`}>
      <h2 id={`sources-${props.which}`}>{props.title}</h2>
      {shown.length === 0 && (
        <p className="empty">
          No {props.title.toLowerCase()} in {props.period}.
        </p>
      )}
      {shown.map((year) => {
        const sources =
          props.which === "repayments"
            ? year.repayments.map((s) => ({
                ...s,
                id: s.accountId,
                name: nameOf(props.lists.accounts, s.accountId),
              }))
            : year[props.which].map((s) => ({
                ...s,
                id: s.categoryId,
                name: nameOf(props.lists.categories, s.categoryId),
              }));
        if (chosen !== null) {
          // Largest first. Those without an amount in this month stay at the end.
          sources.sort((a, b) => {
            const [one, other] = [amountOf(a), amountOf(b)];
            return Number(isZero(one)) - Number(isZero(other)) || compareAmounts(other, one);
          });
        }
        const largest = Math.max(0, ...sources.map((s) => Number(amountOf(s))));
        const sum = year[`${props.which}Sum`];
        return (
          <table key={year.currency} className="sources" data-kind={props.which}>
            <thead>
              <tr>
                <th scope="col">{year.currency}</th>
                <th scope="col">
                  <span className="unseen">Share</span>
                </th>
                <th scope="col">{props.period}</th>
                <th scope="col">Per month</th>
              </tr>
            </thead>
            <tbody>
              {sources.map((source) => {
                const amount = amountOf(source);
                const width =
                  isPositive(amount) && largest > 0 ? (Number(amount) / largest) * 100 : 0;
                return (
                  <tr key={source.id}>
                    <th scope="row">{source.name}</th>
                    <td className="bar">
                      {width > 0 && (
                        <span style={{ width: `${Math.max(width, 0.5).toFixed(1)}%` }} />
                      )}
                    </td>
                    <td>
                      {isZero(amount) ? (
                        <span className="money nil">·</span>
                      ) : (
                        <span className="money">{formatShown(amount, year.currency)}</span>
                      )}
                    </td>
                    <td className="average">
                      <span className="money">{formatShown(source.average, year.currency)}</span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
            <tfoot>
              <tr>
                <th scope="row">Total</th>
                <td />
                <td>
                  <span className="money">{formatShown(amountOf(sum), year.currency)}</span>
                </td>
                <td>
                  <span className="money">{formatShown(sum.average, year.currency)}</span>
                </td>
              </tr>
            </tfoot>
          </table>
        );
      })}
    </section>
  );
}
