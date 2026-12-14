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
import { choices, type Lists, useBudget, useChange, useFreshCopy, useLists } from "../data";
import { formatMonth, today } from "../dates";
import { formatMoney, isNegative, isPositive, isZero, parseAmount, remaining } from "../money";
import { CategoryPicker, KINDS, KindTabs, TagPicker } from "../pickers";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading } from "../ui";

const LAST_ACCOUNT = "lastAccount";

export function TransactionScreen() {
  const id = useParams().id;
  const { lists, error } = useLists();
  const [copy, reload] = useFreshCopy();
  const entry = useQuery({
    queryKey: ["transaction", id],
    queryFn: () =>
      call(client.GET("/api/v1/transactions/{id}", { params: { path: { id: Number(id) } } })),
    enabled: id !== undefined,
    gcTime: 0,
  });
  if (!lists || (id !== undefined && !entry.data)) {
    return <Loading error={error ?? entry.error} />;
  }
  if (id === undefined) {
    return lists.accounts.some((account) => account.type === "onBudget" && !account.archived) ? (
      <TransactionForm key="new" lists={lists} />
    ) : (
      <p className="empty">
        To add income or expenses, first <Link to="/accounts/new">add an on-budget account</Link>.
      </p>
    );
  }
  const saved = entry.data!;
  if (saved.transfer) {
    return <Navigate to={`/transfers/${saved.transfer.id}`} replace />;
  }
  if (saved.kind !== "transaction") {
    return <Navigate to={`/accounts/${saved.accountId}`} replace />;
  }
  return <TransactionForm key={`${id}.${copy}`} lists={lists} entry={saved} onReload={reload} />;
}

/** A line as it is being typed. */
interface Draft {
  key: number;
  amount: string;
  categoryId: number | null;
  tagIds: number[];
  note: string;
}

function TransactionForm(props: { lists: Lists; entry?: Entry; onReload?: () => void }) {
  const { lists, onReload } = props;
  const navigate = useNavigate();
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [entry] = useState(props.entry);
  const accounts = choices(
    lists.accounts.filter((account) => account.type === "onBudget"),
    [entry?.accountId],
  );

  // The transfer screen passes the type that was chosen there.
  const chosen = (useLocation().state as { type?: LineType } | null)?.type;
  const [type, setType] = useState<LineType>(entry?.lines[0]?.type ?? chosen ?? "expense");
  const [total, setTotal] = useState(entry?.amount.replace("-", "") ?? "");
  const [accountId, setAccountId] = useState<number | null>(() => {
    if (entry) return entry.accountId;
    const last = Number(localStorage.getItem(LAST_ACCOUNT));
    const usual = accounts.length === 1 ? accounts[0] : accounts.find(({ id }) => id === last);
    return usual?.id ?? null;
  });
  const [date, setDate] = useState(entry?.date ?? today());
  const [payee, setPayee] = useState(entry?.payee ?? "");
  const [note, setNote] = useState(entry?.note ?? "");
  const [lines, setLines] = useState<Draft[]>(
    () =>
      entry?.lines.map((line, key) => ({ ...line, key, note: line.note ?? "" })) ?? [
        emptyLine(0),
      ],
  );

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

  const at = entry && { path: { id: entry.id }, query: { version: entry.version } };
  const save = useChange(
    (body: TransactionInput) =>
      at
        ? call(client.PUT("/api/v1/transactions/{id}", { params: at, body }))
        : call(client.POST("/api/v1/transactions", { body })),
    (saved) => {
      localStorage.setItem(LAST_ACCOUNT, String(saved.accountId));
      navigate("/entries");
    },
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/transactions/{id}", { params: at! })),
    () => navigate("/entries"),
  );

  if (entry && entry.lines.some((line) => line.type !== entry.lines[0]!.type)) {
    return (
      <>
        <h1>Mixed transaction</h1>
        <p>
          This transaction of {formatMoney(entry.amount, entry.currency)} has lines of different
          types, so it cannot be changed on this screen.
        </p>
        <ErrorNote error={remove.error} onReload={onReload} />
        <ConfirmButton
          label="Delete"
          question="Delete this transaction?"
          onConfirm={() => remove.mutate(undefined)}
        />
      </>
    );
  }

  const changeType = (next: LineType) => {
    const list = next === "income" ? "income" : "expense";
    setType(next);
    if (list !== categoryType) {
      setLines(lines.map((line) => ({ ...line, categoryId: null, tagIds: [] })));
    }
  };
  const changeLine = (key: number, change: Partial<Draft>) =>
    setLines((lines) => lines.map((line) => (line.key === key ? { ...line, ...change } : line)));
  const addLine = () =>
    setLines([
      ...(split ? lines : lines.map((line) => ({ ...line, amount: "" }))),
      emptyLine(Math.max(...lines.map((line) => line.key)) + 1),
    ]);

  const submit = () => {
    if (!ready || save.isPending) {
      return;
    }
    save.mutate({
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
    });
  };

  const category = (line: Draft) => (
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
  const tags = (line: Draft) =>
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
        submit();
      }}
    >
      <h1>{entry ? "Change transaction" : "Add"}</h1>
      <KindTabs
        value={type}
        options={entry ? KINDS : [...KINDS, { value: "transfer", label: "Transfer" }]}
        onChange={(kind) =>
          kind === "transfer"
            ? navigate("/transfers/new", { replace: true })
            : changeType(kind as LineType)
        }
      />
      <AmountField
        label={split ? "Total" : "Amount"}
        value={total}
        onChange={setTotal}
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
            onChange={(event) => setAccountId(Number(event.target.value) || null)}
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
                onClick={() => setLines(lines.filter((other) => other.key !== line.key))}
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
              onChange={(event) => setPayee(event.target.value)}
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
              onChange={(event) => setDate(event.target.value)}
            />
          )}
        </Field>
      </div>
      <Field label={split ? "Note for the whole transaction" : "Note"}>
        {(control) => (
          <input {...control} value={note} onChange={(event) => setNote(event.target.value)} />
        )}
      </Field>

      <ErrorNote error={save.error ?? remove.error} onReload={onReload} />
      <div className="actions">
        <button type="submit" className="primary" disabled={!ready || save.isPending}>
          Save
        </button>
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

function emptyLine(key: number): Draft {
  return { key, amount: "", categoryId: null, tagIds: [], note: "" };
}
