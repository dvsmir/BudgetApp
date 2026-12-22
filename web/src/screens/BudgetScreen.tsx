import { type ReactNode, useEffect, useRef, useState } from "react";
import { Link, Navigate, useSearchParams } from "react-router";
import {
  type Amounts,
  call,
  type Category,
  client,
  type Currency,
  type CurrencyBudget,
  type MoveInput,
} from "../api";
import { byGroup, type Lists, useBudget, useChange, useFreshCopy, useLists } from "../data";
import { currentMonth, daysOf, formatMonth, shiftMonth } from "../dates";
import { formatMoney, isNegative, isPositive, isZero, parseAmount } from "../money";
import { ExpenseOptions } from "../pickers";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading, Money, useWide } from "../ui";

const HIDE_UNUSED = "hideUnused";
const NOTHING: Amounts = {
  before: "0.00",
  assigned: "0.00",
  spending: "0.00",
  moved: "0.00",
  activity: "0.00",
  available: "0.00",
};

/** Month and currency are part of the address, so going back returns to the same budget. */
const address = (month: string, currency?: string | null) =>
  `/budget?month=${month}${currency ? `&currency=${currency}` : ""}`;

export function BudgetScreen() {
  const [search] = useSearchParams();
  const month = search.get("month") ?? currentMonth();
  const chosen = search.get("currency");
  const { lists, error } = useLists();
  const budget = useBudget(month);
  if (!lists || !budget.data) {
    return <Loading error={error ?? budget.error} />;
  }
  if (lists.accounts.length === 0) {
    return (
      <>
        <h1>Budget</h1>
        <p className="empty">
          Start by <Link to="/accounts/new">adding an account</Link>. Then you can give its money a
          job.
        </p>
      </>
    );
  }
  const { firstMonth, currencies } = budget.data;
  if (!firstMonth) {
    return (
      <>
        <h1>Budget</h1>
        <p>
          Give every amount you have a job before you spend it. Choose the month to start with. All
          the money you have is then ready to assign. Expenses before that month do not count
          against your categories.
        </p>
        <FirstMonth first={null} />
      </>
    );
  }
  if (month < firstMonth) {
    return <Navigate to={address(firstMonth, chosen)} replace />;
  }
  const current = currencies.find(({ currency }) => currency === chosen) ?? currencies[0];
  return (
    <>
      <div className="months">
        {month > firstMonth ? (
          <Link
            to={address(shiftMonth(month, -1), chosen)}
            className="button"
            aria-label="Previous month"
          >
            ‹
          </Link>
        ) : (
          <span />
        )}
        <h1>
          <span className="unseen">Budget of</span>{" "}
          {formatMonth(month)}
        </h1>
        <Link to={address(shiftMonth(month, 1), chosen)} className="button" aria-label="Next month">
          ›
        </Link>
      </div>
      {current ? (
        <>
          {currencies.length > 1 && (
            <div className="currencies" role="group" aria-label="Currency">
              {currencies.map((budget) => (
                <Link
                  key={budget.currency}
                  to={address(month, budget.currency)}
                  aria-current={budget === current ? "true" : undefined}
                >
                  <span>{budget.currency}</span>
                  <Money amount={budget.readyToAssign} currency={budget.currency} />
                  {isNegative(budget.readyToAssign) && <span className="alarm">Too much assigned</span>}
                </Link>
              ))}
            </div>
          )}
          <MonthBudget
            key={`${month} ${current.currency}`}
            lists={lists}
            month={month}
            budget={current}
          />
        </>
      ) : (
        <p className="empty">
          To have money to assign, <Link to="/accounts/new">add an on-budget account</Link>.
        </p>
      )}
      <details>
        <summary>Budget start: {formatMonth(firstMonth)}</summary>
        <p className="hint">
          If you start earlier, expenses since that month count against their categories. You can
          change it back as long as no money is assigned in the earlier months.
        </p>
        <FirstMonth key={firstMonth} first={firstMonth} />
      </details>
    </>
  );
}

function FirstMonth({ first }: { first: string | null }) {
  const [month, setMonth] = useState(first ?? currentMonth());
  const [, reload] = useFreshCopy();
  const save = useChange(() =>
    call(client.PUT("/api/v1/budget/first-month", { body: { month, expected: first } })),
  );
  // Three years back and one year ahead.
  const months = Array.from({ length: 49 }, (_, index) => shiftMonth(currentMonth(), 12 - index));
  if (first && !months.includes(first)) {
    months.push(first);
  }
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        save.mutate(undefined);
      }}
    >
      <Field label="First month">
        {(control) => (
          <span className="with-button">
            <select {...control} value={month} onChange={(event) => setMonth(event.target.value)}>
              {months.map((month) => (
                <option key={month} value={month}>
                  {formatMonth(month)}
                </option>
              ))}
            </select>
            <button type="submit" className="primary" disabled={month === first || save.isPending}>
              {first ? "Change" : "Start"}
            </button>
          </span>
        )}
      </Field>
      <ErrorNote error={save.error} onReload={reload} />
    </form>
  );
}

