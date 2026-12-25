import { Link } from "react-router";
import {
  type Account,
  call,
  type Category,
  client,
  type Currency,
  type CurrencyBudget,
  type PlanRow,
} from "../api";
import type { Lists } from "../data";
import { currentMonth, daysOf, formatMonth } from "../dates";
import { transferTo } from "../drafts";
import { formatMoney, isPositive, isZero } from "../money";
import { Money } from "../ui";
import { AmountForm, TableAmount, type Target } from "./BudgetAmounts";

const NOTHING = { planned: "0.00", actual: "0.00", open: "0.00", average: undefined };

/** The words of planned income and of planned savings. */
const WORDS = {
  income: { title: "Income", actual: "Received", open: "Still expected" },
  savings: { title: "Savings accounts", actual: "Moved", open: "Still to move" },
};

/** What is planned for a month and what happened: income by category, or savings by account. */
export function PlanSection(props: {
  kind: "income" | "savings";
  lists: Lists;
  month: string;
  budget: CurrencyBudget;
  hiding: boolean;
  wide: boolean;
  /** The row whose form is open. */
  open: number | null;
  onOpen: (id: number | null) => void;
}) {
  const { kind, lists, month, budget, hiding, wide, open, onOpen } = props;
  const { currency } = budget;
  const words = WORDS[kind];
  const plans = budget[kind];
  const rows = new Map(plans.rows.map((row) => [row.id, row]));
  const all: (Account | Category)[] =
    kind === "income"
      ? lists.categories.filter(({ type }) => type === "income")
      : lists.accounts.filter(({ type, repayments }) => type === "tracking" && !repayments);
  // A savings account in another currency is listed when money of this currency went there.
  const members = all.filter(
    (item) =>
      rows.has(item.id) ||
      (!hiding && !item.archived && (!("currency" in item) || item.currency === currency)),
  );
  if (members.length === 0) {
    return null;
  }
  return (
    <section aria-label={words.title}>
      <div className="cells titles" aria-hidden="true">
        <span />
        <span className="others">
          <span />
          <span>Planned</span>
          <span>{words.actual}</span>
        </span>
        <span>{words.open}</span>
      </div>
      <div className="cells total">
        <h2>{words.title}</h2>
        <span className="others">
          <span className="zero" />
          <span>
            <Money amount={plans.planned} currency={currency} />
          </span>
          <span>
            <Money amount={plans.actual} currency={currency} />
          </span>
        </span>
        <span className="available">
          <span className="label">{words.open.toLowerCase()} </span>
          <Money amount={plans.open} currency={currency} />
        </span>
      </div>
      <ul className="rows">
        {members.map((item) => (
          <Row
            key={item.id}
            kind={kind}
            lists={lists}
            item={item}
            row={rows.get(item.id)}
            currency={currency}
            month={month}
            wide={wide}
            open={open === item.id}
            onOpen={(opens) => onOpen(opens ? item.id : null)}
          />
        ))}
      </ul>
    </section>
  );
}

function Row(props: {
  kind: "income" | "savings";
  lists: Lists;
  item: Account | Category;
  /** Missing when it has neither an amount nor an average. */
  row: PlanRow | undefined;
  currency: Currency;
  month: string;
  wide: boolean;
  open: boolean;
  onOpen: (opens: boolean) => void;
}) {
  const { kind, item, currency, month, wide, open, onOpen } = props;
  const { id, name, archived } = item;
  const { planned, actual, open: rest, average } = props.row ?? NOTHING;
  const words = WORDS[kind];
  const money = (amount: string) => formatMoney(amount, currency);
  const target: Target = {
    label: `Plan ${name} in ${formatMonth(month)}`,
    currency,
    amount: planned,
    average: average ?? undefined,
    negative: false,
    save: (change) =>
      kind === "income"
        ? call(
            client.PUT("/api/v1/budget/planned-income", {
              body: { categoryId: id, currency, month, ...change },
            }),
          )
        : call(
            client.PUT("/api/v1/budget/planned-savings", {
              body: { accountId: id, currency, month, ...change },
            }),
          ),
  };
  const buttonId = `${kind}-${id}`;
  const entries = new URLSearchParams(
    kind === "income"
      ? { category: String(id), currency, ...daysOf(month) }
      : { account: String(id), type: "transfer", ...daysOf(month) },
  );
  return (
    <li className={open && !wide ? "open" : undefined}>
      <div className="cells">
        <span className="name">
          {name}
          {archived && " (archived)"}
        </span>
        <span className="others">
          <span className="zero" />
          <span>
            {archived ? (
              <>
                <span className="label">planned </span>
                <Money amount={planned} currency={currency} />
              </>
            ) : wide ? (
              <TableAmount target={target} />
            ) : (
              <button
                type="button"
                id={buttonId}
                className="amount"
                aria-expanded={open}
                aria-label={`Planned for ${name}: ${money(planned)}`}
                onClick={() => onOpen(!open)}
              >
                <span className="label">planned </span>
                <Money amount={planned} currency={currency} />
              </button>
            )}
          </span>
          <span>
            <Link
              to={`/transactions?${entries}`}
              className="amount"
              aria-label={`${words.actual} for ${name}: ${money(actual)}`}
            >
              <span className="label">{words.actual.toLowerCase()} </span>
              <Money amount={actual} currency={currency} />
            </Link>
          </span>
        </span>
        <span className="available">
          {!isZero(rest) && <span className="label">{words.open.toLowerCase()} </span>}
          <Money amount={rest} currency={currency} />
        </span>
        {kind === "savings" && isPositive(rest) && month === currentMonth() && (
          <span className="overspent">
            <Link
              to="/transfers/new"
              state={transferTo(props.lists, id, currency, rest)}
              aria-label={`Move ${money(rest)} to ${name}`}
            >
              Add this transfer
            </Link>
          </span>
        )}
      </div>
      {!wide && open && (
        <AmountForm
          name={kind === "income" ? "Plan income" : "Plan savings"}
          target={target}
          onClose={() => {
            onOpen(false);
            // Puts the keyboard back where it was.
            document.getElementById(buttonId)?.focus();
          }}
        />
      )}
    </li>
  );
}
