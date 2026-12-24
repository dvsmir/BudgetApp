import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import {
  type Account,
  ApiError,
  type AccountType,
  call,
  client,
  type Currency,
  type Reason,
  type ValueUpdateItem,
} from "../api";
import { today } from "../dates";
import { KeywordsField, keywordsOf } from "../keywords";
import { useChange, useFreshCopy, useLists } from "../data";
import { isPositive, parseAmount } from "../money";
import { REASONS, reasonName } from "../reasons";
import { InterestFields, parseInterest, Repayments, useValueUpdates } from "./Interest";
import { AmountField, ConfirmButton, ErrorNote, Field, Loading, Money } from "../ui";

const CURRENCIES: Currency[] = ["EUR", "USD", "RUB"];

export function AccountScreen() {
  const id = useParams().id;
  const { lists, error } = useLists();
  const [copy, reload] = useFreshCopy();
  if (id === undefined) {
    return <AccountForm key="new" />;
  }
  if (!lists) {
    return <Loading error={error} />;
  }
  const account = lists.accounts.find((account) => account.id === Number(id));
  if (!account) {
    return <p className="empty">This account does not exist.</p>;
  }
  return (
    <>
      <div className="title">
        <h1>{account.name}</h1>
        <span className="balance">
          <Money amount={account.balance} currency={account.currency} />
        </span>
      </div>
      <p>
        <Link to={`/transactions?account=${account.id}`}>Show its transactions</Link>
      </p>
      {account.type === "tracking" && !account.archived && <ValueForm account={account} />}
      {account.repayments && <Repayments account={account} />}
      {account.type === "tracking" && <ValueUpdates account={account} />}
      <AccountForm key={`${id}.${copy}`} account={account} onReload={reload} />
    </>
  );
}

