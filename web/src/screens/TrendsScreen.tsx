import { type ReactNode, useEffect, useRef, useState } from "react";
import { Link } from "react-router";
import type {
  AmountsByYear,
  Currency,
  CurrencyByYear,
  PayHistory,
  Trends,
  TrendsTotals,
  WealthHistory,
} from "../api";
import { type Lists, nameOf, useLists, useTrends } from "../data";
import { currentMonth, formatMonth } from "../dates";
import {
  formatRounded,
  formatShown,
  formatSigned,
  isNegative,
  isPositive,
  isZero,
  negated,
} from "../money";
import { deductionsAddress } from "../pay";
import { heightIn, middleOf, Plot, ticksOf, useMarker } from "../plot";
import { Loading } from "../ui";
import { dashboardAddress } from "./DashboardScreen";

/** How everything developed over all years. Income, costs and repayments also have averages. */
export function TrendsScreen() {
  const current = currentMonth();
  const { lists, error } = useLists();
  const trends = useTrends(current);
  if (!lists || !trends.data) {
    return <Loading error={error ?? trends.error} />;
  }
  const { totals, wealth, pay, firstYear, lastYear } = trends.data;
  if (wealth.length === 0) {
    return (
      <>
        <h1>Trends</h1>
        <p className="empty">
          {lists.accounts.length === 0 ? (
            <>
              Start by <Link to="/accounts/new">adding an account</Link>. This page then shows how
              everything develops over the years.
            </>
          ) : (
            "Nothing was recorded yet."
          )}
        </p>
      </>
    );
  }
  const thisYear = Number(current.slice(0, 4));
  return (
    <>
      <div className="title trends-title">
        <h1>Trends</h1>
      </div>
      {firstYear === lastYear && (
        <p className="hint">
          Everything recorded is of {firstYear}. More years will appear beside it.
        </p>
      )}
      <section className="trends" aria-labelledby="totals">
        <h2 id="totals" className="unseen">
          Totals
        </h2>
        {totals.map((total) => (
          <Totals key={total.currency} total={total} />
        ))}
      </section>
      <WealthOverTime trends={trends.data} thisYear={thisYear} />
      <GrowthByYear wealth={wealth} thisYear={thisYear} />
      <PayByYear
        pay={pay}
        nameOfSource={(source) => nameOf(lists.categories, source.categoryId)}
        thisYear={thisYear}
      />
      <ByYear trends={trends.data} lists={lists} thisYear={thisYear} />
    </>
  );
}

/** What was earned, taxed and spent in all years together. */
function Totals({ total }: { total: TrendsTotals }) {
  const { currency, taxed, otherDeducted, saved, withoutRates } = total;
  const hasTaxes = taxed != null && otherDeducted != null;
  const tooLow = ["earned", ...(hasTaxes ? ["taxed"] : []), ...(saved ? ["the saving"] : [])];
  const number = (title: string, amount: string, below: ReactNode) => (
    <div>
      <dt>{title}</dt>
      <dd className="money">{amount}</dd>
      <dd>{below}</dd>
    </div>
  );
  return (
    <section className="panel" aria-label={`Totals in ${currency}`}>
      <h3>{currency}</h3>
      <dl className="all-totals">
        {number(
          "Earned",
          formatShown(total.earned, currency),
          hasTaxes ? "Before taxes and other deductions" : "As it arrived",
        )}
        {hasTaxes &&
          number(
            "Taxed",
            formatShown(taxed, currency),
            `And ${formatShown(otherDeducted, currency)} of other deductions`,
          )}
        {number(
          "Spent",
          formatShown(total.spent, currency),
          `${formatShown(total.left, currency)} left`,
        )}
        {saved &&
          number("Saved by the 30% ruling", `≈ ${formatRounded(saved, currency)}`, "Estimated")}
      </dl>
      {total.incomplete && (
        <p className="hint">
          Some payslips are missing, so {listed(tooLow)} {tooLow.length > 1 ? "are" : "is"} too low.
        </p>
      )}
      {withoutRates.length > 0 && (
        <p className="hint">
          The saving of the 30% ruling does not have {listed(withoutRates.map(String))}, because the
          app does not know the tax rates of {withoutRates.length > 1 ? "these years" : "this year"}
          .
        </p>
      )}
    </section>
  );
}

