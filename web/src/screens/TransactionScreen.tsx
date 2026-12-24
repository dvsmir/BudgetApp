import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, Navigate, useLocation, useNavigate, useParams } from "react-router";
import {
  call,
  type CategoryType,
  client,
  type Entry,
  type LineType,
  type TransactionInput,
} from "../api";
import {
  choices,
  type Lists,
  loadedForForm,
  nameOf,
  useBudget,
  useChange,
  useFreshCopy,
  useLists,
} from "../data";
import { formatMonth } from "../dates";
import {
  type Carried,
  type DraftLine,
  emptyLine,
  emptyTransaction,
  isTyped,
  rememberAccount,
  type Start,
  toTransfer,
  type TransactionDraft,
  usualStart,
  withType,
} from "../drafts";
import { useKeep } from "../keep";
import { formatMoney, isNegative, isPositive, isZero, parseAmount, remaining } from "../money";
import { CategoryPicker, KINDS, KindTabs, TagPicker } from "../pickers";
import { Side, useList } from "../side";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading } from "../ui";

const NAMES: Record<LineType, string> = { expense: "Expense", income: "Income", refund: "Refund" };

/** Adds one transaction after the other. */
export function NewTransactionScreen() {
  const { lists, error } = useLists();
  const carried = useLocation().state as Carried | null;
  const [next, setNext] = useState<{ number: number; type: LineType; start: Start } | null>(null);
  if (!lists) {
    return (
      <Side title="Add">
        <Loading error={error} />
      </Side>
    );
  }
  if (!lists.accounts.some((account) => account.type === "onBudget" && !account.archived)) {
    return (
      <Side title="Add">
        <p className="empty">
          To add income or expenses, first <Link to="/accounts/new">add an on-budget account</Link>.
        </p>
      </Side>
    );
  }
  const start = next?.start ?? carried?.start ?? usualStart(lists);
  const empty = emptyTransaction(next?.type ?? "expense", start);
  return (
    <Side title="Add">
      <TransactionForm
        key={next?.number ?? 0}
        lists={lists}
        empty={empty}
        draft={(next === null && carried?.transaction) || empty}
        onNext={(type, start) => setNext({ number: (next?.number ?? 0) + 1, type, start })}
      />
    </Side>
  );
}

export function TransactionScreen() {
  const id = useParams().id;
  const { search } = useList();
  const { lists, error } = useLists();
  const [copy, reload] = useFreshCopy();
  const entry = useQuery({
    queryKey: ["transaction", id],
    queryFn: () =>
      call(client.GET("/api/v1/transactions/{id}", { params: { path: { id: Number(id) } } })),
    gcTime: 0,
  });
  const saved = loadedForForm(entry);
  if (!lists || !saved) {
    return (
      <Side title="Transaction">
        <Loading error={error ?? entry.error} />
      </Side>
    );
  }
  if (saved.transfer) {
    return <Navigate to={{ pathname: `/transfers/${saved.transfer.id}`, search }} replace />;
  }
  if (saved.kind !== "transaction") {
    return <Navigate to={`/accounts/${saved.accountId}`} replace />;
  }
  if (saved.lines.some((line) => line.type !== saved.lines[0]!.type)) {
    return (
      <Side title="Mixed transaction" addedBy={saved.createdBy}>
        <MixedTransaction entry={saved} onReload={reload} />
      </Side>
    );
  }
  const draft: TransactionDraft = {
    type: saved.lines[0]!.type,
    total: saved.amount.replace("-", ""),
    accountId: saved.accountId,
    date: saved.date,
    payee: saved.payee ?? "",
    note: saved.note ?? "",
    lines: saved.lines.map(({ amount, categoryId, tagIds, note }, key) => ({
      key,
      amount,
      categoryId,
      tagIds,
      note: note ?? "",
    })),
  };
  return (
    <Side title="Change transaction" addedBy={saved.createdBy}>
      <TransactionForm
        key={`${id}.${copy}`}
        lists={lists}
        entry={saved}
        draft={draft}
        empty={draft}
        onReload={reload}
      />
    </Side>
  );
}

const versionOf = (entry: Entry) => ({
  path: { id: entry.id },
  query: { version: entry.version },
});

function MixedTransaction({ entry, onReload }: { entry: Entry; onReload: () => void }) {
  const { close } = useList();
  const remove = useChange(
    () => call(client.DELETE("/api/v1/transactions/{id}", { params: versionOf(entry) })),
    close,
  );
  return (
    <>
      <p>
        This transaction of {formatMoney(entry.amount, entry.currency)} has lines of different
        types, so it cannot be changed on this screen.
      </p>
      <PayLink entry={entry} />
      <ErrorNote error={remove.error} onReload={onReload} />
      <ConfirmButton
        label="Delete"
        question="Delete this transaction?"
        onConfirm={() => remove.mutate(undefined)}
      />
    </>
  );
}