function ReasonSelect(props: { value: Reason; onChange: (reason: Reason) => void }) {
  return (
    <Field label="Reason">
      {(control) => (
        <select
          {...control}
          value={props.value}
          onChange={(event) => props.onChange(event.target.value as Reason)}
        >
          {REASONS.map(([reason, name]) => (
            <option key={reason} value={reason}>
              {name}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
}

function TextField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  max: number;
}) {
  return (
    <Field label={props.label}>
      {(control) => (
        <input
          {...control}
          type="text"
          maxLength={props.max}
          value={props.value}
          onChange={(event) => props.onChange(event.target.value)}
        />
      )}
    </Field>
  );
}

/** Records a value update: what the account is worth now, or the change itself. */
function ValueForm({ account }: { account: Account }) {
  const [way, setWay] = useState<"value" | "change">("value");
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(today());
  // Until the user chooses, a change is interest for money in and costs for money out.
  const [chosen, setChosen] = useState<Reason | null>(null);
  const [payee, setPayee] = useState("");
  const [note, setNote] = useState("");
  const [unchanged, setUnchanged] = useState(false);
  const parsed = parseAmount(amount, true);
  const reason: Reason =
    chosen ??
    (way === "value" ? "market" : parsed && !isPositive(parsed) ? "costs" : "interest");
  const save = useChange(
    (amount: string) =>
      call(
        client.POST("/api/v1/accounts/{id}/value-updates", {
          params: { path: { id: account.id } },
          body: {
            date,
            ...(way === "value" ? { value: amount } : { change: amount }),
            reason,
            ...(payee.trim() ? { payee } : {}),
            ...(note.trim() ? { note } : {}),
          },
        }),
      ),
    (answer) => {
      setUnchanged(answer.balance === account.balance);
      setAmount("");
      setChosen(null);
      setPayee("");
      setNote("");
    },
  );
  const choose = (next: "value" | "change") => {
    setWay(next);
    setChosen(null);
  };
  return (
    <form
      className="panel value-form"
      aria-label="Update value"
      onSubmit={(event) => {
        event.preventDefault();
        setUnchanged(false);
        if (parsed !== null) save.mutate(parsed);
      }}
    >
      <h2>Update value</h2>
      <div role="group" aria-label="Enter" className="choice">
        <button type="button" aria-pressed={way === "value"} onClick={() => choose("value")}>
          New value
        </button>
        <button type="button" aria-pressed={way === "change"} onClick={() => choose("change")}>
          Change
        </button>
      </div>
      <div className="pair">
        <AmountField
          label={way === "value" ? "Worth now" : "Change"}
          value={amount}
          onChange={setAmount}
          parsed={parsed}
          currency={account.currency}
        />
        <Field label="On date">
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
        <ReasonSelect value={reason} onChange={setChosen} />
      </div>
      <div className="pair">
        <TextField label="Payee" value={payee} onChange={setPayee} max={200} />
        <TextField label="Note" value={note} onChange={setNote} max={2000} />
      </div>
      <p className="hint">
        {way === "value"
          ? "The difference from the balance on that date is recorded."
          : "The balance changes by this amount, such as +12.34 interest or -2.50 costs."}{" "}
        It does not count as income or spending.
      </p>
      {unchanged && (
        <p className="hint" role="status">
          The value is the balance on that date, so nothing was recorded.
        </p>
      )}
      <ErrorNote error={save.error} />
      <button type="submit" disabled={parsed === null || save.isPending}>
        {way === "value" ? "Update value" : "Record change"}
      </button>
    </form>
  );
}

/** The value updates of a tracking account, newest first, each of which can be changed. */
function ValueUpdates({ account }: { account: Account }) {
  const updates = useValueUpdates(account);
  const [editing, setEditing] = useState<number | null>(null);
  return (
    <section className="panel" aria-labelledby="value-updates">
      <h2 id="value-updates">Value updates</h2>
      {!updates.data ? (
        <Loading error={updates.error} />
      ) : updates.data.length === 0 ? (
        <p className="empty">No value updates yet.</p>
      ) : (
        <ul className="value-updates">
          {updates.data.map((update) =>
            editing === update.id ? (
              <ValueUpdateEditor
                key={update.id}
                account={account}
                update={update}
                onDone={() => setEditing(null)}
              />
            ) : (
              <ValueUpdateRow
                key={update.id}
                account={account}
                update={update}
                onEdit={() => setEditing(update.id)}
              />
            ),
          )}
        </ul>
      )}
    </section>
  );
}

const valuePath = (account: Account, update: ValueUpdateItem) => ({
  params: {
    path: { id: account.id, entryId: update.id },
    query: { version: update.version },
  },
});

function ValueUpdateRow(props: {
  account: Account;
  update: ValueUpdateItem;
  onEdit: () => void;
}) {
  const { account, update } = props;
  const remove = useChange(() =>
    call(client.DELETE("/api/v1/accounts/{id}/value-updates/{entryId}", valuePath(account, update))),
  );
  const label = `${reasonName(update.reason)} on ${update.date}`;
  return (
    <li aria-label={label}>
      <span className="date">{update.date}</span>
      <span className="what">
        <span className="reason">{reasonName(update.reason)}</span>
        {update.payee && <span className="payee"> · {update.payee}</span>}
        {update.note && <span className="note">{update.note}</span>}
      </span>
      <Money amount={update.amount} currency={account.currency} signed />
      <span className="actions">
        <button type="button" className="quiet" onClick={props.onEdit}>
          Edit
        </button>
        <ConfirmButton
          label="Delete"
          question="Delete this value update?"
          disabled={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
        />
      </span>
      <ErrorNote error={remove.error} />
    </li>
  );
}

/** Changes the reason, payee and note. The amount and the date stay. */
function ValueUpdateEditor(props: {
  account: Account;
  update: ValueUpdateItem;
  onDone: () => void;
}) {
  const { account, update } = props;
  const [reason, setReason] = useState<Reason>(update.reason);
  const [payee, setPayee] = useState(update.payee ?? "");
  const [note, setNote] = useState(update.note ?? "");
  const [, reload] = useFreshCopy();
  const save = useChange(
    () =>
      call(
        client.PATCH("/api/v1/accounts/{id}/value-updates/{entryId}", {
          ...valuePath(account, update),
          body: { reason, payee, note },
        }),
      ),
    props.onDone,
  );
  return (
    <li>
      <form
        className="value-editor"
        aria-label={`Change the value update of ${update.date}`}
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate(undefined);
        }}
      >
        <p>
          {update.date} · <Money amount={update.amount} currency={account.currency} signed />
        </p>
        <div className="pair">
          <ReasonSelect value={reason} onChange={setReason} />
          <TextField label="Payee" value={payee} onChange={setPayee} max={200} />
          <TextField label="Note" value={note} onChange={setNote} max={2000} />
        </div>
        <ErrorNote error={save.error} onReload={() => reload().then(props.onDone)} />
        <div className="actions">
          <button type="submit" disabled={save.isPending}>
            Save
          </button>
          <button type="button" className="quiet" onClick={props.onDone}>
            Cancel
          </button>
        </div>
      </form>
    </li>
  );
}

function AccountForm({ account, onReload }: { account?: Account; onReload?: () => void }) {
  const navigate = useNavigate();
  // The copy that the changes are based on, also when a newer one is loaded in the background.
  const [base, setBase] = useState(account);
  const [name, setName] = useState(base?.name ?? "");
  const [currency, setCurrency] = useState<Currency>(base?.currency ?? "EUR");
  const [type, setType] = useState<AccountType>(base?.type ?? "onBudget");
  const [opening, setOpening] = useState(base?.openingBalance ?? "");
  const [openingDate, setOpeningDate] = useState(base?.openingDate ?? today());
  const [bankNumber, setBankNumber] = useState(base?.bankNumber ?? "");
  const [repayments, setRepayments] = useState(base?.repayments ?? false);
  const [interest, setInterest] = useState(base?.interest ?? []);
  const updates = useValueUpdates(account);
  const [keywords, setKeywords] = useState((base?.keywords ?? []).join("\n"));
  const parsed = parseAmount(opening, true);
  const fixed = account?.used ?? false;
  const regular = type === "tracking" && repayments;
  const percentages = parseInterest(interest);

  const at = base && { path: { id: base.id }, query: { version: base.version } };
  const save = useChange(
    (openingBalance: string) => {
      const body = {
        name,
        currency,
        type,
        openingBalance,
        openingDate,
        bankNumber,
        repayments: regular,
        // While regular repayments are off, the account keeps its percentages.
        ...(regular ? { interest: percentages! } : {}),
      };
      return at
        ? call(
            client.PATCH("/api/v1/accounts/{id}", {
              params: at,
              body: { ...body, keywords: keywordsOf(keywords) },
            }),
          )
        : call(client.POST("/api/v1/accounts", { body }));
    },
    () => navigate("/settings#accounts"),
  );
  const archive = useChange(
    (archived: boolean) =>
      call(client.PATCH("/api/v1/accounts/{id}", { params: at!, body: { archived } })),
    (changed) => setBase(changed),
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/accounts/{id}", { params: at! })),
    () => navigate("/settings#accounts"),
  );
  const busy = save.isPending || archive.isPending || remove.isPending;
  // A problem with the number is shown beside it, the others below the form.
  const numberError =
    save.error instanceof ApiError && save.error.field === "bankNumber" ? save.error : null;
  const keywordsError =
    save.error instanceof ApiError && save.error.field === "keywords" ? save.error : null;
  const interestError =
    save.error instanceof ApiError && save.error.field === "interest" ? save.error : null;
  const fieldError = numberError ?? keywordsError ?? interestError;

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (parsed !== null) save.mutate(parsed);
      }}
    >
      {account ? <h2>Details</h2> : <h1>New account</h1>}
      <Field label="Name">
        {(control) => (
          <input
            {...control}
            required
            autoFocus={!account}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        )}
      </Field>
      <div className="pair">
        <Field label="Type">
          {(control) => (
            <select
              {...control}
              disabled={fixed}
              value={type}
              onChange={(event) => setType(event.target.value as AccountType)}
            >
              <option value="onBudget">On-budget (everyday money)</option>
              <option value="tracking">Tracking (asset or loan)</option>
            </select>
          )}
        </Field>
        <Field label="Currency">
          {(control) => (
            <select
              {...control}
              disabled={fixed}
              value={currency}
              onChange={(event) => setCurrency(event.target.value as Currency)}
            >
              {CURRENCIES.map((currency) => (
                <option key={currency}>{currency}</option>
              ))}
            </select>
          )}
        </Field>
      </div>
      {fixed && (
        <p className="hint">Type and currency are fixed because the account has transactions.</p>
      )}
      {type === "tracking" && (
        <div className="field">
          <label className="check">
            <input
              type="checkbox"
              checked={repayments}
              aria-describedby="repayments-hint"
              onChange={(event) => setRepayments(event.target.checked)}
            />
            Regular repayments
          </label>
          <p className="hint" id="repayments-hint">
            For a debt with a fixed payment, such as a mortgage or a car credit. The dashboard takes
            what you pay to this account from what is left of the month.
          </p>
        </div>
      )}
      {regular && (
        <InterestFields
          value={interest}
          onChange={setInterest}
          saved={base?.interest ?? []}
          openingDate={openingDate}
          currency={currency}
          updates={updates.data ?? []}
          problem={interestError?.message}
        />
      )}
      <div className="pair">
        <AmountField
          label="Opening balance"
          value={opening}
          onChange={setOpening}
          parsed={parsed}
          currency={currency}
          hint="Use a minus for money you owe."
        />
        <Field label="Opening date">
          {(control) => (
            <input
              {...control}
              type="date"
              required
              value={openingDate}
              onChange={(event) => setOpeningDate(event.target.value)}
            />
          )}
        </Field>
      </div>
      <Field
        label="Bank account number"
        hint="Optional. The IBAN, or the number the bank uses, so that its statements find this account."
      >
        {(control) => (
          <input
            {...control}
            value={bankNumber}
            autoComplete="off"
            spellCheck={false}
            aria-invalid={numberError ? true : undefined}
            onChange={(event) => setBankNumber(event.target.value)}
          />
        )}
      </Field>
      {numberError && (
        <p className="problem" role="alert">
          {numberError.message}
        </p>
      )}
      {account && (
        <KeywordsField
          label="Keywords"
          hint="One per line. A row of a bank statement becomes a transfer with this account when a keyword starts a word of its payee or note, and no IBAN shows another account."
          value={keywords}
          invalid={keywordsError !== null}
          onChange={setKeywords}
        />
      )}
      {keywordsError && (
        <p className="problem" role="alert">
          {keywordsError.message}
        </p>
      )}
      <ErrorNote
        error={(fieldError ? null : save.error) ?? archive.error ?? remove.error}
        onReload={onReload}
      />
      <div className="actions">
        <button type="submit" className="primary"
          disabled={parsed === null || (regular && percentages === null) || busy}
        >
          {account ? "Save" : "Add account"}
        </button>
        {base && (
          <button
            type="button"
            disabled={busy}
            onClick={() => archive.mutate(!base.archived)}
          >
            {base.archived ? "Restore" : "Archive"}
          </button>
        )}
        {account && !account.used && (
          <ConfirmButton
            label="Delete"
            question="Delete this account?"
            disabled={busy}
            onConfirm={() => remove.mutate(undefined)}
          />
        )}
      </div>
    </form>
  );
}