/** Such as "2023 and 2025". */
const listed = (names: string[]) =>
  new Intl.ListFormat("en", { type: "conjunction" }).format(names);

const soFar = (year: number, thisYear: number) => (year >= thisYear ? ", so far" : "");
const yearsFrom = (first: number, last: number) =>
  Array.from({ length: last - first + 1 }, (_, index) => first + index);

/** An amount with its name and the color that it has in the graph. */
const key = (kind: string, name: string, amount: string) => (
  <span key={kind} className="money key" data-kind={kind}>
    {name} {amount}
  </span>
);

/** The years below a graph. With little room, some of them are left out, but never the last. */
function YearNames(props: { years: number[]; thisYear: number; marked: number | null }) {
  const { years } = props;
  return (
    <div
      className="ticks years"
      aria-hidden="true"
      style={{ "--years": years.length } as React.CSSProperties}
    >
      {years.map((year, index) => {
        const fromLast = years.length - 1 - index;
        return (
          <span
            key={year}
            data-every={fromLast % 2 ? 1 : fromLast % 4 ? 2 : 4}
            data-marked={year === props.marked || undefined}
            style={{ left: `${middleOf(index, years.length)}%` }}
          >
            {year}
            {year >= props.thisYear && (
              <>
                <br />
                so far
              </>
            )}
          </span>
        );
      })}
    </div>
  );
}

const PARTS = [
  ["funds", "Available"],
  ["assets", "Assets"],
  ["debts", "Debts"],
] as const;

/** The end of every month, with all currencies on the same years. */
function WealthOverTime({ trends, thisYear }: { trends: Trends; thisYear: number }) {
  const { wealth, firstYear, lastYear } = trends;
  const years = yearsFrom(firstYear, lastYear);
  // Months are counted from January of the first year.
  const placeOf = (month: string) =>
    (Number(month.slice(0, 4)) - firstYear) * 12 + Number(month.slice(5)) - 1;
  const last = Math.max(...wealth.map((w) => placeOf(w.months.at(-1)!.month)));
  const { marked, over, scrub } = useMarker({
    first: Math.min(...wealth.map((w) => placeOf(w.months[0]!.month))),
    last,
    usual: last,
    keepsTouch: true,
  });
  const year = firstYear + Math.floor(marked / 12);
  const name = formatMonth(`${year}-${String((marked % 12) + 1).padStart(2, "0")}`);
  const shown = wealth.map((w) => ({
    ...w,
    month: w.months[marked - placeOf(w.months[0]!.month)],
    // A part that a currency never had is not named.
    parts: PARTS.filter(([part]) => w.months.some((month) => !isZero(month[part]))),
  }));
  const texts = shown.flatMap(({ currency, month, parts }) =>
    month
      ? [
          `wealth ${formatShown(month.wealth, currency)}`,
          ...parts.map(
            ([part, title]) => `${title.toLowerCase()} ${formatShown(month[part], currency)}`,
          ),
        ]
      : [],
  );
  return (
    <section className="panel graph trends" aria-labelledby="wealth-over-time">
      <div className="title">
        <h2 id="wealth-over-time">Wealth over time</h2>
        <span className="marked">{name}</span>
      </div>
      <div className="plots" {...over(years.length * 12)}>
        {shown.map(({ currency, months, month, parts }) => {
          const start = placeOf(months[0]!.month);
          const values = months.map((m) => {
            const [funds, assets, debts] = [Number(m.funds), Number(m.assets), Number(m.debts)];
            // Available money is next to zero on both sides, and the others are beyond it.
            const [up, down] = [Math.max(funds, 0), Math.min(funds, 0)];
            return { up, down, top: up + assets, bottom: down + debts, wealth: Number(m.wealth) };
          });
          const ticks = ticksOf([0, ...values.flatMap((v) => [v.top, v.bottom, v.wealth])]);
          const y = heightIn(ticks);
          type Edge = (value: (typeof values)[number]) => number;
          const area = (kind: string, from: Edge, to: Edge) => {
            const edge = (at: Edge) =>
              values.map((value, i) => `${middleOf(start + i, years.length * 12)},${y(at(value))}`);
            return (
              <polygon
                data-kind={kind}
                points={[...edge(to), ...edge(from).reverse()].join(" ")}
              />
            );
          };
          return (
            <Plot
              key={currency}
              kind="history"
              currency={currency}
              label={`Available money, assets, debts and wealth in ${currency} at the end of each month`}
              count={years.length * 12}
              start={start}
              line={values.map((v) => v.wealth)}
              ticks={ticks}
              marked={marked}
              names={<YearNames years={years} thisYear={thisYear} marked={year} />}
              readout={
                month ? (
                  <>
                    <strong>{key("wealth", "Wealth", formatShown(month.wealth, currency))}</strong>
                    {parts.map(([part, title]) =>
                      key(part, title, formatShown(month[part], currency)),
                    )}
                  </>
                ) : (
                  <small>
                    {currency} starts in {formatMonth(months[0]!.month)}.
                  </small>
                )
              }
              shapes={
                <>
                  {area("funds", (v) => v.down, (v) => v.up)}
                  {area("assets", (v) => v.up, (v) => v.top)}
                  {area("debts", (v) => v.bottom, (v) => v.down)}
                </>
              }
            />
          );
        })}
        {scrub({
          min: 0,
          max: last,
          label: "Month in the graph",
          text: `${name}: ${texts.join(", ")}`,
        })}
      </div>
      <p className="hint">Available money and assets, minus debts, at the end of each month.</p>
    </section>
  );
}

