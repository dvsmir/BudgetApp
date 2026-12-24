import { type PointerEvent, type ReactNode, useState } from "react";
import type { CurrencyYear, Dashboard, Wealth } from "../api";
import { formatMonth, shortMonth } from "../dates";
import { formatShown, formatSigned, isZero, negated } from "../money";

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
  const [pointed, setPointed] = useState<number | null>(null);
  const months = wealth[0]!.months;
  const last = months.findLastIndex((month) => month.started);
  const within = (index: number) => Math.min(Math.max(index, 0), last);
  const marked = within(pointed ?? props.chosen);
  const name = formatMonth(months[marked]!.month, "name");
  const point = (event: PointerEvent<HTMLElement>) => {
    // The months are spread over the plots, not over their scales.
    const plot = event.currentTarget.querySelector(".plot") ?? event.currentTarget;
    const box = plot.getBoundingClientRect();
    if (box.width > 0) {
      setPointed(within(Math.floor(((event.clientX - box.left) / box.width) * 12)));
    }
  };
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
      <div
        className="plots"
        onPointerMove={point}
        onPointerDown={point}
        onPointerLeave={() => setPointed(null)}
      >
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
        // The keyboard and screen readers move the marker of all graphs with this.
        <input
          type="range"
          className="scrub"
          min={0}
          max={11}
          value={marked}
          aria-label="Month in the graphs"
          aria-valuetext={`${name}: ${texts.join(", ")}`}
          onChange={(event) => setPointed(within(Number(event.target.value)))}
          onBlur={() => setPointed(null)}
        />,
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
const x = (index: number) => ((index + 0.5) / 12) * 100;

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

/** A plot with its amounts above, its scale beside and the months below it. */
function Plot(props: {
  kind: "wealth" | "balance" | "funds";
  currency: string;
  label: string;
  /** The value of each month that has started. */
  line: number[];
  /** Whether the line has a filled area to zero. */
  area?: boolean;
  /** From the top to the bottom. */
  ticks: number[];
  marked: number;
  readout: ReactNode;
  /** Drawn below the line. */
  children?: ReactNode;
}) {
  const { line, ticks, marked } = props;
  const y = heightIn(ticks);
  const points = line.map((value, index) => `${x(index)},${y(value)}`);
  const zero = y(0);
  const area = [`${x(0)},${zero}`, ...points, `${x(line.length - 1)},${zero}`].join(" ");
  return (
    <div className="strip" data-kind={props.kind} data-currency={props.currency}>
      <p className="readout">{props.readout}</p>
      <div className="scale" aria-hidden="true">
        {ticks.map((tick) => (
          <span key={tick} style={{ top: `${y(tick)}%` }}>
            {compact(tick)}
          </span>
        ))}
      </div>
      <div className="plot">
        {props.children}
        {ticks.at(-1)! < 0 && ticks[0]! > 0 && (
          <span className="zero" style={{ top: `${zero}%` }} />
        )}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={props.label}>
          {props.area && <polygon points={area} />}
          <polyline points={points.join(" ")} />
        </svg>
        <span className="marker" style={{ left: `${x(marked)}%` }} />
        <span
          className="dot"
          style={{ left: `${x(marked)}%`, top: `${y(line[marked]!)}%` }}
        />
      </div>
      <div className="ticks" aria-hidden="true">
        {Array.from({ length: 12 }, (_, index) => (
          <span key={index} style={{ left: `${x(index)}%` }}>
            {shortMonth(index + 1)}
          </span>
        ))}
      </div>
    </div>
  );
}

/** Position of a value from the top, in percent. */
function heightIn(ticks: number[]) {
  const [top, bottom] = [ticks[0]!, ticks.at(-1)!];
  return (value: number) => ((top - value) / (top - bottom)) * 100;
}

/**
 * About four round numbers around all values, from the top to the bottom. Only the picture uses
 * these numbers, never an amount that is shown.
 */
export function ticksOf(values: number[]): number[] {
  const [lowest, highest] = [Math.min(...values), Math.max(...values)];
  // Without a difference, some room above and below.
  const size = (highest - lowest) / 3 || Math.abs(highest) / 10 || 1;
  const power = 10 ** Math.floor(Math.log10(size));
  const step = [1, 2, 5, 10].find((step) => step * power >= size * 0.999)! * power;
  const bottom = Math.floor(lowest / step);
  const top = Math.max(Math.ceil(highest / step), bottom + 1);
  return Array.from({ length: top - bottom + 1 }, (_, index) => (top - index) * step);
}

/** Such as 15K, for the scale. */
function compact(value: number) {
  return new Intl.NumberFormat(undefined, {
    notation: "compact",
    maximumFractionDigits: 4,
  }).format(value);
}
