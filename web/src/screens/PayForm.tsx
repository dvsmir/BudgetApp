import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useEffect, useId, useState } from "react";
import {
  call,
  client,
  type Currency,
  type PayDetails,
  type Payer,
  type PayGroup,
  type PayInput,
} from "../api";
import { type Lists, nameOf, useChange } from "../data";
import { formatShortDate } from "../dates";
import { CURRENCIES, formatMoney, isNegative, isPositive, isZero, negated } from "../money";
import {
  checkPay,
  DEDUCTED,
  differenceOf,
  EARNED,
  type Learned,
  learnedKey,
  type PayDraft,
  type PayDraftLine,
  usualLines,
} from "../pay";
import { ConfirmButton, ErrorNote, Field } from "../ui";

const versionOf = (saved: PayDetails) => ({
  path: { id: saved.id },
  query: { version: saved.version },
});

/** Pay details of a payslip or by hand, new or saved. */
export function PayForm(props: {
  lists: Lists;
  payers: Payer[];
  draft: PayDraft;
  /** The saved pay details when they are changed. */
  saved?: PayDetails;
  /** Recognizes a payslip that was read. */
  reference?: string;
  /** The transaction from which the form was opened. */
  transaction?: number;
  /** Groups chosen for another payslip a moment ago. */
  learned?: Learned;
  /** Says whether something was typed that is not saved. */
  onTyped?: (typed: boolean) => void;
  onSaved: (saved: PayDetails, lines: PayDraftLine[]) => void;
  onDeleted?: () => void;
  onReload?: () => void;
}) {
  const { lists, payers, learned, reference, onTyped } = props;
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [{ saved, draft: first }] = useState(props);
  const [draft, setDraft] = useState(first);
  const names = useId();
  const change = (change: Partial<PayDraft>) => setDraft((draft) => ({ ...draft, ...change }));
  const changeLine = (key: number, change: Partial<PayDraftLine>) =>
    setDraft((draft) => ({
      ...draft,
      lines: draft.lines.map((line) => (line.key === key ? { ...line, ...change } : line)),
    }));
  const typed = JSON.stringify(draft) !== JSON.stringify(first);
  useEffect(() => onTyped?.(typed), [typed]);

  const { payer, period, date, currency } = draft;
  const lines = draft.lines.map((line) => ({
    ...line,
    group: line.group ?? learned?.[learnedKey(line)] ?? null,
  }));
  const byHand = !saved && reference === undefined;

  const net = checkPay(lines, []);
  const query = {
    currency,
    date,
    // Without a net amount the income is only listed.
    ...(isPositive(net.net) && { net: net.net }),
    ...(saved && { pay: saved.id }),
    ...(props.transaction !== undefined && { transaction: props.transaction }),
  };
  const candidates = useQuery({
    queryKey: ["pay-candidates", query],
    queryFn: () => call(client.GET("/api/v1/pay-details/candidates", { params: { query } })),
    enabled: date !== "",
    placeholderData: keepPreviousData,
  });
  const listed = date === "" ? [] : (candidates.data ?? []);
  const fitting = listed.filter((income) => income.fits);
  // The only income that fits is chosen, until the user chooses something else.
  const chosenIds = draft.chosen ?? (fitting.length === 1 ? [fitting[0]!.id] : []);
  const chosen = listed.filter(({ id }) => chosenIds.includes(id));

  const check = checkPay(lines, chosen);
  const difference = chosen.length > 0 ? differenceOf(check.net, chosen) : "0.00";
  const months = new Set(chosen.map((income) => income.date.slice(0, 7)));
  const problem =
    check.problem ??
    (!isZero(difference)
      ? `The net amount is ${formatMoney(difference.replace("-", ""), currency)} ${
          isNegative(difference) ? "more" : "less"
        } than the chosen income.`
      : months.size > 1
        ? "Choose only income of one month."
        : null);

  const save = useChange(
    (body: PayInput) =>
      saved
        ? call(client.PUT("/api/v1/pay-details/{id}", { params: versionOf(saved), body }))
        : call(client.POST("/api/v1/pay-details", { body })),
    (output) => props.onSaved(output, lines),
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/pay-details/{id}", { params: versionOf(saved!) })),
    () => props.onDeleted?.(),
  );
  const settled = !candidates.isFetching || candidates.isError;
  const ready = problem === null && payer.trim() !== "" && date !== "" && settled;

  const changePayer = (payer: string) => {
    const usual =
      byHand && draft.lines.every((line) => line.amount.trim() === "")
        ? usualLines(payer, payers)
        : null;
    change({ payer, ...(usual && { lines: usual }) });
  };

  return (
    <form
      className="pay"
      onSubmit={(event) => {
        event.preventDefault();
        if (ready && !save.isPending) {
          save.mutate({
            payer,
            period,
            date,
            currency,
            lines: check.lines,
            transactionIds: chosen.map(({ id }) => id),
            ...(reference !== undefined && { reference }),
          });
        }
      }}
    >
      <Field label="Paid by">
        {(control) => (
          <>
            <input
              {...control}
              required
              list={names}
              autoComplete="off"
              value={payer}
              onChange={(event) => changePayer(event.target.value)}
            />
            <datalist id={names}>
              {payers.map(({ payer }) => (
                <option key={payer} value={payer} />
              ))}
            </datalist>
          </>
        )}
      </Field>
      <div className="pair">
        <Field label="Period">
          {(control) => (
            <input
              {...control}
              placeholder="Such as March 2026"
              value={period}
              onChange={(event) => change({ period: event.target.value })}
            />
          )}
        </Field>
        <Field label="Date">
          {(control) => (
            <input
              {...control}
              type="date"
              required
              value={date}
              onChange={(event) => change({ date: event.target.value })}
            />
          )}
        </Field>
        <Field label="Currency">
          {(control) => (
            <select
              {...control}
              value={currency}
              onChange={(event) =>
                change({ currency: event.target.value as Currency, chosen: null })
              }
            >
              {CURRENCIES.map((currency) => (
                <option key={currency}>{currency}</option>
              ))}
            </select>
          )}
        </Field>
      </div>

      <fieldset className="pay-lines">
        <legend>Pay and deductions</legend>
        {lines.map((line, index) => (
          <Line
            key={line.key}
            line={line}
            number={index + 1}
            offered={check.offered?.key === line.key ? check.offered.amount : null}
            onChange={(change) => changeLine(line.key, change)}
            onRemove={() =>
              change({ lines: draft.lines.filter((other) => other.key !== line.key) })
            }
          />
        ))}
        {check.offered?.key === null && (
          <p className="hint">Pay of {formatMoney(check.offered.amount, currency)} is added.</p>
        )}
        <button
          type="button"
          className="quiet split"
          onClick={() =>
            change({
              lines: [
                ...draft.lines,
                {
                  key: Math.max(-1, ...draft.lines.map(({ key }) => key)) + 1,
                  description: "",
                  group: null,
                  amount: "",
                },
              ],
            })
          }
        >
          Add line
        </button>
        {byHand && (
          <p className="hint">
            Enter what you know and choose the income below. An amount that is still missing is
            calculated from it. Other lines without an amount are not saved.
          </p>
        )}
      </fieldset>

      <dl className="pay-sums">
        {(
          [
            ["Gross", check.gross],
            ["Deductions", negated(check.deducted)],
            ["Net", check.net],
          ] as const
        ).map(([name, amount]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd className="money">{formatMoney(amount, currency)}</dd>
          </div>
        ))}
      </dl>

      <fieldset className="arrived">
        <legend>Arrived as</legend>
        <ErrorNote error={candidates.error} />
        {listed.length === 0 && candidates.data && (
          <p className="empty">No income in {currency} near this date without pay details.</p>
        )}
        {listed.map((income) => (
          <label key={income.id} className="arrival">
            <input
              type="checkbox"
              checked={chosenIds.includes(income.id)}
              onChange={(event) => {
                const others = chosen.map(({ id }) => id).filter((id) => id !== income.id);
                change({ chosen: event.target.checked ? [...others, income.id] : others });
              }}
            />
            <span className="date">{formatShortDate(income.date)}</span>
            <span className="name">
              {income.payee ?? nameOf(lists.accounts, income.accountId)}
              {income.fits && <small>Equals the net amount</small>}
            </span>
            <span className="money">{formatMoney(income.amount, income.currency)}</span>
          </label>
        ))}
        {chosen.length === 0 && (
          <p className="hint">
            {fitting.length > 1
              ? "Several fit. Choose the right one, or save now and choose it later."
              : "Without income, it is saved and waits for the money. It does not count until then."}
          </p>
        )}
      </fieldset>

      {problem !== null && (
        <p className="remaining" role="status">
          {problem}
        </p>
      )}
      <ErrorNote error={save.error ?? remove.error} onReload={props.onReload} />
      <div className="actions">
        <button type="submit" className="primary" disabled={!ready || save.isPending}>
          Save
        </button>
        {saved && (
          <ConfirmButton
            label="Delete"
            question="Delete these pay details? The income stays."
            disabled={remove.isPending}
            onConfirm={() => remove.mutate(undefined)}
          />
        )}
      </div>
    </form>
  );
}