/** Bars of each year. The parts of a year are on each other, those below zero downwards. */
function YearBars(props: {
  kind: "growth" | "reason" | "pay";
  currency: Currency;
  label: string;
  years: number[];
  thisYear: number;
  /** The marked year, which another currency or source may have and this one not. */
  marked: number;
  /** The parts of the year at an index. Those of zero have no bar. */
  parts: (index: number) => { kind: string; amount: string }[];
  readout: ReactNode;
}) {
  const { years } = props;
  const index = years.indexOf(props.marked);
  const bars = years.map((_, at) => {
    let [up, down] = [0, 0];
    return props
      .parts(at)
      .map(({ kind, amount }) => ({ kind, value: Number(amount) }))
      .filter(({ value }) => value !== 0)
      .map(({ kind, value }) => {
        const from = value > 0 ? up : down;
        if (value > 0) up += value;
        else down += value;
        return { kind, from: Math.max(from, from + value), to: Math.min(from, from + value) };
      });
  });
  const ticks = ticksOf([0, ...bars.flat().flatMap(({ from, to }) => [from, to])]);
  const y = heightIn(ticks);
  return (
    <Plot
      kind={props.kind}
      currency={props.currency}
      label={props.label}
      count={years.length}
      ticks={ticks}
      marked={index < 0 ? null : index}
      readout={props.readout}
      names={<YearNames years={years} thisYear={props.thisYear} marked={props.marked} />}
    >
      {index >= 0 && (
        <span
          className="year"
          style={{ left: `${(index / years.length) * 100}%`, width: `${100 / years.length}%` }}
        />
      )}
      {bars.flatMap((parts, at) =>
        parts.map(({ kind, from, to }) => (
          <span
            key={`${kind}-${years[at]}`}
            className="column"
            data-kind={kind}
            data-stacked={to > 0 || undefined}
            style={
              {
                "--years": years.length,
                left: `${middleOf(at, years.length)}%`,
                top: `${y(from)}%`,
                height: `${y(to) - y(from)}%`,
              } as React.CSSProperties
            }
          />
        )),
      )}
    </Plot>
  );
}