/** The category that is open: below its row on a narrow screen, beside the table on a wide one. */
interface Open {
  id: number;
  form: "assign" | "move";
}

function MonthBudget(props: { lists: Lists; month: string; budget: CurrencyBudget }) {
  const { lists, month, budget } = props;
  const { currency } = budget;
  const [hiding, setHiding] = useState(() => localStorage.getItem(HIDE_UNUSED) === "yes");
  const [open, setOpen] = useState<Open | null>(null);
  const wide = useWide();
  const before = shiftMonth(month, -1);
  const amounts = new Map(budget.categories.map((found) => [found.categoryId, found]));
  const copy = useChange(() =>
    call(
      client.POST("/api/v1/budget/copies", {
        body: { month, currency, expected: budget.copyable },
      }),
    ),
  );
  const [, reload] = useFreshCopy();

  const listed = ({ id, archived }: Category) => amounts.has(id) || (!archived && !hiding);
  const parts = byGroup(lists)
    .map(({ group, members }) => ({ group, members: members.filter(listed) }))
    .filter(({ members }) => members.length > 0);
  const total = (groupId: number | null) =>
    budget.groups.find((group) => (group.groupId ?? null) === groupId) ?? NOTHING;
  const beside = wide && lists.categories.find((category) => category.id === open?.id);

  const table = (
    <>
      <Summary budget={budget} />
      <div className="budget">
        {parts.length > 0 && (
          <div className="cells titles" aria-hidden="true">
            <span />
            <span className="others">
              <span>From {formatMonth(before, "name")}</span>
              <span>Assigned</span>
              <span>Activity</span>
            </span>
            <span>Available</span>
          </div>
        )}
        {parts.map(({ group, members }) => (
          <section
            key={group?.id ?? 0}
            aria-label={group?.name ?? (lists.groups.length > 0 ? "Without a group" : "Categories")}
          >
            <div className="cells total">
              <h2 className={group ? "own" : undefined}>
                {group?.name ?? (lists.groups.length > 0 ? "Without a group" : "Categories")}
              </h2>
              <Others amounts={total(group?.id ?? null)} currency={currency} before={before} />
              <span className="available">
                <Money amount={total(group?.id ?? null).available} currency={currency} />
              </span>
            </div>
            <ul className="rows">
              {members.map((category) => (
                <CategoryRow
                  key={category.id}
                  category={category}
                  amounts={amounts.get(category.id)}
                  currency={currency}
                  month={month}
                  wide={wide}
                  open={open?.id === category.id ? open.form : null}
                  onOpen={(form) => setOpen(form && { id: category.id, form })}
                  moveForm={(close) => (
                    <MoveForm
                      lists={lists}
                      month={month}
                      budget={budget}
                      category={category}
                      onClose={close}
                    />
                  )}
                />
              ))}
            </ul>
          </section>
        ))}
        {parts.length === 0 && (
          <p className="empty">
            {hiding && lists.categories.some(({ type, archived }) => type === "expense" && !archived) ? (
              `No category is used in ${currency} yet.`
            ) : (
              <>
                To assign money, <Link to="/settings#categories">add expense categories</Link>.
              </>
            )}
          </p>
        )}
      </div>
      <div className="budget-actions">
        {isPositive(budget.copyable) && (
          <ConfirmButton
            harmless
            label={`Copy ${formatMonth(before, "name")}`}
            question={`Assign ${formatMoney(budget.copyable, currency)} as in ${formatMonth(before, "name")}? Amounts that are already assigned stay.`}
            disabled={copy.isPending}
            onConfirm={() => copy.mutate(undefined)}
          />
        )}
        <label className="check">
          <input
            type="checkbox"
            checked={hiding}
            onChange={(event) => {
              setHiding(event.target.checked);
              localStorage.setItem(HIDE_UNUSED, event.target.checked ? "yes" : "no");
            }}
          />
          Hide unused categories
        </label>
      </div>
      <ErrorNote error={copy.error} onReload={reload} />
    </>
  );
  return (
    <div className="beside">
      <div className="list stack">{table}</div>
      {beside && (
        <CategoryPanel
          key={beside.id}
          lists={lists}
          month={month}
          budget={budget}
          category={beside}
          onClose={() => {
            setOpen(null);
            document.getElementById(nameId(beside))?.focus();
          }}
        />
      )}
    </div>
  );
}

