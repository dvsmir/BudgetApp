import type { ReactNode } from "react";
import type { CurrencyYear, Dashboard, Wealth } from "../api";
import { formatMonth, shortMonth } from "../dates";
import { formatShown, formatSigned, isZero, negated } from "../money";
import { heightIn, middleOf, Plot, ticksOf, useMarker } from "../plot";

/**
 * Wealth, balance and available money of each month, one plot per currency, all with the same
 * months. The marker shows the month that the pointer or the keyboard is on, or else the chosen
 * month.
 */
export function YearGraphs(props: {
  board: Dashboard;
  /** The chosen month from 0 to 11. */
  chosen: number;
}) {
  const { wealth, currencies } = props.board;
  const months = wealth[0]!.months;
  const last = months.findLastIndex((month) => month.started);
  const { marked, over, scrub } = useMarker({ first: 0, last, usual: props.chosen });
  const name = formatMonth(months[marked]!.month, "name");
  const texts = [
    ...wealth.map((w) => `wealth ${formatShown(w.months[marked]!.end, w.currency)}`),
    ...currencies.flatMap(({ currency, months }) => {
      const month = months[marked]!;
      return [
        `income ${formatShown(month.income, currency)}`,
        `costs ${formatShown(negated(month.costs), currency)}`,
        ...(isZero(month.repayments)
          ? []
          : [`repayments ${formatShown(negated(month.repayments), currency)}`]),
        `left ${formatShown(month.balance, currency)}`,
        `available ${formatShown(month.funds, currency)}`,
      ];
    }),
  ];
  const panel = (id: string, title: string, plots: ReactNode, control?: ReactNode) => (
    <section className="panel graph" aria-labelledby={`graph-${id}`}>
      <div className="title">
        <h2 id={`graph-${id}`}>{title}</h2>
        <span className="marked">{name}</span>
      </div>
      <div className="plots" {...over(12)}>
        {plots}
        {control}
      </div>
    </section>
  );
  return (
    <div className="graphs">
      {panel(
        "wealth",
        "Wealth",
        wealth.map((w) => <WealthPlot key={w.currency} wealth={w} last={last} marked={marked} />),
        // It moves the marker of all graphs.
        scrub({
          min: 0,
          max: 11,
          label: "Month in the graphs",
          text: `${name}: ${texts.join(", ")}`,
        }),
      )}
      {currencies.length > 0 && (
        <>
          {panel(
            "balance",
            "Balance",
            currencies.map((year) => (
              <BalancePlot key={year.currency} year={year} last={last} marked={marked} />
            )),
          )}
          {panel(
            "available",
            "Available",
            currencies.map((year) => (
              <FundsPlot key={year.currency} year={year} last={last} marked={marked} />
            )),
          )}
        </>
      )}
    </div>
  );
}

/** The middle of a month from the left, in percent. */
const x = (index: number) => middleOf(index, 12);

const MONTHS = (
  <div className="ticks" aria-hidden="true">
    {Array.from({ length: 12 }, (_, index) => (
      <span key={index} style={{ left: `${x(index)}%` }}>
        {shortMonth(index + 1)}
      </span>
    ))}
  </div>
);

function WealthPlot(props: { wealth: Wealth; last: number; marked: number }) {
  const { currency, months } = props.wealth;
  const values = months.slice(0, props.last + 1).map((month) => Number(month.end));
  const shown = months[props.marked]!;
  return (
    <Plot
      kind="wealth"
      currency={currency}
      label={`Wealth in ${currency} at the end of each month`}
      line={values}
      ticks={ticksOf(values)}
      marked={props.marked}
      count={12}
      names={MONTHS}
      readout={
        <>
          <span className="money">{formatShown(shown.end, currency)}</span>{" "}
          <span className="money change">{formatSigned(shown.change, currency)} in the month</span>
        </>
      }
    />
  );
}

function FundsPlot(props: { year: CurrencyYear; last: number; marked: number }) {
  const { currency, months } = props.year;
  const values = months.slice(0, props.last + 1).map((month) => Number(month.funds));
  const shown = months[props.marked]!;
  return (
    <Plot
      kind="funds"
      currency={currency}
      label={`Available money in ${currency} at the end of each month`}
      line={values}
      area
      ticks={ticksOf([0, ...values])}
      marked={props.marked}
      count={12}
      names={MONTHS}
      readout={
        <>
          <span className="money">{formatShown(shown.funds, currency)}</span>{" "}
          <span className="money change">{formatSigned(shown.change, currency)} in the month</span>
        </>
      }
    />
  );
}

function BalancePlot(props: { year: CurrencyYear; last: number; marked: number }) {
  const { currency, months } = props.year;
  const shown = months.slice(0, props.last + 1).map((month) => ({
    income: Number(month.income),
    // More refunds than expenses have no bar.
    costs: Math.max(Number(month.costs), 0),
    repayments: Number(month.repayments),
    left: Number(month.balance),
  }));
  const ticks = ticksOf([
    0,
    ...shown.flatMap((m) => [m.income, -m.costs - m.repayments, m.left]),
  ]);
  const y = heightIn(ticks);
  const bar = (index: number, kind: string, from: number, to: number) =>
    from !== to && (
      <span
        key={`${kind}-${index}`}
        className="column"
        data-kind={kind}
        style={{ left: `${x(index)}%`, top: `${y(from)}%`, height: `${y(to) - y(from)}%` }}
      />
    );
  const month = months[props.marked]!;
  const amounts = [
    ["income", "Income", month.income],
    ["costs", "Costs", negated(month.costs)],
    ...(isZero(props.year.total.repayments)
      ? []
      : [["repayments", "Repaid", negated(month.repayments)]]),
    ["left", "Left", month.balance],
  ] as [string, string, string][];
  return (
    <Plot
      kind="balance"
      currency={currency}
      label={`Income, costs, repayments and what is left in ${currency} in each month`}
      line={shown.map((m) => m.left)}
      ticks={ticks}
      marked={props.marked}
      count={12}
      names={MONTHS}
      readout={amounts.map(([kind, name, amount]) => (
        <span key={kind} className="money key" data-kind={kind}>
          {name} {formatShown(amount, currency)}
        </span>
      ))}
    >
      {shown.flatMap((m, index) => [
        bar(index, "income", m.income, 0),
        bar(index, "costs", 0, -m.costs),
        bar(index, "repayments", -m.costs, -m.costs - m.repayments),
      ])}
    </Plot>
  );
}
