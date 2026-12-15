import { type PointerEvent, useState } from "react";
import type { CurrencyYear } from "../api";
import { formatMonth, shortMonth } from "../dates";
import { formatShown, isNegative } from "../money";

/**
 * The funds at the end of each month, one graph per currency, all with the same months. The
 * marker shows the month that the pointer or the keyboard is on, or else the chosen month.
 */
export function FundsGraph(props: {
  year: number;
  currencies: CurrencyYear[];
  /** The chosen month from 0 to 11, or null for the whole year. */
  chosen: number | null;
  /** The current month of this device, such as `2026-12`. */
  current: string;
}) {
  const [pointed, setPointed] = useState<number | null>(null);
  const months = props.currencies[0]?.months ?? [];
  const last = months.findLastIndex((month) => month.started);
  if (last < 0) {
    return (
      <section className="panel graph" aria-labelledby="funds-graph">
        <h2 id="funds-graph">Funds</h2>
        <p className="empty">No month of {props.year} has started yet.</p>
      </section>
    );
  }
  const within = (index: number) => Math.min(Math.max(index, 0), last);
  const marked = within(pointed ?? props.chosen ?? last);
  const markedMonth = months[marked]!.month;
  const point = (event: PointerEvent<HTMLElement>) => {
    // The months are spread over the plots, not over their scales.
    const plot = event.currentTarget.querySelector(".plot") ?? event.currentTarget;
    const box = plot.getBoundingClientRect();
    if (box.width > 0) {
      setPointed(within(Math.round(((event.clientX - box.left) / box.width) * 11)));
    }
  };
  const readout = props.currencies
    .map(({ currency, months }) => formatShown(months[marked]!.funds, currency))
    .join(", ");
  const soFar = markedMonth === props.current ? ", so far" : "";
  return (
    <section className="panel graph" aria-labelledby="funds-graph">
      <div className="title">
        <h2 id="funds-graph">Funds</h2>
        <span className="marked">
          {formatMonth(markedMonth, "name")}
          {soFar}
        </span>
      </div>
      <div className="plots" onPointerMove={point} onPointerLeave={() => setPointed(null)}>
        {props.currencies.map((year) => (
          <Strip key={year.currency} year={year} last={last} marked={marked} />
        ))}
        {/* The keyboard and screen readers move the marker with this. */}
        <input
          type="range"
          className="scrub"
          min={0}
          max={11}
          value={marked}
          aria-label="Month in the graphs"
          aria-valuetext={`${formatMonth(markedMonth, "name")}: ${readout}`}
          onChange={(event) => setPointed(within(Number(event.target.value)))}
          onBlur={() => setPointed(null)}
        />
      </div>
      <div className="ticks" aria-hidden="true">
        {months.map((month, index) => (
          <span key={month.month} style={{ left: `${x(index)}%` }}>
            {shortMonth(index + 1)}
          </span>
        ))}
      </div>
    </section>
  );
}

/** Position of a month from the left, in percent. */
const x = (index: number) => (index / 11) * 100;

function Strip(props: { year: CurrencyYear; last: number; marked: number }) {
  const { currency, months } = props.year;
  const values = months.slice(0, props.last + 1).map((month) => Number(month.funds));
  const scale = scaleOf(values);
  const y = (value: number) => ((scale.top - value) / (scale.top - scale.bottom)) * 100;
  const points = values.map((value, index) => `${x(index)},${y(value)}`);
  const zero = y(0);
  const area = [`0,${zero}`, ...points, `${x(props.last)},${zero}`].join(" ");
  const shown = months[props.marked]!;
  const label = `Funds in ${currency} at the end of each month`;
  return (
    <div className="strip" data-currency={currency}>
      <div className="scale" aria-hidden="true">
        {values.some((value) => value > 0) && (
          <span style={{ top: "0%" }}>{compact(scale.top)}</span>
        )}
        <span style={{ top: `${zero}%` }}>0</span>
        {scale.bottom < 0 && <span style={{ top: "100%" }}>{compact(scale.bottom)}</span>}
      </div>
      <div className="plot">
        {scale.bottom < 0 && <span className="zero" style={{ top: `${zero}%` }} />}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={label}>
          <polygon points={area} />
          <polyline points={points.join(" ")} />
        </svg>
        <span className="marker" style={{ left: `${x(props.marked)}%` }} />
        <span
          className="dot"
          style={{ left: `${x(props.marked)}%`, top: `${y(Number(shown.funds))}%` }}
        />
      </div>
      <p className="readout">
        <span className="money">{formatShown(shown.funds, currency)}</span>{" "}
        <span className="money change">
          {isNegative(shown.change) ? "" : "+"}
          {formatShown(shown.change, currency)}
        </span>
      </p>
    </div>
  );
}

/**
 * From zero, or from the lowest amount if it is below zero, to the next round number above the
 * highest amount. Only the picture uses these numbers, never an amount that is shown.
 */
export function scaleOf(values: number[]): { top: number; bottom: number } {
  const highest = Math.max(0, ...values);
  const lowest = Math.min(0, ...values);
  const top = highest > 0 ? round(highest) : lowest < 0 ? 0 : 1;
  return { top, bottom: lowest < 0 ? -round(-lowest) : 0 };
}

/** The smallest number of the form 1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6 or 8 times ten to a power. */
function round(value: number): number {
  const power = 10 ** Math.floor(Math.log10(value));
  const steps = [1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10];
  const step = steps.find((step) => step * power >= value) ?? 10;
  return step * power;
}

/** Such as 15K, for the scale. */
function compact(value: number) {
  return new Intl.NumberFormat(undefined, { notation: "compact" }).format(value);
}