function Line(props: {
  line: PayDraftLine;
  number: number;
  /** The amount that is used while the line has none. */
  offered: string | null;
  onChange: (change: Partial<PayDraftLine>) => void;
  onRemove: () => void;
}) {
  const { line, number, onChange } = props;
  // A line of a payslip stays on its side, because its sign would be wrong on the other one.
  const sides = [
    { label: "Gross", groups: line.deduction === true ? [] : EARNED },
    { label: "Deductions", groups: line.deduction === false ? [] : DEDUCTED },
  ].filter(({ groups }) => groups.length > 0);
  const open = line.group === null && line.amount.trim() !== "";
  return (
    <div className="pay-line">
      <input
        className="description"
        aria-label={`Description of line ${number}`}
        placeholder="Description"
        value={line.description}
        onChange={(event) => onChange({ description: event.target.value })}
      />
      <select
        aria-label={`Group of line ${number}`}
        aria-invalid={open}
        value={line.group ?? ""}
        onChange={(event) => onChange({ group: (event.target.value || null) as PayGroup | null })}
      >
        {line.group === null && <option value="">Choose…</option>}
        {sides.map(({ label, groups }) => (
          <optgroup key={label} label={label}>
            {groups.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
      <input
        className="sum-field"
        aria-label={`Amount of line ${number}`}
        inputMode="text"
        autoComplete="off"
        placeholder={props.offered ?? "0.00"}
        value={line.amount}
        onChange={(event) => onChange({ amount: event.target.value })}
      />
      <button
        type="button"
        className="quiet danger"
        aria-label={`Remove line ${number}`}
        onClick={props.onRemove}
      >
        ×
      </button>
    </div>
  );
}