/** Marks a year in all graphs of a section, whatever currency or source they are of. */
function useYears(all: { years: { year: number }[] }[]) {
  const years = all.flatMap((one) => one.years.map(({ year }) => year));
  const last = Math.max(...years, 0);
  return useMarker({ first: Math.min(...years, last), last, usual: last, keepsTouch: true });
}

const REASONS = [
  ["incomeLessCosts", "Income less costs"],
  ["gains", "Interest and dividends"],
  ["debtInterest", "Interest on debts"],
  ["fees", "Fees"],
  ["market", "Market changes"],
  ["exchanged", "Exchanged"],
  ["onItsWay", "On its way"],
] as const;

function GrowthByYear({ wealth, thisYear }: { wealth: WealthHistory[]; thisYear: number }) {
  const { marked, over, scrub } = useYears(wealth);
  return (
    <section className="trends" aria-labelledby="growth-by-year">
      <div className="part">
        <h2 id="growth-by-year">Growth by year</h2>
        <p className="hint">
          How much wealth changed, without the accounts that were opened. Each graph has its own
          scale.
        </p>
      </div>
      {wealth.map(({ currency, years }) => {
        const names = years.map(({ year }) => year);
        const row = years.find(({ year }) => year === marked);
        const reasons = REASONS.filter(([reason]) => years.some((year) => !isZero(year[reason])));
        const graph = (kind: "growth" | "reason", of: "growth" | (typeof REASONS)[number][0], title: string) => (
          <div key={of}>
            <h4>{title}</h4>
            <YearBars
              kind={kind}
              currency={currency}
              label={`${title} in ${currency} in each year`}
              years={names}
              thisYear={thisYear}
              marked={marked}
              parts={(index) => {
                const amount = years[index]![of];
                return [{ kind: isNegative(amount) ? "below" : "above", amount }];
              }}
              readout={
                row ? (
                  <strong className="money">{formatSigned(row[of], currency)}</strong>
                ) : (
                  <small>Not in {marked}</small>
                )
              }
            />
          </div>
        );
        const all = [["growth", "Growth"], ...reasons] as const;
        const texts = row
          ? all.map(([of, title]) => `${title.toLowerCase()} ${formatSigned(row[of], currency)}`)
          : [`nothing in ${currency}`];
        return (
          <section key={currency} className="panel" aria-label={`Growth in ${currency}`}>
            <h3>{currency}</h3>
            <div className="plots years-growth" {...over(names.length, names[0])}>
              {graph("growth", "growth", "Growth")}
              {reasons.length > 0 && (
                <div className="small">
                  {reasons.map(([reason, title]) => graph("reason", reason, title))}
                </div>
              )}
              {scrub({
                min: names[0]!,
                max: names.at(-1)!,
                label: `Year in the graphs of growth in ${currency}`,
                text: `${marked}${soFar(marked, thisYear)}: ${texts.join(", ")}`,
              })}
            </div>
            <YearsTable
              label={`Growth in ${currency}`}
              years={names}
              thisYear={thisYear}
              address={dashboardAddress}
              rows={[
                { name: "Wealth at the start", cells: years.map((y) => formatShown(y.start, currency)) },
                ...reasons.map(([reason, name]) => ({
                  name,
                  cells: years.map((y) =>
                    isZero(y[reason]) ? null : formatSigned(y[reason], currency),
                  ),
                })),
                {
                  name: "Growth",
                  sum: true,
                  cells: years.map((y) => formatSigned(y.growth, currency)),
                },
                {
                  name: "Opened accounts",
                  cells: years.map((y) =>
                    isZero(y.opened) ? null : formatSigned(y.opened, currency),
                  ),
                },
                {
                  name: "Wealth at the end",
                  sum: true,
                  cells: years.map((y) => formatShown(y.end, currency)),
                },
              ]}
            />
            {years.some((year) => !isZero(year.opened)) && (
              <p className="hint">
                Opened accounts had their money before they were in the app, so they are not growth.
              </p>
            )}
          </section>
        );
      })}
    </section>
  );
}

