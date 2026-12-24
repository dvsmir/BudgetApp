import { useState } from "react";
import { Link } from "react-router";
import type { Account, AccountPeriod, CurrencyYear, Move, Wealth, WealthPeriod } from "../api";
import { type Lists, nameOf } from "../data";
import { formatShown, formatSigned, isNegative, isZero, negated } from "../money";

/** The year for null, or a month from 0 to 11. */
type Period = number | null;
const periodOf = <T,>(of: { months: T[]; total: T | WealthPeriod }, period: Period) =>
  (period === null ? of.total : of.months[period]!) as T;

const REASONS = [
  ["incomeLessCosts", "Income less costs"],
  ["gains", "Interest and dividends"],
  ["debtInterest", "Interest on debts"],
  ["fees", "Fees"],
  ["market", "Market changes"],
  ["exchanged", "Exchanged"],
  ["opened", "Opened accounts"],
  ["onItsWay", "On its way"],
] as const;

/** What changed the wealth in the year or in a month, and below it the same by account. */
export function Why(props: {
  id: string;
  wealth: Wealth[];
  period: Period;
  /** Such as "2026" or "March". */
  name: string;
  lists: Lists;
  /** The cash flow, which knows what was borrowed in a month. */
  currencies: CurrencyYear[];
  /** Whether the table by account is open at first. */
  open?: boolean;
}) {
  const { period, lists } = props;
  const shown = props.wealth.filter((w) => periodOf<WealthPeriod>(w, period).inUse);
  return (
    <section className="panel" aria-labelledby={props.id}>
      <h2 id={props.id}>Why wealth changed in {props.name}</h2>
      {shown.length === 0 && <p className="empty">Nothing was recorded in {props.name}.</p>}
      <div className="whys">
        {shown.map((wealth) => {
          const { currency } = wealth;
          const row = periodOf<WealthPeriod>(wealth, period);
          const reasons = REASONS.filter(([key]) => !isZero(row[key]));
          const largest = Math.max(...reasons.map(([key]) => Math.abs(Number(row[key]))));
          const flow = props.currencies.find((c) => c.currency === currency);
          // A loan in another currency does change the wealth of both, as an exchange.
          const borrowed = (period === null ? [] : (flow?.months[period]!.moves ?? [])).filter(
            (move) =>
              move.kind === "borrowed" && accountOf(lists, move.accountId)?.currency === currency,
          );
          return (
            <div key={currency} className="why" data-currency={currency}>
              <p className="sum">
                <span className="money">{formatSigned(row.change, currency)}</span>
                <small>
                  from <span className="money">{formatShown(row.start, currency)}</span> to{" "}
                  <span className="money">{formatShown(row.end, currency)}</span>
                </small>
              </p>
              {reasons.length > 0 && (
                <table className="reasons">
                  <tbody>
                    {reasons.map(([key, title]) => (
                      <tr key={key}>
                        <th scope="row">{title}</th>
                        <td className="both" aria-hidden="true">
                          <span
                            data-below={isNegative(row[key]) || undefined}
                            style={{
                              width: `${Math.max((Math.abs(Number(row[key])) / largest) * 50, 0.5).toFixed(1)}%`,
                            }}
                          />
                        </td>
                        <td>
                          <span className="money">{formatSigned(row[key], currency)}</span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
              {borrowed.map((move) => (
                <p key={move.accountId} className="hint">
                  <span className="money">{formatShown(move.amount, currency)}</span> borrowed from{" "}
                  {nameOf(lists.accounts, move.accountId!)} is not in this change: available money
                  and debts both grew by it.
                </p>
              ))}
            </div>
          );
        })}
      </div>
      {shown.length > 0 && (
        <ByAccount wealth={shown} period={period} lists={lists} open={props.open ?? false} />
      )}
    </section>
  );
}

const accountOf = (lists: Lists, id?: number | null): Account | undefined =>
  lists.accounts.find((account) => account.id === id);

const COLUMNS = [
  ["start", "Start"],
  ["moved", "In/out"],
  ["interest", "Interest"],
  ["dividend", "Dividends"],
  ["fees", "Fees"],
  ["market", "Market change"],
  ["opened", "Opened"],
  ["end", "End"],
] as const;

function ByAccount(props: { wealth: Wealth[]; period: Period; lists: Lists; open: boolean }) {
  const { wealth, period, lists } = props;
  // Later the browser remembers whether it is open.
  const [open] = useState(props.open);
  // Opened accounts only have a column when there are some.
  const columns = COLUMNS.filter(
    ([key]) =>
      key !== "opened" ||
      wealth.some((w) => w.accounts.some((a) => !isZero(periodOf<AccountPeriod>(a, period).opened))),
  );
  const cells = (row: AccountPeriod, currency: Wealth["currency"]) =>
    columns.map(([key]) => (
      <td key={key}>
        {isZero(row[key]) && key !== "start" && key !== "end" ? (
          <span className="money nil">·</span>
        ) : (
          <span className="money">{formatShown(row[key], currency)}</span>
        )}
      </td>
    ));
  return (
    <details className="by-account" open={open}>
      <summary>By account</summary>
      <div className="scroll">
        <table className="investments">
          <thead>
            <tr>
              <th scope="col">
                <span className="unseen">Account</span>
              </th>
              {columns.map(([key, title]) => (
                <th key={key} scope="col">
                  {title}
                </th>
              ))}
            </tr>
          </thead>
          {wealth.map((w) => (
            <tbody key={w.currency} aria-label={w.currency}>
              {w.accounts.map((account) => {
                const row = periodOf<AccountPeriod>(account, period);
                const id = account.accountId;
                return (
                  row.inUse && (
                    <tr key={id ?? "available"}>
                      <th scope="row">
                        {id == null ? (
                          "Available money"
                        ) : (
                          <>
                            <Link to={`/accounts/${id}`}>{nameOf(lists.accounts, id)}</Link>
                            {accountOf(lists, id)?.archived && (
                              <span className="later"> (archived)</span>
                            )}
                          </>
                        )}
                      </th>
                      {cells(row, w.currency)}
                    </tr>
                  )
                );
              })}
              <tr className="total">
                <th scope="row">Total {w.currency}</th>
                {cells(periodOf<WealthPeriod>(w, period), w.currency)}
              </tr>
            </tbody>
          ))}
        </table>
      </div>
      <p className="hint">
        In/out of available money is income, costs and transfers together. In/out of the other
        accounts is money that was transferred to or from them.
      </p>
    </details>
  );
}

const MOVES: Record<Move["kind"], (name: string) => string> = {
  borrowed: (name) => `Borrowed: ${name}`,
  paidBack: (name) => `Paid back: ${name}`,
  from: (name) => `From ${name}`,
  to: (name) => `To ${name}`,
  exchanged: () => "Exchanged",
  onItsWay: () => "On its way between accounts",
};

/** From the income of a month to what is left, and from there to the change of the funds. */
export function MonthFlow(props: {
  currencies: CurrencyYear[];
  month: number;
  name: string;
  lists: Lists;
}) {
  const shown = props.currencies.filter((c) => c.months[props.month]!.inUse);
  return (
    <section className="panel" aria-labelledby="month-flow">
      <h2 id="month-flow">Cash flow in {props.name}</h2>
      {shown.length === 0 && (
        <p className="empty">No money came in or went out in {props.name}.</p>
      )}
      {shown.map(({ currency, months }) => {
        const month = months[props.month]!;
        const line = (key: string, title: string, amount: string, sum = false) => (
          <div key={key} className={sum ? "sum" : undefined}>
            <dt>
              {title}
              {key === "repayments" && month.repaidInterest && month.repaidOff && (
                <small>
                  <span className="money">{formatShown(month.repaidInterest, currency)}</span>{" "}
                  interest, <span className="money">{formatShown(month.repaidOff, currency)}</span>{" "}
                  paid off
                </small>
              )}
            </dt>
            <dd className="money">
              {key === "change" ? formatSigned(amount, currency) : formatShown(amount, currency)}
            </dd>
          </div>
        );
        return (
          <dl key={currency} className="flow" data-currency={currency}>
            {line("income", "Income", month.income)}
            {line("costs", "Costs", negated(month.costs))}
            {!isZero(month.repayments) &&
              line("repayments", "Repayments", negated(month.repayments))}
            {line("left", "Left", month.balance, true)}
            {month.moves.map((move) =>
              line(
                `${move.kind}-${move.accountId}`,
                MOVES[move.kind](
                  move.accountId == null ? "" : nameOf(props.lists.accounts, move.accountId),
                ),
                move.amount,
              ),
            )}
            {!isZero(month.opened) && line("opened", "Opened accounts", month.opened)}
            {line("change", "Available changed by", month.change, true)}
          </dl>
        );
      })}
    </section>
  );
}
