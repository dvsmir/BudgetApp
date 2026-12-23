import { useQuery } from "@tanstack/react-query";
import { useId } from "react";
import { type Account, call, client, type Currency, type ValueUpdateItem } from "../api";
import { formatDay, formatShortDate, today } from "../dates";
import { formatMoney, sumOf } from "../money";
import { ErrorNote, Field, Money } from "../ui";

/** An interest percentage as it is typed. */
export interface TypedInterest {
  from: string;
  percent: string;
}

/** The percentage as the API expects it, or null when it cannot be read. */
export function parsePercent(text: string): string | null {
  const clean = text.replace(/[\s%]/g, "").replace(",", ".");
  return /^\d{1,3}(\.\d{1,2})?$/.test(clean) && Number(clean) <= 100 ? clean : null;
}

/** The percentages as the API expects them, or null when one cannot be read. */
export function parseInterest(list: TypedInterest[]): TypedInterest[] | null {
  const parsed = list.map(({ from, percent }) => ({ from, percent: parsePercent(percent) }));
  return parsed.every((one): one is TypedInterest => one.percent !== null && one.from !== "")
    ? parsed
    : null;
}

/** The value updates of an account, newest first. */
export function useValueUpdates(account?: Account) {
  return useQuery({
    queryKey: ["value-updates", account?.id],
    enabled: account?.type === "tracking",
    queryFn: () =>
      call(
        client.GET("/api/v1/accounts/{id}/value-updates", {
          params: { path: { id: account!.id } },
        }),
      ),
  });
}

/** The interest percentages of an account with regular repayments, each from a date. */
export function InterestFields(props: {
  value: TypedInterest[];
  onChange: (value: TypedInterest[]) => void;
  /** The percentages of the saved account. */
  saved: TypedInterest[];
  /** Offered as the date of the first percentage. */
  openingDate: string;
  currency: Currency;
  /** The value updates of the account, which can have interest that was entered by hand. */
  updates: ValueUpdateItem[];
  /** The message of the service about them. */
  problem?: string;
}) {
  const { value, onChange } = props;
  const change = (at: number, part: Partial<TypedInterest>) =>
    onChange(value.map((one, index) => (index === at ? { ...one, ...part } : one)));
  return (
    <fieldset className="interest">
      <legend>Interest in each repayment</legend>
      <p className="hint">
        The part of a payment that is interest does not lower the debt. It is calculated, so only
        the payment itself is recorded. Add a percentage from a new date when it changes.
      </p>
      {value.map((one, at) => {
        const wrong = one.percent.trim() !== "" && parsePercent(one.percent) === null;
        return (
          <div key={at} className="percentage">
            <Field label="Percentage">
              {(control) => (
                <input
                  {...control}
                  required
                  inputMode="decimal"
                  autoComplete="off"
                  value={one.percent}
                  aria-invalid={wrong || undefined}
                  onChange={(event) => change(at, { percent: event.target.value })}
                />
              )}
            </Field>
            <Field label="From">
              {(control) => (
                <input
                  {...control}
                  type="date"
                  required
                  value={one.from}
                  onChange={(event) => change(at, { from: event.target.value })}
                />
              )}
            </Field>
            <button
              type="button"
              className="quiet"
              aria-label={`Remove percentage ${at + 1}`}
              onClick={() => onChange(value.filter((_, index) => index !== at))}
            >
              Remove
            </button>
            {wrong && (
              <p className="problem">A percentage is from 0 to 100, with at most two decimals.</p>
            )}
          </div>
        );
      })}
      {props.problem && (
        <p className="problem" role="alert">
          {props.problem}
        </p>
      )}
      <button
        type="button"
        onClick={() =>
          onChange([...value, { percent: "", from: value.length ? today() : props.openingDate }])
        }
      >
        Add a percentage
      </button>
      <CountsTwice {...props} />
    </fieldset>
  );
}

/** Says when interest was also entered by hand, while the percentages are being changed. */
function CountsTwice(props: {
  value: TypedInterest[];
  saved: TypedInterest[];
  currency: Currency;
  updates: ValueUpdateItem[];
}) {
  const { value, saved, updates, currency } = props;
  const first = value.map((one) => one.from).filter(Boolean).sort()[0];
  if (first === undefined || JSON.stringify(value) === JSON.stringify(saved)) {
    return null;
  }
  const found = updates.filter((u) => u.reason === "interest" && u.date >= first);
  if (found.length === 0) {
    return null;
  }
  const sum = formatMoney(sumOf(found.map((u) => u.amount)), currency);
  return (
    <p className="notice" role="status">
      {found.length === 1
        ? `1 value update since ${formatShortDate(first)} is interest too: ${sum}. It counts in addition to the calculated interest. Delete it if the percentage replaces it.`
        : `${found.length} value updates since ${formatShortDate(first)} are interest too, together ${sum}. They count in addition to the calculated interest. Delete those that the percentage replaces.`}
    </p>
  );
}

/** What was paid to an account with regular repayments, and how much of it was interest. */
export function Repayments({ account }: { account: Account }) {
  const id = useId();
  const years = useQuery({
    queryKey: ["repayments", account.id],
    queryFn: () =>
      call(
        client.GET("/api/v1/accounts/{id}/repayments", { params: { path: { id: account.id } } }),
      ),
  });
  const money = (amount: string) => <Money amount={amount} currency={account.currency} />;
  return (
    <section className="panel" aria-labelledby={id}>
      <h2 id={id}>Repayments</h2>
      <ErrorNote error={years.error} />
      {years.data?.length === 0 && <p className="empty">No repayments yet.</p>}
      {years.data?.map((year, at) => (
        <details key={year.year} open={at === 0}>
          <summary>{year.year}</summary>
          <div className="scroll">
            <table className="repayments" aria-label={`Repayments of ${year.year}`}>
              <thead>
                <tr>
                  <th scope="col">Date</th>
                  <th scope="col">Paid</th>
                  <th scope="col">Interest</th>
                  <th scope="col">Repaid</th>
                </tr>
              </thead>
              <tbody>
                {year.repayments.map((one) => (
                  <tr key={one.id}>
                    <th scope="row">{formatDay(one.date)}</th>
                    <td>{money(one.paid)}</td>
                    <td>{money(one.interest)}</td>
                    <td>{money(one.repaid)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <th scope="row">Total</th>
                  <td>{money(year.paid)}</td>
                  <td>{money(year.interest)}</td>
                  <td>{money(year.repaid)}</td>
                </tr>
              </tfoot>
            </table>
          </div>
        </details>
      ))}
    </section>
  );
}