/** From the largest part of the gross amount to what was deducted, as in the table. */
const PAY = [
  ["net", "Net", "Net"],
  ["tax", "Taxes", "Taxes"],
  ["pension", "Pension", "Pension"],
  ["commission", "Commissions", "Commissions"],
  ["other", "Other", "Other deductions"],
] as const;

function PayByYear(props: {
  pay: PayHistory[];
  nameOfSource: (source: PayHistory) => string;
  thisYear: number;
}) {
  const { pay, thisYear } = props;
  const { marked, over, scrub } = useYears(pay);
  return (
    <section className="trends" aria-labelledby="pay-by-year">
      <div className="part">
        <h2 id="pay-by-year">Pay by year</h2>
        {pay.length > 0 ? (
          <p className="hint">
            From gross to net, for each source on the <Link to="/deductions">Deductions</Link> page.
          </p>
        ) : (
          <p className="empty">
            No payment is known to have deductions. Add a payslip or a commission on the{" "}
            <Link to="/deductions">Deductions</Link> page to see here what became of the gross pay.
          </p>
        )}
      </div>
      <div className="pays">
        {pay.map((source) => {
          const { currency, years } = source;
          const name = `${props.nameOfSource(source)}, ${currency}`;
          const names = years.map(({ year }) => year);
          const row = years.find(({ year }) => year === marked);
          const used = PAY.filter(([part]) => years.some((year) => !isZero(year[part])));
          const incomplete = years.filter((year) => !isZero(year.withoutDetails));
          // Money without a payslip is net pay too. Only its gross amount is not known.
          const without = row && !isZero(row.withoutDetails);
          const amounts = [
            ...(row?.hasDetails ? [["net", "Net", formatShown(row.arrived, currency)]] : []),
            ...(without
              ? [
                  [
                    "without",
                    row.hasDetails ? "Of net, without payslip" : "Net, without payslip",
                    formatShown(row.withoutDetails, currency),
                  ],
                ]
              : []),
            ...(row?.hasDetails
              ? used
                  .filter(([part]) => part !== "net")
                  .map(([part, title]) => [part, title, formatShown(row[part], currency)])
              : []),
          ];
          const gross = row?.hasDetails ? `Gross ${formatShown(row.gross, currency)}` : null;
          const share = row?.deductedShare == null ? null : `${row.deductedShare}% deducted`;
          const texts = [gross, share, ...amounts.map(([, title, amount]) => `${title} ${amount}`)];
          const said = texts.filter((text) => text !== null);
          const cells = (amountOf: (year: (typeof years)[number]) => string) =>
            years.map((year) =>
              isZero(amountOf(year)) ? null : formatShown(amountOf(year), currency),
            );
          const shares = (of: "taxShare" | "deductedShare") =>
            years.map((year) => (year[of] == null ? null : `${year[of]}%`));
          return (
            <section
              key={`${source.categoryId} ${currency}`}
              className="panel"
              aria-label={`Pay: ${name}`}
            >
              <h3 className="own">{name}</h3>
              <div className="plots" {...over(names.length, names[0])}>
                <YearBars
                  kind="pay"
                  currency={currency}
                  label={`What became of the gross pay of ${name} in each year`}
                  years={names}
                  thisYear={thisYear}
                  marked={marked}
                  parts={(index) => {
                    const year = years[index]!;
                    return [
                      { kind: "net", amount: year.net },
                      { kind: "without", amount: year.withoutDetails },
                      ...PAY.slice(1).map(([kind]) => ({ kind, amount: year[kind] })),
                      // Taxes that were given back are only in the table.
                    ].filter(({ amount }) => isPositive(amount));
                  }}
                  readout={
                    said.length === 0 ? (
                      <small>Nothing in {marked}</small>
                    ) : (
                      <>
                        {gross && <strong className="money">{gross}</strong>}
                        {share && <span>{share}</span>}
                        {amounts.map(([part, title, amount]) => key(part!, title!, amount!))}
                      </>
                    )
                  }
                />
                {scrub({
                  min: names[0]!,
                  max: names.at(-1)!,
                  label: `Year in the graph of ${name}`,
                  text: `${marked}${soFar(marked, thisYear)}: ${said.join(", ") || "nothing"}`,
                })}
              </div>
              {incomplete.length > 0 && (
                <p className="hint">
                  Gross pay is not complete in {listed(incomplete.map(({ year }) => String(year)))},
                  because payslips are missing.
                </p>
              )}
              <YearsTable
                label={`Pay: ${name}`}
                years={names}
                thisYear={thisYear}
                address={deductionsAddress}
                rows={[
                  { name: "Gross", sum: true, cells: cells((year) => year.gross) },
                  ...PAY.slice(1).map(([part, , title]) => ({
                    name: title,
                    cells: cells((year) => negated(year[part])),
                  })),
                  { name: "Net", sum: true, cells: cells((year) => year.arrived) },
                  { name: "Of net, without payslip", cells: cells((year) => year.withoutDetails) },
                  { name: "Taxes, share of gross", cells: shares("taxShare") },
                  { name: "Deducted, share of gross", cells: shares("deductedShare") },
                ]}
              />
            </section>
          );
        })}
      </div>
    </section>
  );
}