/** Leads from income to what it was before taxes and other deductions. */
function PayLink({ entry }: { entry: Entry }) {
  if (!entry.lines.some((line) => line.type === "income")) {
    return null;
  }
  return (
    <p>
      {entry.payDetailsId == null ? (
        <Link to={`/deductions/new?transaction=${entry.id}`}>Add gross pay and deductions</Link>
      ) : (
        <Link to={`/deductions/${entry.payDetailsId}`}>Gross pay and deductions</Link>
      )}
    </p>
  );
}

function TransactionForm(props: {
  lists: Lists;
  /** The saved transaction when it is changed. */
  entry?: Entry;
  /** What the form starts with. */
  draft: TransactionDraft;
  /** The same without anything that a user typed. */
  empty: TransactionDraft;
  onReload?: () => void;
  /** Starts again for the next one, with the same type, account and date. */
  onNext?: (type: LineType, start: Start) => void;
}) {
  const { lists, onReload } = props;
  const navigate = useNavigate();
  const carried = useLocation().state as Carried | null;
  const { search, tell, close } = useList();
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [{ entry, empty }] = useState(props);
  const accounts = choices(
    lists.accounts.filter((account) => account.type === "onBudget"),
    [entry?.accountId],
  );

  const [draft, setDraft] = useState(props.draft);
  const { type, total, accountId, date, payee, note, lines } = draft;
  const change = (change: Partial<TransactionDraft>) =>
    setDraft((draft) => ({ ...draft, ...change }));
  const { question, release } = useKeep(isTyped(draft, empty, !entry));

  const currency = accounts.find((account) => account.id === accountId)?.currency;
  const categoryType: CategoryType = type === "income" ? "income" : "expense";
  const split = lines.length > 1;
  const parsedTotal = parseAmount(total);

  // Lines that are still blank count as zero, and unreadable ones make the rest unknown.
  const amounts = lines.map((line) => (line.amount.trim() ? parseAmount(line.amount) : "0.00"));
  const known = parsedTotal !== null && amounts.every((amount) => amount !== null);
  const rest = split && known ? remaining(parsedTotal, amounts as string[]) : null;

  const ready =
    isPositive(parsedTotal) &&
    accountId !== null &&
    date !== "" &&
    lines.every((line) => line.categoryId !== null) &&
    (!split || (rest !== null && isZero(rest) && amounts.every(isPositive)));

  // What the budget has for an expense, without the changes on this screen.
  const month = date.slice(0, 7) || undefined;
  const budget = useBudget(type === "expense" ? month : undefined);
  const left = (categoryId: number | null) => {
    const inCurrency = budget.data?.currencies.find((budget) => budget.currency === currency);
    if (type !== "expense" || !month || !currency || !inCurrency || categoryId === null) {
      return undefined;
    }
    const found = inCurrency.categories.find((category) => category.categoryId === categoryId);
    const amount = found?.available ?? "0.00";
    return isNegative(amount)
      ? `Overspent by ${formatMoney(amount.slice(1), currency)} in ${formatMonth(month)}`
      : `${formatMoney(amount, currency)} available in ${formatMonth(month)}`;
  };

  const save = useChange(
    async ({ body }: { body: TransactionInput; another: boolean }) =>
      entry
        ? call(client.PUT("/api/v1/transactions/{id}", { params: versionOf(entry), body }))
        : call(client.POST("/api/v1/transactions", { body })),
    (saved, { another }) => {
      rememberAccount(saved.accountId);
      const amount = formatMoney(saved.amount.replace("-", ""), currency!);
      tell(`${NAMES[type]} of ${amount} in ${nameOf(lists.accounts, saved.accountId)} saved.`);
      release();
      if (another) {
        // What was carried from the form for transfers is saved now.
        void navigate({ search }, { replace: true });
        props.onNext!(type, { accountId: saved.accountId, date: saved.date });
      } else {
        close();
      }
    },
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/transactions/{id}", { params: versionOf(entry!) })),
    () => {
      release();
      close();
    },
  );

  const changeLine = (key: number, change: Partial<DraftLine>) =>
    setDraft((draft) => ({
      ...draft,
      lines: draft.lines.map((line) => (line.key === key ? { ...line, ...change } : line)),
    }));
  const addLine = () =>
    change({
      lines: [
        ...(split ? lines : lines.map((line) => ({ ...line, amount: "" }))),
        emptyLine(Math.max(...lines.map((line) => line.key)) + 1),
      ],
    });
  const changeToTransfer = () => {
    release();
    const state: Carried = {
      start: { accountId: empty.accountId, date: empty.date },
      transaction: draft,
      transfer: toTransfer(draft, carried?.transfer),
    };
    void navigate({ pathname: "/transfers/new", search }, { replace: true, state });
  };

  const submit = (another: boolean) => {
    if (!ready || save.isPending) {
      return;
    }
    const body = {
      accountId,
      date,
      amount: type === "expense" ? `-${parsedTotal}` : parsedTotal,
      payee,
      note,
      lines: lines.map((line, index) => ({
        type,
        amount: split ? amounts[index]! : parsedTotal,
        categoryId: line.categoryId!,
        tagIds: line.tagIds,
        note: line.note,
      })),
    };
    save.mutate({ body, another });
  };

  const category = (line: DraftLine) => (
    <CategoryPicker
      key={categoryType}
      label="Category"
      type={categoryType}
      lists={lists}
      hint={left(line.categoryId)}
      value={line.categoryId}
      used={entry?.lines.find((saved) => saved.categoryId === line.categoryId)?.categoryId}
      onChange={(categoryId) => changeLine(line.key, { categoryId })}
    />
  );
  const tags = (line: DraftLine) =>
    type !== "income" && (
      <TagPicker
        tags={lists.tags}
        value={line.tagIds}
        used={entry?.lines.flatMap((saved) => saved.tagIds) ?? []}
        onChange={(tagIds) => changeLine(line.key, { tagIds })}
      />
    );

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        submit(!entry);
      }}
    >
      {question}
      <KindTabs
        value={type}
        options={entry ? KINDS : [...KINDS, { value: "transfer", label: "Transfer" }]}
        onChange={(kind) =>
          kind === "transfer"
            ? changeToTransfer()
            : setDraft((draft) => withType(draft, kind as LineType))
        }
      />
      <AmountField
        label={split ? "Total" : "Amount"}
        value={total}
        onChange={(total) => change({ total })}
        parsed={parsedTotal}
        currency={currency}
        large
        autoFocus={!entry}
      />
      <Field label="Account">
        {(control) => (
          <select
            {...control}
            value={accountId ?? ""}
            onChange={(event) => change({ accountId: Number(event.target.value) || null })}
          >
            <option value="">Choose…</option>
            {accounts.map((account) => (
              <option key={account.id} value={account.id}>
                {account.name} ({account.currency})
              </option>
            ))}
          </select>
        )}
      </Field>

      {!split && category(lines[0]!)}
      {split && (
        <>
          {lines.map((line, index) => (
            <fieldset key={line.key} className="panel line">
              <legend>Line {index + 1}</legend>
              <AmountField
                label="Amount"
                value={line.amount}
                onChange={(amount) => changeLine(line.key, { amount })}
                parsed={parseAmount(line.amount)}
                currency={currency}
              />
              {rest !== null && isPositive(rest) && line.amount.trim() === "" && (
                <button
                  type="button"
                  className="quiet"
                  onClick={() => changeLine(line.key, { amount: rest })}
                >
                  Use the remaining {rest}
                </button>
              )}
              {category(line)}
              {tags(line)}
              <Field label="Note">
                {(control) => (
                  <input
                    {...control}
                    value={line.note}
                    onChange={(event) => changeLine(line.key, { note: event.target.value })}
                  />
                )}
              </Field>
              <button
                type="button"
                className="quiet danger"
                onClick={() => change({ lines: lines.filter((other) => other.key !== line.key) })}
              >
                Remove line {index + 1}
              </button>
            </fieldset>
          ))}
          <p className="remaining" role="status" data-done={rest !== null && isZero(rest)}>
            {rest === null
              ? "Enter the total and the amounts."
              : isZero(rest)
                ? "Nothing remaining"
                : isNegative(rest)
                  ? `${rest.slice(1)} too much`
                  : `${rest} remaining`}
          </p>
        </>
      )}
      <button type="button" className="quiet split" onClick={addLine}>
        {split ? "Add line" : "Split into categories"}
      </button>

      {!split && tags(lines[0]!)}
      <div className="pair">
        <Field label={type === "income" ? "From" : "Shop or person"}>
          {(control) => (
            <input
              {...control}
              value={payee}
              onChange={(event) => change({ payee: event.target.value })}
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
      </div>
      <Field label={split ? "Note for the whole transaction" : "Note"}>
        {(control) => (
          <input
            {...control}
            value={note}
            onChange={(event) => change({ note: event.target.value })}
          />
        )}
      </Field>

      {entry && <PayLink entry={entry} />}
      <ErrorNote error={save.error ?? remove.error} onReload={onReload} />
      <div className="actions">
        <button type="submit" className="primary" disabled={!ready || save.isPending}>
          {entry ? "Save" : "Save and add another"}
        </button>
        {!entry && (
          <button
            type="button"
            disabled={!ready || save.isPending}
            onClick={() => submit(false)}
          >
            Save and close
          </button>
        )}
        {entry && (
          <ConfirmButton
            label="Delete"
            question="Delete this transaction?"
            disabled={remove.isPending}
            onConfirm={() => remove.mutate(undefined)}
          />
        )}
      </div>
    </form>
  );
}
