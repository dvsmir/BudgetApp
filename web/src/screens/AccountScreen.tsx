import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Account, ApiError, type AccountType, call, client, type Currency } from "../api";
import { today } from "../dates";
import { useChange, useFreshCopy, useLists } from "../data";
import { parseAmount } from "../money";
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
      <AccountForm key={`${id}.${copy}`} account={account} onReload={reload} />
    </>
  );
}

function ValueForm({ account }: { account: Account }) {
  const [value, setValue] = useState("");
  const [date, setDate] = useState(today());
  const parsed = parseAmount(value, true);
  const save = useChange(
    (value: string) =>
      call(
        client.POST("/api/v1/accounts/{id}/value-updates", {
          params: { path: { id: account.id } },
          body: { date, value },
        }),
      ),
    () => setValue(""),
  );
  return (
    <form
      className="panel"
      aria-label="Update value"
      onSubmit={(event) => {
        event.preventDefault();
        if (parsed !== null) save.mutate(parsed);
      }}
    >
      <h2>Update value</h2>
      <div className="pair">
        <AmountField
          label="Worth now"
          value={value}
          onChange={setValue}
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
      </div>
      <p className="hint">The difference is recorded. It does not count as income or spending.</p>
      <ErrorNote error={save.error} />
      <button type="submit" disabled={parsed === null || save.isPending}>
        Update value
      </button>
    </form>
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
  const parsed = parseAmount(opening, true);
  const fixed = account?.used ?? false;

  const at = base && { path: { id: base.id }, query: { version: base.version } };
  const save = useChange(
    (openingBalance: string) => {
      const body = { name, currency, type, openingBalance, openingDate, bankNumber };
      return at
        ? call(client.PATCH("/api/v1/accounts/{id}", { params: at, body }))
        : call(client.POST("/api/v1/accounts", { body }));
    },
    () => navigate("/accounts"),
  );
  const archive = useChange(
    (archived: boolean) =>
      call(client.PATCH("/api/v1/accounts/{id}", { params: at!, body: { archived } })),
    (changed) => setBase(changed),
  );
  const remove = useChange(
    () => call(client.DELETE("/api/v1/accounts/{id}", { params: at! })),
    () => navigate("/accounts"),
  );
  const busy = save.isPending || archive.isPending || remove.isPending;
  // A problem with the number is shown beside it, the others below the form.
  const numberError =
    save.error instanceof ApiError && save.error.field === "bankNumber" ? save.error : null;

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
      <ErrorNote
        error={(numberError ? null : save.error) ?? archive.error ?? remove.error}
        onReload={onReload}
      />
      <div className="actions">
        <button type="submit" className="primary" disabled={parsed === null || busy}>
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