/** Income, costs and repayments under each other, all as totals or all as averages per month. */
function ByYear({ trends, lists, thisYear }: { trends: Trends; lists: Lists; thisYear: number }) {
  const [perMonth, setPerMonth] = useState(false);
  const category = (id: number) => nameOf(lists.categories, id);
  const all = [
    {
      what: "Income",
      hint: "What arrived, without what was deducted before.",
      tables: trends.income,
      nameOfRow: category,
    },
    { what: "Costs", hint: "Expenses minus refunds.", tables: trends.costs, nameOfRow: category },
    {
      what: "Repayments",
      hint: "What you paid to accounts with regular repayments. It is not part of the costs.",
      tables: trends.repayments,
      nameOfRow: (id: number) => nameOf(lists.accounts, id),
    },
  ];
  return all
    .filter(({ tables }) => tables.length > 0)
    .map(({ what, hint, tables, nameOfRow }) => (
      <section key={what} className="trends" aria-label={`${what} by year`}>
        <div className="part joined">
          <h2>{what} by year</h2>
          <p className="hint">
            {hint}{" "}
            {perMonth
              ? "What comes once a year makes the beginning of a year look high."
              : `${thisYear} is not over, so compare it with other years by the months average.`}
          </p>
          <div className="choice" role="group" aria-label={`Amounts of ${what.toLowerCase()}`}>
            <button type="button" aria-pressed={!perMonth} onClick={() => setPerMonth(false)}>
              Totals
            </button>
            <button type="button" aria-pressed={perMonth} onClick={() => setPerMonth(true)}>
              Months average
            </button>
          </div>
        </div>
        {tables.map((table) => (
          <ByYearTable
            key={table.currency}
            what={what}
            table={table}
            nameOfRow={nameOfRow}
            nameOfGroup={(id) => nameOf(lists.groups, id)}
            perMonth={perMonth}
            thisYear={thisYear}
          />
        ))}
      </section>
    ));
}

