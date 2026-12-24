import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import {
  type Account,
  call,
  client,
  type LineType,
  type Transfer,
  type TransferInput,
} from "../api";
import { choices, type Lists, loadedForForm, useChange, useFreshCopy, useLists } from "../data";
import {
  type Carried,
  emptyTransfer,
  toTransaction,
  type TransferDraft,
  usualStart,
} from "../drafts";
import { useKeep } from "../keep";
import { formatMoney, isPositive, parseAmount } from "../money";
import { CategoryPicker, KINDS, KindTabs } from "../pickers";
import { Side, useList } from "../side";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading } from "../ui";

export function NewTransferScreen() {
  const { lists, error } = useLists();
  const carried = useLocation().state as Carried | null;
  if (!lists) {
    return (
      <Side title="Add">
        <Loading error={error} />
      </Side>
    );
  }
  const draft = carried?.transfer ?? emptyTransfer(usualStart(lists).date);
  return (
    <Side title="Add">
      <TransferForm lists={lists} draft={draft} />
    </Side>
  );
}

export function TransferScreen() {
  const id = useParams().id;
  const { lists, error } = useLists();
  const [copy, reload] = useFreshCopy();
  const transfer = useQuery({
    queryKey: ["transfer", id],
    queryFn: () =>
      call(client.GET("/api/v1/transfers/{id}", { params: { path: { id: Number(id) } } })),
    gcTime: 0,
  });
  const saved = loadedForForm(transfer);
  if (!lists || !saved) {
    return (
      <Side title="Transfer">
        <Loading error={error ?? transfer.error} />
      </Side>
    );
  }
  const draft: TransferDraft = {
    fromId: saved.from.accountId,
    toId: saved.to.accountId,
    sent: saved.from.amount,
    received: saved.to.amount,
    left: saved.from.date,
    arrived: saved.to.date,
    categoryId: saved.categoryId ?? null,
    note: saved.note ?? "",
  };
  return (
    <Side title="Change transfer" addedBy={saved.createdBy}>
      <TransferForm
        key={`${id}.${copy}`}
        lists={lists}
        transfer={saved}
        draft={draft}
        onReload={reload}
      />
    </Side>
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

function TransferForm(props: {
  lists: Lists;
  /** The saved transfer when it is changed. */
  transfer?: Transfer;
  /** What the form starts with. */
  draft: TransferDraft;
  onReload?: () => void;
}) {
  const { lists, onReload } = props;
  const navigate = useNavigate();
  const carried = useLocation().state as Carried | null;
  const { search, tell, close } = useList();
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [transfer] = useState(props.transfer);
  const accounts = choices(lists.accounts, [transfer?.from.accountId, transfer?.to.accountId]);

  const [draft, setDraft] = useState(props.draft);
  const { fromId, toId, sent, received, left, arrived, categoryId, note } = draft;
  const change = (change: Partial<TransferDraft>) => setDraft((draft) => ({ ...draft, ...change }));
  // Without anything typed, a new transfer can have the account and date of the other form.
  const [start] = useState(() => carried?.start ?? usualStart(lists));
  const [saved] = useState(props.draft);
  const typed = transfer
    ? JSON.stringify(draft) !== JSON.stringify(saved)
    : sent !== "" ||
      received !== "" ||
      note !== "" ||
      categoryId !== null ||
      left !== start.date ||
      arrived !== start.date ||
      [fromId, toId].some((id) => id !== null && id !== start.accountId) ||
      hasMore(carried);
  const { question, release } = useKeep(typed);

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
    (saved) => {
      tell(`Transfer of ${formatMoney(saved.from.amount, from!.currency)} saved.`);
      release();
      close();
    },
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/transfers/{id}", { params: at! })),
    () => {
      release();
      close();
    },
  );
  const changeType = (type: LineType) => {
    release();
    const state: Carried = {
      start,
      transfer: draft,
      transaction: toTransaction(draft, type, { start, ...carried }, lists),
    };
    void navigate({ pathname: "/transactions/new", search }, { replace: true, state });
  };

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
      {question}
      {!transfer && (
        <KindTabs
          value="transfer"
          options={[...KINDS, { value: "transfer", label: "Transfer" }]}
          onChange={(type) => changeType(type as LineType)}
        />
      )}
      {!transfer && accounts.length < 2 && (
        <p className="empty">
          A transfer needs two accounts. <Link to="/accounts/new">Add an account</Link> first.
        </p>
      )}
      <div className="pair">
        {account("From account", fromId, (fromId) => change({ fromId }), toId)}
        {account("To account", toId, (toId) => change({ toId }), fromId)}
      </div>
      <div className="pair">
        <AmountField
          label={exchange ? "Amount sent" : "Amount"}
          value={sent}
          onChange={(sent) => change({ sent })}
          parsed={parsedSent}
          currency={from?.currency}
        />
        {exchange && (
          <AmountField
            label="Amount received"
            value={received}
            onChange={(received) => change({ received })}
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
                const date = event.target.value;
                // The arrival follows until it is set to another date.
                change(arrived === left ? { left: date, arrived: date } : { left: date });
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
              onChange={(event) => change({ arrived: event.target.value })}
            />
          )}
        </Field>
      </div>
      {withCategory && (
        <CategoryPicker
          label="Category of this money"
          type="expense"
          lists={lists}
          value={categoryId}
          used={transfer?.categoryId}
          onChange={(categoryId) => change({ categoryId })}
          none="Not assigned to a category"
          hint="Optional. Choose whose money is moved, for example Savings."
        />
      )}
      <Field label="Note">
        {(control) => (
          <input
            {...control}
            value={note}
            onChange={(event) => change({ note: event.target.value })}
          />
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

/** Whether the form for transactions has something that this form does not show. */
function hasMore(carried: Carried | null): boolean {
  const draft = carried?.transaction;
  return (
    draft !== undefined &&
    (draft.payee !== "" ||
      draft.lines.some(
        ({ amount, categoryId, tagIds, note }) => amount || categoryId || tagIds.length || note,
      ))
  );
}
