import { type ReactNode, useEffect, useState } from "react";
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
import { AmountForm, FormButtons, FormInside, TableAmount, type Target } from "./BudgetAmounts";
import { PlanSection } from "./BudgetPlans";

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

/** What is open: below its row on a narrow screen. A category is beside the table on a wide one. */
interface Open {
  id: number;
  form: "assign" | "move" | "income" | "savings";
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
  const copied = [
    ["Assign", budget.copyable.assigned] as const,
    ["plan income of", budget.copyable.income] as const,
    ["plan savings of", budget.copyable.savings] as const,
  ]
    .filter(([, amount]) => isPositive(amount))
    .map(([what, amount]) => `${what} ${formatMoney(amount, currency)}`);

  const listed = ({ id, archived }: Category) => amounts.has(id) || (!archived && !hiding);
  const parts = byGroup(lists)
    .map(({ group, members }) => ({ group, members: members.filter(listed) }))
    .filter(({ members }) => members.length > 0);
  const total = (groupId: number | null) =>
    budget.groups.find((group) => (group.groupId ?? null) === groupId) ?? NOTHING;
  const beside =
    wide && open?.form === "move" && lists.categories.find((category) => category.id === open.id);
  const averages = new Map(budget.averages.map((found) => [found.categoryId, found.average]));
  const plan = (kind: "income" | "savings") => (
    <PlanSection
      kind={kind}
      lists={lists}
      month={month}
      budget={budget}
      hiding={hiding}
      wide={wide}
      open={open?.form === kind ? open.id : null}
      onOpen={(id) => setOpen(id === null ? null : { id, form: kind })}
    />
  );

  const table = (
    <>
      <Summary budget={budget} month={month} />
      <div className="budget">
        {plan("income")}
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
                  average={averages.get(category.id)}
                  wide={wide}
                  open={
                    open?.id === category.id && (open.form === "assign" || open.form === "move")
                      ? open.form
                      : null
                  }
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
        {plan("savings")}
      </div>
      <div className="budget-actions">
        {copied.length > 0 && (
          <ConfirmButton
            harmless
            label={`Copy ${formatMonth(before, "name")}`}
            question={`${sentence(copied)} as in ${formatMonth(before, "name")}? Amounts that are already there stay.`}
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
          Hide unused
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

/** "Assign €1, plan income of €2 and plan savings of €3". */
function sentence(parts: string[]) {
  const all = [parts.slice(0, -1).join(", "), parts.at(-1)].filter(Boolean).join(" and ");
  return all.charAt(0).toUpperCase() + all.slice(1);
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

function Summary({ budget, month }: { budget: CurrencyBudget; month: string }) {
  const { currency, readyToAssign, leftToAssign, waiting, overspent, assignedLater } = budget;
  // Only plans make a difference. Without them, there is one amount as ever.
  const planned = leftToAssign !== readyToAssign;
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
        {planned && line(`Left to assign in ${formatMonth(month, "name")}`, leftToAssign, false)}
        {line(planned ? "Ready to assign now" : "Ready to assign", readyToAssign, tooMuch)}
        {isPositive(waiting) && line("Waiting for planned income", waiting, false)}
        {isPositive(overspent) && line("Overspent", overspent, true)}
        {!isZero(assignedLater) && line("Assigned in later months", assignedLater, false)}
      </dl>
      {tooMuch && (
        <p className="alarm">
          {formatMoney(readyToAssign.slice(1), currency)} too much is assigned. Take it back from a
          category{isPositive(budget.savings.open) && " or plan less savings"}.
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
  average: string | undefined;
  wide: boolean;
  open: "assign" | "move" | null;
  onOpen: (form: "assign" | "move" | null) => void;
  moveForm: (onClose: () => void) => ReactNode;
}) {
  const { category, currency, month, wide, open, onOpen } = props;
  const { name, archived } = category;
  const amounts = props.amounts ?? NOTHING;
  const overspent = isNegative(amounts.available);
  const buttonId = (form: "assign" | "move") => `${form}-${category.id}`;
  const close = () => {
    onOpen(null);
    // Puts the keyboard back where it was.
    if (open) {
      document.getElementById(buttonId(open))?.focus();
    }
  };
  const money = (amount: string) => formatMoney(amount, currency);
  const target: Target = {
    label: `Assign to ${name} in ${formatMonth(month)}`,
    currency,
    amount: amounts.assigned,
    average: props.average,
    negative: true,
    save: saveAssigned(category, currency, month),
  };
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
              <TableAmount target={target} />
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
        <AmountForm name="Assign money" target={target} onClose={close} />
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
              {/* Planned income of the month can be moved too. */}
              {budget.leftToAssign === budget.readyToAssign ? "Ready to Assign" : "Left to Assign"}:{" "}
              {formatMoney(budget.leftToAssign, currency)}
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
      onSubmit={() => ready && move.mutate({ month, currentMonth: currentMonth(), currency, from: id(from), to: id(to), amount })}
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
