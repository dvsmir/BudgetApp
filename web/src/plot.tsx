import { type PointerEvent, type ReactNode, useState } from "react";

/** The middle of one of `count` positions from the left, in percent. */
export const middleOf = (index: number, count: number) => ((index + 0.5) / count) * 100;

/**
 * The position that the pointer or the keyboard is on, or else the `usual` one. All graphs that
 * use the same marker show it.
 */
export function useMarker(range: {
  first: number;
  last: number;
  usual: number;
  /** Whether a position stays marked when the finger that chose it leaves the screen. */
  keepsTouch?: boolean;
}) {
  const [pointed, setPointed] = useState<number | null>(null);
  const within = (at: number) => Math.min(Math.max(at, range.first), range.last);
  const marked = within(pointed ?? range.usual);

  /** For an element around plots that have `count` positions, starting with `first`. */
  const over = (count: number, first = 0) => {
    const point = (event: PointerEvent<HTMLElement>) => {
      const box = plotAt(event)?.getBoundingClientRect();
      if (box && box.width > 0) {
        const at = Math.floor(((event.clientX - box.left) / box.width) * count);
        setPointed(within(first + Math.min(Math.max(at, 0), count - 1)));
      }
    };
    return {
      onPointerMove: point,
      onPointerDown: point,
      onPointerLeave: (event: PointerEvent<HTMLElement>) => {
        if (!range.keepsTouch || event.pointerType !== "touch") setPointed(null);
      },
    };
  };

  /** The keyboard and screen readers move the marker with this. */
  const scrub = (props: { min: number; max: number; label: string; text: string }) => (
    <input
      type="range"
      className="scrub"
      min={props.min}
      max={props.max}
      value={marked}
      aria-label={props.label}
      aria-valuetext={props.text}
      onChange={(event) => setPointed(within(Number(event.target.value)))}
      onBlur={() => setPointed(null)}
    />
  );
  return { marked, over, scrub };
}

/** The plot at the pointer, or the nearest one above or below. Plots are narrower than scales. */
function plotAt(event: PointerEvent<HTMLElement>): Element | undefined {
  const distance = (plot: Element) => {
    const box = (plot.parentElement ?? plot).getBoundingClientRect();
    return event.clientX < box.left || event.clientX > box.right
      ? Infinity
      : Math.max(box.top - event.clientY, event.clientY - box.bottom, 0);
  };
  const plots = [...event.currentTarget.querySelectorAll(".plot")];
  const [nearest] = plots
    .map((plot) => ({ plot, away: distance(plot) }))
    .filter(({ away }) => away < Infinity)
    .sort((a, b) => a.away - b.away);
  return nearest?.plot;
}

/** A plot with its amounts above, its scale beside and the names of its positions below it. */
export function Plot(props: {
  kind: string;
  currency: string;
  label: string;
  /** The number of positions from the left to the right. */
  count: number;
  /** The values of a line, from the position `start` on. */
  line?: number[];
  start?: number;
  /** Whether the line has a filled area to zero. */
  area?: boolean;
  /** From the top to the bottom. */
  ticks: number[];
  /** None when the marked position is not in this plot. */
  marked: number | null;
  readout: ReactNode;
  /** The names of the positions. */
  names: ReactNode;
  /** Drawn below the line, as shapes from 0 to 100 in both directions. */
  shapes?: ReactNode;
  /** Drawn below the line. */
  children?: ReactNode;
}) {
  const { count, line = [], start = 0, ticks, marked } = props;
  const y = heightIn(ticks);
  const x = (index: number) => middleOf(index, count);
  const points = line.map((value, index) => `${x(start + index)},${y(value)}`);
  const zero = y(0);
  const area = [`${x(start)},${zero}`, ...points, `${x(start + line.length - 1)},${zero}`];
  const value = marked === null ? undefined : line[marked - start];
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
          {props.shapes}
          {props.area && <polygon points={area.join(" ")} />}
          {line.length > 0 && <polyline points={points.join(" ")} />}
        </svg>
        {marked !== null && <span className="marker" style={{ left: `${x(marked)}%` }} />}
        {marked !== null && value !== undefined && (
          <span className="dot" style={{ left: `${x(marked)}%`, top: `${y(value)}%` }} />
        )}
      </div>
      {props.names}
    </div>
  );
}

/** Position of a value from the top, in percent. */
export function heightIn(ticks: number[]) {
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