function ByYearTable(props: {
  what: string;
  table: CurrencyByYear;
  nameOfRow: (id: number) => string;
  nameOfGroup: (id: number) => string;
  perMonth: boolean;
  thisYear: number;
}) {
  const { what, table, perMonth, thisYear } = props;
  const { currency, years, groups, sum } = table;
  // Only averages can be compared while this year is not over.
  const now = years.indexOf(thisYear);
  const row = ({ amounts, total }: AmountsByYear) => {
    const change = now > 0 ? amounts[now]!.change : null;
    return {
      cells: amounts.map(({ total, average }) => {
        const amount = perMonth ? average : total;
        return amount == null || isZero(total) ? null : formatShown(amount, currency);
      }),
      last: !perMonth
        ? formatShown(total, currency)
        : change == null || isZero(change)
          ? null
          : formatSigned(change, currency),
    };
  };
  const hasGroups = groups.some(({ groupId }) => groupId != null);
  const rows = groups.flatMap((group) => [
    ...(hasGroups
      ? [
          {
            id: `group ${group.groupId}`,
            name: group.groupId == null ? "Without a group" : props.nameOfGroup(group.groupId),
            sum: true,
            ...row(group.sum),
          },
        ]
      : []),
    ...group.rows.map((one) => ({
      id: `row ${one.id}`,
      name: props.nameOfRow(one.id),
      within: hasGroups,
      ...row(one),
    })),
  ]);
  return (
    <section className="panel" aria-label={`${what} in ${currency}`}>
      <h3>{currency}</h3>
      <YearsTable
        // The table starts at its last columns again, because their width changes.
        key={perMonth ? "month" : "total"}
        label={`${what} in ${currency}`}
        aligned
        years={years}
        thisYear={thisYear}
        rows={[...rows, { name: `All ${what.toLowerCase()}`, sum: true, ...row(sum) }]}
        last={
          !perMonth ? (
            "All years"
          ) : now > 0 ? (
            <>
              Change<small>since {thisYear - 1}</small>
            </>
          ) : undefined
        }
      />
    </section>
  );
}

interface YearRow {
  /** Tells rows apart that can have the same name. */
  id?: string;
  name: string;
  sum?: boolean;
  /** Whether the row belongs to the group above it. */
  within?: boolean;
  cells: (string | null)[];
  /** The cell of the last column that is not a year. */
  last?: string | null;
}

/** Years beside each other. A row without anything in any year is not shown. */
function YearsTable(props: {
  label: string;
  years: number[];
  thisYear: number;
  /** Where the head of a year leads, if anywhere. */
  address?: (year: number) => string;
  rows: YearRow[];
  /** The head of a last column that is not a year. */
  last?: ReactNode;
  /** Whether the columns are at the same place in all such tables with the same years. */
  aligned?: boolean;
}) {
  const frame = useRef<HTMLDivElement>(null);
  // The latest year is looked at most, so a table that does not fit starts there.
  useEffect(() => {
    const toLatest = () => {
      if (frame.current) frame.current.scrollLeft = frame.current.scrollWidth;
    };
    toLatest();
    // The table can become wider when its font arrives.
    void document.fonts?.ready.then(toLatest);
  }, []);
  return (
    <div className="scroll" ref={frame}>
      <table
        className={`year-table trends-table${props.aligned ? " aligned" : ""}`}
        style={{ "--years": props.years.length } as React.CSSProperties}
        aria-label={props.label}
      >
        <thead>
          <tr>
            <th scope="col">
              <span className="unseen">What</span>
            </th>
            {props.years.map((year) => (
              <th key={year} scope="col">
                {props.address ? <Link to={props.address(year)}>{year}</Link> : year}
                {year >= props.thisYear && <small>so far</small>}
              </th>
            ))}
            {props.last !== undefined && <th scope="col">{props.last}</th>}
          </tr>
        </thead>
        <tbody>
          {props.rows
            .filter(({ cells }) => cells.some((cell) => cell !== null))
            .map(({ id, name, sum, within, cells, last }) => (
              <tr key={id ?? name} className={sum ? "sum" : within ? "within" : undefined}>
                <th scope="row">{name}</th>
                {[...cells, ...(props.last === undefined ? [] : [last ?? null])].map((cell, index) => (
                  <td key={props.years[index] ?? "last"}>
                    <span className={cell === null ? "money nil" : "money"}>{cell ?? "·"}</span>
                  </td>
                ))}
              </tr>
            ))}
        </tbody>
      </table>
    </div>
  );
}
