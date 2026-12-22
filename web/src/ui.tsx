import { type ReactNode, useEffect, useId, useRef, useState, useSyncExternalStore } from "react";
import { ApiError, type Currency } from "./api";
import { formatMoney, isNegative } from "./money";

const WIDE = "(min-width: 64rem)";

/** Whether the screen has room for a list and a form. The same width is used in styles.css. */
export function useWide(): boolean {
  return useSyncExternalStore(
    (onChange) => {
      const query = window.matchMedia?.(WIDE);
      query?.addEventListener("change", onChange);
      return () => query?.removeEventListener("change", onChange);
    },
    () => window.matchMedia?.(WIDE).matches ?? false,
  );
}

/** A label with one control. The control gets the id and the description of its error. */
export function Field(props: {
  label: string;
  hint?: ReactNode;
  children: (control: { id: string; "aria-describedby"?: string }) => ReactNode;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  return (
    <div className="field">
      <label htmlFor={id}>{props.label}</label>
      {props.children(props.hint ? { id, "aria-describedby": hintId } : { id })}
      {props.hint && (
        <p className="hint" id={hintId}>
          {props.hint}
        </p>
      )}
    </div>
  );
}

export function AmountField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  currency?: Currency;
  /** The entered amount as the API expects it, or null when it cannot be read. */
  parsed: string | null;
  large?: boolean;
  autoFocus?: boolean;
  hint?: ReactNode;
}) {
  const wrong = props.value.trim() !== "" && props.parsed === null;
  return (
    <Field
      label={props.label}
      hint={wrong ? "Enter an amount such as 12.50 or 12,50." : props.hint}
    >
      {(control) => (
        <span className={props.large ? "amount-input large" : "amount-input"}>
          <input
            {...control}
            type="text"
            inputMode="decimal"
            autoComplete="off"
            placeholder="0.00"
            autoFocus={props.autoFocus}
            aria-invalid={wrong}
            value={props.value}
            onChange={(event) => props.onChange(event.target.value)}
          />
          {props.currency && <span className="unit">{props.currency}</span>}
        </span>
      )}
    </Field>
  );
}

export function Money(props: { amount: string; currency: Currency; signed?: boolean }) {
  const plus = props.signed && !isNegative(props.amount) ? "+" : "";
  return (
    <span className="money">
      {plus}
      {formatMoney(props.amount, props.currency)}
    </span>
  );
}

/** Explains an error. An outdated copy can be loaded again, which drops what was typed. */
export function ErrorNote(props: { error: Error | null; onReload?: () => void }) {
  if (!props.error) {
    return null;
  }
  const outdated = props.error instanceof ApiError && props.error.code === "version_conflict";
  return (
    <div className="error" role="alert">
      <p>{props.error.message}</p>
      {outdated && props.onReload && (
        <button type="button" onClick={props.onReload}>
          Reload
        </button>
      )}
    </div>
  );
}

/** A section of the Settings page. Its heading can get the focus when an address leads to it. */
export function Section(props: {
  id: string;
  title: string;
  className?: string;
  /** A link or a button beside the title. */
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section id={props.id} aria-label={props.title} className={props.className}>
      <div className="title">
        <h2 tabIndex={-1}>{props.title}</h2>
        {props.action}
      </div>
      {props.children}
    </section>
  );
}

/** Asks once more before something is deleted, or before another large change. */
export function ConfirmButton(props: {
  label: string;
  /** For screen readers, where several buttons have the same label. */
  name?: string;
  question: string;
  onConfirm: () => void;
  disabled?: boolean;
  /** For a change that deletes nothing. */
  harmless?: boolean;
}) {
  const tone = props.harmless ? "" : "danger";
  const [asking, setAsking] = useState(false);
  if (!asking) {
    return (
      <button
        type="button"
        className={`quiet ${tone}`}
        aria-label={props.name}
        disabled={props.disabled}
        onClick={() => setAsking(true)}
      >
        {props.label}
      </button>
    );
  }
  return (
    <span className="confirm" role="group" aria-label={props.question}>
      <span>{props.question}</span>
      <button
        type="button"
        className={tone}
        aria-label={props.name}
        disabled={props.disabled}
        onClick={() => {
          setAsking(false);
          props.onConfirm();
        }}
      >
        {props.label}
      </button>
      <button type="button" className="quiet" onClick={() => setAsking(false)}>
        Cancel
      </button>
    </span>
  );
}

export function Loading(props: { error: Error | null }) {
  return props.error ? <ErrorNote error={props.error} /> : <p className="loading">Loading…</p>;
}

/** Loads the next part when it comes into view. The button is for keyboards. */
export function LoadMore(props: { busy: boolean; error: Error | null; onLoad: () => void }) {
  const button = useRef<HTMLButtonElement>(null);
  const load = useRef(props.onLoad);
  useEffect(() => {
    load.current = props.onLoad;
  });
  useEffect(() => {
    if (props.busy || props.error || !("IntersectionObserver" in window)) {
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => entry?.isIntersecting && load.current(),
      { rootMargin: "400px" },
    );
    observer.observe(button.current!);
    return () => observer.disconnect();
  }, [props.busy, props.error]);
  return (
    <>
      <ErrorNote error={props.error} />
      <button
        ref={button}
        type="button"
        className="load-more"
        disabled={props.busy}
        onClick={props.onLoad}
      >
        {props.busy ? "Loading…" : "Load more"}
      </button>
    </>
  );
}

/** Saves a text as a CSV file in the browser's downloads. */
export function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}