const nameId = (category: Category) => `category-${category.id}`;

/** The address of everything that changed a category in a month. */
const entriesOf = (category: Category, currency: Currency, month: string) =>
  `/transactions?${new URLSearchParams({
    category: String(category.id),
    currency,
    ...daysOf(month),
  })}`;

/** A category beside the table: what its money is made of, and moving it. */
function CategoryPanel(props: {
  lists: Lists;
  month: string;
  budget: CurrencyBudget;
  category: Category;
  onClose: () => void;
}) {
  const { month, budget, category, onClose } = props;
  const { currency } = budget;
  const amounts = budget.categories.find((found) => found.categoryId === category.id) ?? NOTHING;
  const [first] = useState(amounts.available);
  const overspent = isNegative(amounts.available);
  useEffect(() => {
    // Moving money starts the form again, and then the keyboard has no place.
    if (document.activeElement === document.body) {
      document.getElementById(nameId(category))?.focus();
    }
  }, [amounts.available]);
  const part = (label: string, amount: string) => (
    <div>
      <dt>{label}</dt>
      <dd>
        <Money amount={amount} currency={currency} />
      </dd>
    </div>
  );
  return (
    <section className="side" aria-label={category.name}>
      <div className="title">
        <h2 className="own">{category.name}</h2>
        <button type="button" className="quiet" onClick={onClose}>
          Close
        </button>
      </div>
      <p className={overspent ? "left-over alarm" : "left-over"}>
        <Money amount={amounts.available} currency={currency} />
        {overspent ? "Overspent" : "Available"}
      </p>
      <dl className="parts">
        {part(`From ${formatMonth(shiftMonth(month, -1), "name")}`, amounts.before)}
        {part("Assigned", amounts.assigned)}
        {part("Spending", amounts.spending)}
        {!isZero(amounts.moved) && part("Moved by transfers", amounts.moved)}
      </dl>
      <Link to={entriesOf(category, currency, month)}>Show its transactions</Link>
      {!category.archived && (
        <MoveForm
          // The suggested amount and direction depend on what is available now.
          key={amounts.available}
          {...props}
          autoFocus={amounts.available === first}
          staysOpen
        />
      )}
    </section>
  );
}

function Summary({ budget }: { budget: CurrencyBudget }) {
  const { currency, readyToAssign, overspent, assignedLater } = budget;
  const line = (label: string, amount: string, alarm: boolean) => (
    <div className={alarm ? "alarm" : undefined}>
      <dt>{label}</dt>
      <dd>
        <Money amount={amount} currency={currency} />
      </dd>
    </div>
  );
  const tooMuch = isNegative(readyToAssign);
  return (
    <div>
      <dl className="summary">
        {line("Ready to assign", readyToAssign, tooMuch)}
        {isPositive(overspent) && line("Overspent", overspent, true)}
        {!isZero(assignedLater) && line("Assigned in later months", assignedLater, false)}
      </dl>
      {tooMuch && (
        <p className="alarm">
          {formatMoney(readyToAssign.slice(1), currency)} too much is assigned. Take it back from a
          category.
        </p>
      )}
    </div>
  );
}

/** The amounts between the name and what is available. The labels are for narrow screens. */
function Others(props: {
  amounts: Amounts;
  currency: Currency;
  before: string;
  assigned?: ReactNode;
  activity?: ReactNode;
}) {
  const { amounts, currency } = props;
  return (
    <span className="others">
      <span className={isZero(amounts.before) ? "zero" : undefined}>
        <span className="label">from {formatMonth(props.before, "name")} </span>
        <Money amount={amounts.before} currency={currency} />
      </span>
      <span>
        {props.assigned ?? (
          <>
            <span className="label">assigned </span>
            <Money amount={amounts.assigned} currency={currency} />
          </>
        )}
      </span>
      <span>
        {props.activity ?? (
          <>
            <span className="label">activity </span>
            <Money amount={amounts.activity} currency={currency} />
          </>
        )}
        {!isZero(amounts.moved) && (
          <small>
            {" "}
            moved <Money amount={amounts.moved} currency={currency} />
          </small>
        )}
      </span>
    </span>
  );
}

