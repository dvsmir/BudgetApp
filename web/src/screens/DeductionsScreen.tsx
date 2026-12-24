import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useId } from "react";
import { Link, useSearchParams } from "react-router";
import { call, client, type SourceDeductions, type DeductionsYear, type PayDetails } from "../api";
import { nameOf, useLists, usePayers } from "../data";
import { currentMonth, daysOf, formatShortDate, shortMonth } from "../dates";
import { formatMoney, formatShown, formatSigned, isNegative, isZero, negated } from "../money";
import { deductionsAddress, isEarned } from "../pay";
import { Loading } from "../ui";
import { Payslips } from "./Payslips";

type Column = keyof SourceDeductions["total"];

/** The two sections of the table. */
const SECTIONS = [
  { name: "Gross", sum: "gross", minus: false },
  { name: "Taxes and deductions", sum: "deducted", minus: true },
] as const;

/** What is deducted from payments of a year before they arrive: taxes, commissions and others. */
export function DeductionsScreen() {
  const [search] = useSearchParams();
  const current = currentMonth();
  const year = Number(search.get("year")) || Number(current.slice(0, 4));
  const { lists, error } = useLists();
  const payers = usePayers();
  const board = useQuery({
    queryKey: ["deductions", year, current],
    queryFn: () =>
      call(client.GET("/api/v1/deductions", { params: { query: { year, month: current } } })),
    placeholderData: keepPreviousData,
  });
  if (!lists || !payers.data || !board.data) {
    return <Loading error={error ?? payers.error ?? board.error} />;
  }
  const { firstYear, lastYear, sources, open } = board.data;
  return (
    <>
      <div className="title deductions-title">
        <div className="years">
          <h1>Deductions {year}</h1>
          {year > firstYear && (
            <Link to={deductionsAddress(year - 1)} className="button" aria-label="Previous year">
              ‹
            </Link>
          )}
          {year < lastYear && (
            <Link to={deductionsAddress(year + 1)} className="button" aria-label="Next year">
              ›
            </Link>
          )}
        </div>
      </div>
      <Payslips lists={lists} payers={payers.data} />
      <Open open={open} />
      {sources.length === 0 && (
        <p className="empty">
          No payment of {year} is known to have deductions. Choose a payslip above, or enter what a
          payment service kept by hand. All payments from the same payer are then on this page.
        </p>
      )}
      {sources.length > 0 && (
        <p className="hint">
          Arrived is the money of the transactions in that month. A month without a payslip has
          only that. Choose an amount to see them, and to open or correct a payslip.
        </p>
      )}
      {sources.map((source) => (
        <SourceYear
          key={`${source.categoryId} ${source.currency}`}
          source={source}
          name={nameOf(lists.categories, source.categoryId)}
          current={current}
        />
      ))}
    </>
  );
}

