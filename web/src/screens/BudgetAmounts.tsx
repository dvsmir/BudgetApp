import { type ReactNode, useEffect, useRef, useState } from "react";
import type { Currency } from "../api";
import { useChange, useFreshCopy } from "../data";
import { formatMoney, isZero, parseAmount } from "../money";
import { AmountField, ErrorNote } from "../ui";

/** An amount of a month that a user sets: what a category gets, or what is planned. */
export interface Target {
  /** The name of its field, such as "Assign to Groceries in December 2026". */
  label: string;
  currency: Currency;
  amount: string;
  /** What it usually is in a month. */
  average: string | undefined;
  /** Whether the amount can be below zero. */
  negative: boolean;
  save: (change: { amount: string; expected: string }) => Promise<unknown>;
}

/**
 * An amount that is typed in the table. Enter or leaving the field saves it, and Escape brings
 * the saved amount back. While it is typed, the average can be put into the field.
 */
export function TableAmount({ target }: { target: Target }) {
  const { label, currency, amount: saved, average, negative } = target;
  const field = useRef<HTMLInputElement>(null);
  const hint = useRef<HTMLButtonElement>(null);
  // What is being typed, and the amount that was visible before.
  const [typed, setTyped] = useState<{ text: string; expected: string } | null>(null);
  const [wrong, setWrong] = useState(false);
  const [, reload] = useFreshCopy();
  const save = useChange(target.save);
  const focused = () => document.activeElement === field.current;
  /** Shows the saved amount, ready for typing while the keyboard is in the field. */
  const show = (now: string) => {
    setTyped(focused() ? { text: isZero(now) ? "" : now, expected: now } : null);
    setWrong(false);
    save.reset();
  };
  const editing = typed !== null;
  useEffect(() => {
    if (editing && focused()) {
      field.current?.select();
    }
  }, [editing]);

  const amount = typed?.text.trim() ? parseAmount(typed.text, negative) : "0.00";
  const submit = () => {
    if (!typed || save.isPending) {
      return;
    }
    if (amount === null) {
      setWrong(true);
    } else if (amount === typed.expected) {
      show(saved);
    } else {
      // The typed amount stays until the new data is there.
      save.mutate({ amount, expected: typed.expected }, { onSuccess: () => show(amount) });
    }
  };
  return (
    <>
      <input
        ref={field}
        className="assigned"
        type="text"
        inputMode="decimal"
        autoComplete="off"
        aria-label={label}
        aria-invalid={wrong || undefined}
        placeholder={formatMoney("0.00", currency)}
        readOnly={save.isPending}
        value={typed?.text ?? (isZero(saved) ? "" : formatMoney(saved, currency))}
        onFocus={() => typed ?? show(saved)}
        onChange={(event) => {
          const text = event.target.value;
          setWrong(false);
          setTyped((typed) => ({ text, expected: typed?.expected ?? saved }));
        }}
        onBlur={(event) => {
          // The average belongs to the field, so going to it saves nothing yet.
          if (!hint.current || event.relatedTarget !== hint.current) {
            submit();
          }
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            const fields = [...document.querySelectorAll<HTMLInputElement>("input.assigned")];
            const next = fields[fields.indexOf(event.currentTarget) + 1];
            // Leaving the field saves it. An amount that is not clear keeps the keyboard here.
            if (amount === null) {
              submit();
            } else if (next) {
              next.focus();
            } else {
              event.currentTarget.blur();
            }
          } else if (event.key === "Escape") {
            show(saved);
          }
        }}
      />
      {editing && average && (
        <button
          type="button"
          ref={hint}
          className="average"
          // The keyboard stays in the field, which would otherwise be saved.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            setWrong(false);
            setTyped({ text: average, expected: typed.expected });
            field.current?.focus();
          }}
          onBlur={(event) => event.relatedTarget !== field.current && submit()}
        >
          Average {formatMoney(average, currency)}
        </button>
      )}
      {wrong && (
        <span className="alarm" role="alert">
          {negative || !typed?.text.trim().startsWith("-")
            ? "Enter an amount such as 12.50."
            : "Enter an amount that is not below zero."}
        </span>
      )}
      <ErrorNote
        error={save.error}
        onReload={() => {
          setTyped(null);
          save.reset();
          void reload();
        }}
      />
    </>
  );
}

/** The same below its row, for a phone. */
export function AmountForm(props: { name: string; target: Target; onClose: () => void }) {
  const { label, currency, average, negative } = props.target;
  // What the user saw, also when a newer amount is loaded in the background.
  const [expected] = useState(props.target.amount);
  const [text, setText] = useState(isZero(expected) ? "" : expected);
  const amount = text.trim() === "" ? "0.00" : parseAmount(text, negative);
  const [, reload] = useFreshCopy();
  const save = useChange(props.target.save, props.onClose);
  return (
    <FormInside
      label={props.name}
      onClose={props.onClose}
      onSubmit={() => amount !== null && !save.isPending && save.mutate({ amount, expected })}
    >
      <AmountField
        label={label}
        value={text}
        onChange={setText}
        parsed={text.trim() === "" ? null : amount}
        currency={currency}
        autoFocus
      />
      {average && (
        <button type="button" className="average" onClick={() => setText(average)}>
          Average {formatMoney(average, currency)}
        </button>
      )}
      <ErrorNote
        error={save.error}
        onReload={() => {
          props.onClose();
          void reload();
        }}
      />
      <FormButtons label="Save" ready={amount !== null && !save.isPending} onCancel={props.onClose} />
    </FormInside>
  );
}

/** A form that opens below a category. All of it comes into view, and Escape closes it. */
export function FormInside(props: {
  label: string;
  onClose: () => void;
  onSubmit: () => void;
  children: ReactNode;
}) {
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    // Returns a promise in new browsers, which must not become the result of the effect.
    void form.current?.scrollIntoView?.({ block: "nearest" });
  }, []);
  return (
    <form
      ref={form}
      className="inside"
      aria-label={props.label}
      onKeyDown={(event) => event.key === "Escape" && props.onClose()}
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit();
      }}
    >
      {props.children}
    </form>
  );
}

export function FormButtons(props: { label: string; ready: boolean; onCancel: () => void }) {
  return (
    <div className="actions">
      <button type="submit" className="primary" disabled={!props.ready}>
        {props.label}
      </button>
      <button type="button" className="quiet" onClick={props.onCancel}>
        Cancel
      </button>
    </div>
  );
}