function CategoryRow(props: {
  category: Category;
  /** Missing when the category was never used in this currency. */
  amounts: Amounts | undefined;
  currency: Currency;
  month: string;
  wide: boolean;
  open: Open["form"] | null;
  onOpen: (form: Open["form"] | null) => void;
  moveForm: (onClose: () => void) => ReactNode;
}) {
  const { category, currency, month, wide, open, onOpen } = props;
  const { name, archived } = category;
  const amounts = props.amounts ?? NOTHING;
  const overspent = isNegative(amounts.available);
  const buttonId = (form: Open["form"]) => `${form}-${category.id}`;
  const close = () => {
    onOpen(null);
    // Puts the keyboard back where it was.
    if (open) {
      document.getElementById(buttonId(open))?.focus();
    }
  };
  const money = (amount: string) => formatMoney(amount, currency);
  return (
    <li className={open ? "open" : undefined}>
      <div className="cells">
        <span className="name">
          {wide ? (
            <button
              type="button"
              id={nameId(category)}
              className="bare"
              aria-expanded={open !== null}
              onClick={() => onOpen(open ? null : "move")}
            >
              {name}
            </button>
          ) : (
            name
          )}
          {archived && " (archived)"}
        </span>
        <Others
          amounts={amounts}
          currency={currency}
          before={shiftMonth(month, -1)}
          assigned={
            !archived &&
            (wide ? (
              <AssignedField
                category={category}
                currency={currency}
                month={month}
                assigned={amounts.assigned}
              />
            ) : (
              <button
                type="button"
                id={buttonId("assign")}
                className="amount"
                aria-expanded={open === "assign"}
                aria-label={`Assigned to ${name}: ${money(amounts.assigned)}`}
                onClick={() => onOpen(open === "assign" ? null : "assign")}
              >
                <span className="label">assigned </span>
                <Money amount={amounts.assigned} currency={currency} />
              </button>
            ))
          }
          activity={
            props.amounts && (
              <Link
                to={entriesOf(category, currency, month)}
                className="amount"
                aria-label={`Activity of ${name}: ${money(amounts.activity)}`}
              >
                <span className="label">activity </span>
                <Money amount={amounts.activity} currency={currency} />
              </Link>
            )
          }
        />
        <span className="available">
          {archived ? (
            <Money amount={amounts.available} currency={currency} />
          ) : (
            <button
              type="button"
              id={buttonId("move")}
              className={overspent ? "amount alarm" : "amount"}
              aria-expanded={open === "move"}
              aria-label={`Available in ${name}: ${money(amounts.available)}. Move money`}
              onClick={() => onOpen(open === "move" ? null : "move")}
            >
              <Money amount={amounts.available} currency={currency} />
            </button>
          )}
        </span>
        {overspent && (
          <span className="overspent">
            <span className="alarm">Overspent</span>
            {!archived && open !== "move" && (
              <button type="button" aria-label={`Cover ${name}`} onClick={() => onOpen("move")}>
                Cover
              </button>
            )}
          </span>
        )}
      </div>
      {!wide && open === "assign" && (
        <AssignForm
          category={category}
          currency={currency}
          month={month}
          assigned={amounts.assigned}
          onClose={close}
        />
      )}
      {!wide && open === "move" && props.moveForm(close)}
    </li>
  );
}

const saveAssigned = (category: Category, currency: Currency, month: string) =>
  ({ amount, expected }: { amount: string; expected: string }) =>
    call(
      client.PUT("/api/v1/budget/assignments", {
        body: { categoryId: category.id, currency, month, amount, expected },
      }),
    );

/**
 * An assigned amount that is typed in the table. Enter or leaving the field saves it, and Escape
 * brings the saved amount back.
 */
