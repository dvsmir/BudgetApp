import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Account, call, client, type Transfer, type TransferInput } from "../api";
import { choices, type Lists, useChange, useFreshCopy, useLists } from "../data";
import { today } from "../dates";
import { isPositive, parseAmount } from "../money";
import { CategoryPicker, KINDS, KindTabs } from "../pickers";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading } from "../ui";

export function TransferScreen() {
  const id = useParams().id;
  const { lists, error } = useLists();
  const [copy, reload] = useFreshCopy();
  const transfer = useQuery({
    queryKey: ["transfer", id],
    queryFn: () =>
      call(client.GET("/api/v1/transfers/{id}", { params: { path: { id: Number(id) } } })),
    enabled: id !== undefined,
    gcTime: 0,
  });
  if (!lists || (id !== undefined && !transfer.data)) {
    return <Loading error={error ?? transfer.error} />;
  }
  if (id === undefined && choices(lists.accounts).length < 2) {
    return (
      <p className="empty">
        A transfer needs two accounts. <Link to="/accounts/new">Add an account</Link> first.
      </p>
    );
  }
  return (
    <TransferForm
      key={`${id}.${copy}`}
      lists={lists}
      transfer={transfer.data}
      onReload={reload}
    />
  );
}

/** Whether the category is useful: the money changes its currency, or enters or leaves the budget. */
function allowsCategory(from?: Account, to?: Account): boolean {
  if (!from || !to) {
    return false;
  }
  return from.type === to.type
    ? from.type === "onBudget" && from.currency !== to.currency
    : true;
}

function TransferForm(props: { lists: Lists; transfer?: Transfer; onReload: () => void }) {
  const { lists, onReload } = props;
  const navigate = useNavigate();
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [transfer] = useState(props.transfer);
  const accounts = choices(lists.accounts, [transfer?.from.accountId, transfer?.to.accountId]);

  const [fromId, setFromId] = useState(transfer?.from.accountId ?? null);
  const [toId, setToId] = useState(transfer?.to.accountId ?? null);
  const [sent, setSent] = useState(transfer?.from.amount ?? "");
  const [received, setReceived] = useState(transfer?.to.amount ?? "");
  const [left, setLeft] = useState(transfer?.from.date ?? today());
  const [arrived, setArrived] = useState(transfer?.to.date ?? today());
  const [categoryId, setCategoryId] = useState(transfer?.categoryId ?? null);
  const [note, setNote] = useState(transfer?.note ?? "");

  const from = accounts.find((account) => account.id === fromId);
  const to = accounts.find((account) => account.id === toId);
  const exchange = from !== undefined && to !== undefined && from.currency !== to.currency;
  const parsedSent = parseAmount(sent);
  const parsedReceived = exchange ? parseAmount(received) : parsedSent;
  const withCategory = allowsCategory(from, to);
  const unchanged =
    sent === transfer?.from.amount &&
    received === transfer?.to.amount &&
    fromId === transfer?.from.accountId &&
    toId === transfer?.to.accountId;

  const at = transfer && { path: { id: transfer.id }, query: { version: transfer.version } };
  const save = useChange(
    (body: TransferInput) =>
      at
        ? call(client.PUT("/api/v1/transfers/{id}", { params: at, body }))
        : call(client.POST("/api/v1/transfers", { body })),
    () => navigate("/"),
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/transfers/{id}", { params: at! })),
    () => navigate("/"),
  );

  const ready =
    from !== undefined &&
    to !== undefined &&
    from !== to &&
    isPositive(parsedSent) &&
    isPositive(parsedReceived) &&
    left !== "" &&
    arrived !== "";
  const submit = () => {
    if (!ready || save.isPending) {
      return;
    }
    save.mutate({
      from: { accountId: from.id, amount: parsedSent, date: left },
      to: { accountId: to.id, amount: parsedReceived, date: arrived },
      categoryId: withCategory ? categoryId : null,
      note,
    });
  };

  const account = (
    label: string,
    value: number | null,
    onChange: (id: number | null) => void,
    other: number | null,
  ) => (
    <Field label={label}>
      {(control) => (
        <select
          {...control}
          value={value ?? ""}
          onChange={(event) => onChange(Number(event.target.value) || null)}
        >
          <option value="">Choose…</option>
          {accounts
            .filter((account) => account.id !== other)
            .map((account) => (
              <option key={account.id} value={account.id}>
                {account.name} ({account.currency})
              </option>
            ))}
        </select>
      )}
    </Field>
  );

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <h1>{transfer ? "Change transfer" : "Add"}</h1>
      {!transfer && (
        <KindTabs
          value="transfer"
          options={[...KINDS, { value: "transfer", label: "Transfer" }]}
          onChange={(type) => navigate("/transactions/new", { replace: true, state: { type } })}
        />
      )}
      <div className="pair">
        {account("From account", fromId, setFromId, toId)}
        {account("To account", toId, setToId, fromId)}
      </div>
      <div className="pair">
        <AmountField
          label={exchange ? "Amount sent" : "Amount"}
          value={sent}
          onChange={setSent}
          parsed={parsedSent}
          currency={from?.currency}
        />
        {exchange && (
          <AmountField
            label="Amount received"
            value={received}
            onChange={setReceived}
            parsed={parsedReceived}
            currency={to.currency}
          />
        )}
      </div>
      {transfer?.rate && unchanged && (
        <p className="rate">
          Rate: {transfer.rate.value} {transfer.rate.currency} per {transfer.rate.per}
        </p>
      )}
      <p className="hint">
        Transfers do not count as income or spending. Add a bank fee as a separate expense.
      </p>
      <div className="pair">
        <Field label="Left on">
          {(control) => (
            <input
              {...control}
              type="date"
              required
              value={left}
              onChange={(event) => {
                // The arrival follows until it is set to another date.
                if (arrived === left) setArrived(event.target.value);
                setLeft(event.target.value);
              }}
            />
          )}
        </Field>
        <Field label="Arrived on">
          {(control) => (
            <input
              {...control}
              type="date"
              required
              value={arrived}
              onChange={(event) => setArrived(event.target.value)}
            />
          )}
        </Field>
      </div>
      {withCategory && (
        <CategoryPicker
          label="Category of this money"
          type="expense"
          categories={lists.categories}
          value={categoryId}
          used={transfer?.categoryId}
          onChange={setCategoryId}
          none="Not assigned to a category"
          hint="Optional. Choose whose money is moved, for example Savings."
        />
      )}
      <Field label="Note">
        {(control) => (
          <input {...control} value={note} onChange={(event) => setNote(event.target.value)} />
        )}
      </Field>
      <ErrorNote error={save.error ?? remove.error} onReload={onReload} />
      <div className="actions">
        <button type="submit" className="primary" disabled={!ready || save.isPending}>
          Save
        </button>
        {transfer && (
          <ConfirmButton
            label="Delete"
            question="Delete both sides of this transfer?"
            disabled={remove.isPending}
            onConfirm={() => remove.mutate(undefined)}
          />
        )}
      </div>
    </form>
  );
}
