import { type ReactNode, useRef } from "react";
import { Link, useSearchParams } from "react-router";
import type { Account, CurrencyYear, Dashboard, MonthRow, Series } from "../api";
import { type Lists, nameOf, useDashboard, useLists } from "../data";
import { currentMonth, formatMonth, shortMonth } from "../dates";
import {
  CURRENCIES,
  compareAmounts,
  formatShown,
  formatSigned,
  isNegative,
  isPositive,
  isZero,
  negated,
} from "../money";
import { deductionsAddress } from "../pay";
import { Loading } from "../ui";
import { MonthFlow, Why } from "./WealthParts";
import { YearGraphs } from "./YearGraphs";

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
  balance: "Left",
  transfers: "Transfers",
  opened: "Opened",
  funds: "Available",
};

/** The year and the chosen month are part of the address, so going back returns to them. */
export const dashboardAddress = (year: number, detail?: number | null) =>
  `/?year=${year}${detail == null ? "" : `&detail=${String(detail + 1).padStart(2, "0")}`}`;

export function DashboardScreen() {
  const [search, setSearch] = useSearchParams();
  const monthTitle = useRef<HTMLHeadingElement>(null);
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
  const { firstYear, lastYear, currencies, wealth } = board.data;
  const started = wealth[0]?.months.map((month) => month.started) ?? [];
  // The current month, or the last one of another year that has started.
  const atFirst = started.findLastIndex(
    (isStarted, index) => isStarted && (index === 0 || monthOf(year, index) <= current),
  );
  const chosen = detail !== null && started[detail] ? detail : atFirst;
  const choose = (month: number) =>
    setSearch(dashboardAddress(year, month).slice(2), { replace: true });
  const lead = (month: number) => {
    choose(month);
    const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    monthTitle.current?.scrollIntoView({ behavior: still ? "auto" : "smooth" });
    monthTitle.current?.focus({ preventScroll: true });
  };
  const name = chosen < 0 ? "" : formatMonth(monthOf(year, chosen), "name");
  const breakdown = (month: number | null) => (
    <div className="breakdown" data-period={month === null ? "year" : "month"}>
      {(["income", "costs", "repayments"] as const)
        .filter((which) => which !== "repayments" || currencies.some((c) => c[which].length > 0))
        .map((which) => (
          <Sources
            key={which}
            which={which}
            currencies={currencies}
            lists={lists}
            chosen={month}
            period={month === null ? String(year) : name}
            more={
              month === null &&
              which === "income" && (
                <Link to={deductionsAddress(year)}>Before taxes and deductions</Link>
              )
            }
          />
        ))}
    </div>
  );
  return (
    <>
      <Now lists={lists} now={board.data.now} />
      <div className="part">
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
        {year < lastYear && (
          <Link to={dashboardAddress(year + 1)} className="button" aria-label="Next year">
            ›
          </Link>
        )}
      </div>
      {wealth.length === 0 || chosen < 0 ? (
        <p className="empty">Nothing was recorded in {year}.</p>
      ) : (
        <>
          <YearGraphs board={board.data} chosen={chosen} />
          <div className="overview">
            <Why
              id="why-year"
              wealth={wealth}
              period={null}
              name={String(year)}
              lists={lists}
              currencies={currencies}
              open={window.matchMedia?.("(min-width: 100rem)").matches}
            />
            {currencies.length > 0 && (
              <YearTable currencies={currencies} chosen={chosen} onChoose={lead} />
            )}
          </div>
          {currencies.length > 0 && breakdown(null)}
          <div className="part">
            <h2 ref={monthTitle} tabIndex={-1}>
              {name}
              {monthOf(year, chosen) === current && ", so far"}
            </h2>
            <div role="group" aria-label="Month" className="choice">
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
          <div className="one-month">
            <Why
              id="why-month"
              wealth={wealth}
              period={chosen}
              name={name}
              lists={lists}
              currencies={currencies}
            />
            {currencies.length > 0 && (
              <MonthFlow currencies={currencies} month={chosen} name={name} lists={lists} />
            )}
          </div>
          {currencies.length > 0 && breakdown(chosen)}
        </>
      )}
    </>
  );
}

const monthOf = (year: number, index: number) =>
  `${String(year).padStart(4, "0")}-${String(index + 1).padStart(2, "0")}`;

const PARTS = [
  {
    title: "Available",
    key: "funds",
    empty: "No on-budget account.",
    holds: (a: Account) => a.type === "onBudget" && (!a.archived || !isZero(a.balance)),
  },
  {
    title: "Assets",
    key: "assets",
    empty: "No assets.",
    holds: (a: Account) => a.type === "tracking" && isPositive(a.balance),
  },
  {
    title: "Debts",
    key: "debts",
    empty: "No debts.",
    holds: (a: Account) => a.type === "tracking" && isNegative(a.balance),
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
      <section className="panel" aria-labelledby="now-wealth">
        <h2 id="now-wealth">Wealth now</h2>
        <p className="sums">
          {props.now.map(({ currency, wealth }) => (
            <span key={currency} className="money">
              {formatShown(wealth, currency)}
            </span>
          ))}
        </p>
        <dl className="changes">
          {(["monthChange", "yearChange"] as const).map((key) => (
            <div key={key}>
              <dt>{key === "monthChange" ? "This month" : "This year"}</dt>
              {props.now.map((n) => (
                <dd key={n.currency} className="money">
                  {formatSigned(n[key], n.currency)}
                </dd>
              ))}
            </div>
          ))}
        </dl>
        <p className="hint">Available money and assets, minus debts.</p>
      </section>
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
  chosen: number;
  onChoose: (month: number) => void;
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
      <h2 id="year-table">Cash flow by month</h2>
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
                        onClick={() => props.onChoose(index)}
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
          ? "Left is income without costs and repayments. Repayments are what you paid to accounts with regular repayments. "
          : "Left is income without costs. "}
        Transfers are neither income nor costs. The column shows what {repayments && "the other "}
        {repayments ? "transfers" : "they"} changed the available money by: money moved to savings
        and investments, borrowed or paid back, and exchanged into another currency.
      </p>
    </section>
  );
}

/** Income or costs by category, or repayments by account, per currency, for the year or one month. */
function Sources(props: {
  which: "income" | "costs" | "repayments";
  currencies: CurrencyYear[];
  lists: Lists;
  chosen: number | null;
  period: string;
  /** A link below the lists. */
  more?: ReactNode;
}) {
  const { chosen, which } = props;
  const title = { income: "Income", costs: "Costs", repayments: "Repayments" }[which];
  const id = `sources-${chosen === null ? "year" : "month"}-${which}`;
  const amountOf = (series: Series) => (chosen === null ? series.total : series.months[chosen]!);
  const shown = props.currencies.filter((c) => c[which].length > 0);
  return (
    <section className="panel" aria-labelledby={id}>
      <h2 id={id}>
        {title} <span className="unseen">in {props.period}</span>
      </h2>
      {shown.length === 0 && (
        <p className="empty">
          No {title.toLowerCase()} in {props.period}.
        </p>
      )}
      {shown.map((year) => {
        const sources =
          which === "repayments"
            ? year.repayments.map((s) => ({
                ...s,
                id: s.accountId,
                name: nameOf(props.lists.accounts, s.accountId),
              }))
            : year[which].map((s) => ({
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
        const sum = year[`${which}Sum`];
        return (
          <table key={year.currency} className="sources" data-kind={which}>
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
      {shown.length > 0 && props.more}
    </section>
  );
}