function AssignedField(props: {
  category: Category;
  currency: Currency;
  month: string;
  assigned: string;
}) {
  const { category, currency, month, assigned } = props;
  const field = useRef<HTMLInputElement>(null);
  // What is being typed, and the amount that was visible before.
  const [typed, setTyped] = useState<{ text: string; expected: string } | null>(null);
  const [wrong, setWrong] = useState(false);
  const [, reload] = useFreshCopy();
  const save = useChange(saveAssigned(category, currency, month));
  const focused = () => document.activeElement === field.current;
  /** Shows the saved amount, ready for typing while the keyboard is in the field. */
  const show = (saved: string) => {
    setTyped(focused() ? { text: isZero(saved) ? "" : saved, expected: saved } : null);
    setWrong(false);
    save.reset();
  };
  const editing = typed !== null;
  useEffect(() => {
    if (editing && focused()) {
      field.current?.select();
    }
  }, [editing]);

  const amount = typed?.text.trim() ? parseAmount(typed.text, true) : "0.00";
  const submit = () => {
    if (!typed || save.isPending) {
      return;
    }
    if (amount === null) {
      setWrong(true);
    } else if (amount === typed.expected) {
      show(assigned);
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
        aria-label={`Assign to ${category.name} in ${formatMonth(month)}`}
        aria-invalid={wrong || undefined}
        placeholder={formatMoney("0.00", currency)}
        readOnly={save.isPending}
        value={typed?.text ?? (isZero(assigned) ? "" : formatMoney(assigned, currency))}
        onFocus={() => typed ?? show(assigned)}
        onChange={(event) => {
          const text = event.target.value;
          setWrong(false);
          setTyped((typed) => ({ text, expected: typed?.expected ?? assigned }));
        }}
        onBlur={submit}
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
            show(assigned);
          }
        }}
      />
      {wrong && (
        <span className="alarm" role="alert">
          Enter an amount such as 12.50.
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

function AssignForm(props: {
  category: Category;
  currency: Currency;
  month: string;
  assigned: string;
  onClose: () => void;
}) {
  const { category, currency, month } = props;
  // What the user saw, also when a newer amount is loaded in the background.
  const [expected] = useState(props.assigned);
  const [text, setText] = useState(isZero(expected) ? "" : expected);
  const amount = text.trim() === "" ? "0.00" : parseAmount(text, true);
  const [, reload] = useFreshCopy();
  const save = useChange(saveAssigned(category, currency, month), props.onClose);
  return (
    <FormInside
      label="Assign money"
      onClose={props.onClose}
      onSubmit={() => amount !== null && !save.isPending && save.mutate({ amount, expected })}
    >
      <AmountField
        label={`Assign to ${category.name} in ${formatMonth(month)}`}
        value={text}
        onChange={setText}
        parsed={text.trim() === "" ? null : amount}
        currency={currency}
        autoFocus
      />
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

const READY = "ready";

/** Moves money out of a category, or into it when it has none. */
function MoveForm(props: {
  lists: Lists;
  month: string;
  budget: CurrencyBudget;
  category: Category;
  onClose: () => void;
  /** Whether the form can be used again after moving. */
  staysOpen?: boolean;
  autoFocus?: boolean;
}) {
  const { lists, month, budget, category, staysOpen, autoFocus = true } = props;
  const { currency } = budget;
  const availableIn = (id: number) =>
    budget.categories.find(({ categoryId }) => categoryId === id)?.available ?? "0.00";
  const [own] = useState(availableIn(category.id));
  const [from, setFrom] = useState(isPositive(own) ? String(category.id) : "");
  const [to, setTo] = useState(isPositive(own) ? "" : String(category.id));
  const [text, setText] = useState(isNegative(own) ? own.slice(1) : "");
  const amount = parseAmount(text);
  const [, reload] = useFreshCopy();
  const move = useChange(
    (body: MoveInput) => call(client.POST("/api/v1/budget/moves", { body })),
    staysOpen ? undefined : props.onClose,
  );
  const ready = from !== "" && to !== "" && isPositive(amount) && !move.isPending;
  const id = (place: string) => (place === READY ? null : Number(place));
  const choice = (
    label: string,
    value: string,
    onChange: (place: string) => void,
    other: string,
    include: (category: Category) => boolean,
  ) => (
    <Field label={label}>
      {(control) => (
        <select
          {...control}
          value={value}
          autoFocus={autoFocus && value === ""}
          onChange={(event) => onChange(event.target.value)}
        >
          <option value="">Choose…</option>
          {other !== READY && (
            <option value={READY}>
              Ready to Assign: {formatMoney(budget.readyToAssign, currency)}
            </option>
          )}
          <ExpenseOptions
            lists={lists}
            include={(category) =>
              !category.archived && String(category.id) !== other && include(category)
            }
            text={({ id, name }) => `${name}: ${formatMoney(availableIn(id), currency)}`}
          />
        </select>
      )}
    </Field>
  );
  return (
    <FormInside
      label="Move money"
      onClose={props.onClose}
      onSubmit={() => ready && move.mutate({ month, currency, from: id(from), to: id(to), amount })}
    >
      <div className="pair">
        {choice(
          "Move from",
          from,
          setFrom,
          to,
          ({ id }) => isPositive(availableIn(id)) || String(id) === from,
        )}
        {choice("Move to", to, setTo, from, () => true)}
      </div>
      <AmountField
        label="Amount to move"
        value={text}
        onChange={setText}
        parsed={amount}
        currency={currency}
      />
      <ErrorNote error={move.error} onReload={reload} />
      <FormButtons label="Move" ready={ready} onCancel={props.onClose} />
    </FormInside>
  );
}

/** A form that opens below a category. All of it comes into view, and Escape closes it. */
function FormInside(props: {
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

function FormButtons(props: { label: string; ready: boolean; onCancel: () => void }) {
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