/** Pay details that do not count, because their money is missing or changed. */
function Open({ open }: { open: DeductionsYear["open"] }) {
  if (open.length === 0) {
    return null;
  }
  return (
    <section aria-labelledby="open-pay">
      <h2 id="open-pay">Not counted yet</h2>
      <ul className="rows">
        {open.map((details) => (
          <li key={details.id}>
            <Link to={`/deductions/${details.id}`} className="row">
              <span className="name">
                {details.payer} <small>{nameOfPeriod(details)}</small>
                <small className="why">{reasonOf(details)}</small>
              </span>
              <span className="money">{formatMoney(details.net, details.currency)}</span>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}

const nameOfPeriod = (details: PayDetails) => details.period ?? formatShortDate(details.date);

function reasonOf({ state, difference, currency }: PayDetails): string {
  if (state === "waiting" || !difference) {
    return "Waiting for the money";
  }
  if (isZero(difference)) {
    return "Does not match: the connected income was changed";
  }
  const amount = formatMoney(difference.replace("-", ""), currency);
  return `Does not match: ${amount} ${isNegative(difference) ? "less" : "more"} arrived`;
}

/** A source of payments, such as a salary, in one currency. */
function SourceYear(props: { source: SourceDeductions; name: string; current: string }) {
  const { currency, months, total, breakdown, missing, categoryId } = props.source;
  const title = useId();
  // Months that have not started are only shown when a payment arrived in them.
  const last = months.findLastIndex((m) => m.month <= props.current || !isZero(m.arrived));
  const shown = months.slice(0, last + 1);
  // The year, and then each month. A month without any payslip stays empty.
  const columns = [{ ...total, hasDetails: breakdown.length > 0 }, ...shown];
  const cells = (amountIn: (index: number) => string, minus: boolean) =>
    columns.map((column, index) => (
      <td key={index}>
        {!column.hasDetails ? null : isZero(amountIn(index)) ? (
          <span className="money nil">·</span>
        ) : (
          <span className="money">
            {formatSigned(minus ? negated(amountIn(index)) : amountIn(index), currency)}
          </span>
        )}
      </td>
    ));
  // Everything of the category, from where a payslip can be opened and corrected.
  const entriesOf = (first: string, last: string) =>
    `/transactions?${new URLSearchParams({
      category: String(categoryId),
      currency,
      from: daysOf(first).from,
      to: daysOf(last).to,
    })}`;
  const ofColumn = (name: Column, minus: boolean) => cells((index) => columns[index]![name], minus);
  return (
    <section className="panel source" aria-labelledby={title}>
      <h2 id={title}>
        {props.name}, {currency}
      </h2>
        <div className="scroll">
          <table className="year-table deductions-table">
            <thead>
              <tr>
                <th scope="col">
                  <span className="unseen">What</span>
                </th>
                <th scope="col">Year</th>
                {shown.map(({ month }) => (
                  <th key={month} scope="col">
                    {shortMonth(Number(month.slice(5)))}
                  </th>
                ))}
              </tr>
            </thead>
            {SECTIONS.map(({ name, sum, minus }) => (
              <tbody key={name}>
                <tr className="sum">
                  <th scope="row">{name}</th>
                  {ofColumn(sum, minus)}
                </tr>
                {breakdown
                  .filter((row) => isEarned(row.group) !== minus)
                  .map((row) => (
                    <tr key={`${row.group} ${row.name}`}>
                      <th scope="row">{row.name}</th>
                      {cells((index) => (index === 0 ? row.total : row.months[index - 1]!), minus)}
                    </tr>
                  ))}
              </tbody>
            ))}
            <tfoot>
              <tr className="sum">
                <th scope="row">Arrived</th>
                {columns.map((column, index) => (
                  <td key={index}>
                    {isZero(column.arrived) ? (
                      <span className="money nil">·</span>
                    ) : (
                      <Link
                        to={
                          index === 0
                            ? entriesOf(months[0]!.month, months[11]!.month)
                            : entriesOf(shown[index - 1]!.month, shown[index - 1]!.month)
                        }
                        className="money"
                      >
                        {formatShown(column.arrived, currency)}
                      </Link>
                    )}
                    {/* The sections above do not explain all of it. */}
                    {column.hasDetails && !isZero(column.withoutDetails) && (
                      <small>{formatShown(column.withoutDetails, currency)} without breakdown</small>
                    )}
                  </td>
                ))}
              </tr>
            </tfoot>
          </table>
        </div>
        {missing.length > 0 && (
          <details className="missing">
            <summary>Without breakdown: payslip or commissions missing ({missing.length})</summary>
            <ul className="rows">
              {missing.map(({ id, date, payee, amount }) => (
                <li key={id}>
                  <Link to={`/deductions/new?transaction=${id}`} className="row">
                    <span className="name">
                      {payee ?? "Payment"} <small>{formatShortDate(date)}</small>
                    </span>
                    <span className="money">{formatMoney(amount, currency)}</span>
                  </Link>
                </li>
              ))}
            </ul>
          </details>
        )}
    </section>
  );
}
