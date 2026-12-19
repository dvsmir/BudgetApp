import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useId, useMemo, useState } from "react";
import { Link, useLocation } from "react-router";
import {
  type AccountType,
  ApiError,
  call,
  client,
  type Currency,
  type ImportCheck,
  type ImportFile,
  type ImportResult,
  type Result,
} from "../api";
import { useChange, useLists } from "../data";
import { formatDate, today } from "../dates";
import { parseAmount } from "../money";
import { AmountField, ConfirmButton, ErrorNote, Field, LoadMore, Money } from "../ui";

/** The largest file that the service reads. */
const MAX_BYTES = 10 * 1024 * 1024;
/** Rows shown at first, and added each time the end of the table comes into view. */
const PART = 200;
const COLUMNS = ["Date", "Account", "Amount", "Type", "Category", "Payee", "Note", "Tags", "Group"];

type Show = "all" | "errors" | "duplicates" | "new";
type Row = ImportCheck["rows"][number];
type Missing = ImportCheck["missingAccounts"][number];
const CURRENCIES: Currency[] = ["EUR", "USD", "RUB"];

/** A chosen file, read as text. */
interface Chosen {
  name: string;
  content: string;
}

/** Whether a text is MT940: one of its first five lines with text starts with `:20:`. */
export function isMt940(text: string): boolean {
  return text
    .replace(/^\uFEFF/, "")
    .split(/\r?\n/)
    .filter((line) => line.trim() !== "")
    .slice(0, 5)
    .some((line) => line.trimStart().startsWith(":20:"));
}

/**
 * Reads a file as UTF-8. A bank statement in MT940 may also be in Windows-1252, as banks write
 * them. Other text in another encoding is refused instead of guessed.
 */
export function readText(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("The file cannot be read. Choose it again."));
    reader.onload = () => {
      const bytes = reader.result as ArrayBuffer;
      try {
        resolve(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
      } catch {
        const text = new TextDecoder("windows-1252").decode(bytes);
        if (isMt940(text)) {
          resolve(text);
          return;
        }
        reject(
          new Error(
            "This file is not UTF-8 text. Save it as “CSV UTF-8” in the spreadsheet and choose it again.",
          ),
        );
      }
    };
    reader.readAsArrayBuffer(file);
  });
}

/** A value of the CSV format, in double quotes when it has a comma, a quote or a line break. */
function quoted(value: string): string {
  return /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
}

/** The rows of a check in the app's CSV format, without the duplicates that are skipped. */
export function csvOf(checked: ImportCheck): string {
  const rows = checked.rows.filter((row) => !row.duplicate || row.included);
  const lines = [COLUMNS.join(","), ...rows.map((row) => row.values.map(quoted).join(","))];
  return `${lines.join("\n")}\n`;
}

/** The name of a statement with `.csv` in place of its extension. */
function csvName(name: string): string {
  return `${name.replace(/\.[^./\\]*$/, "")}.csv`;
}

function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

async function checkFile(file: ImportFile): Promise<ImportCheck> {
  return call(client.POST("/api/v1/imports/check", { body: file }));
}

/** Either the import, or the new check when the data changed since the last one. */
type Outcome = { imported: ImportResult } | { changed: ImportCheck };

async function importFile(file: ImportFile & { fingerprint: string }): Promise<Outcome> {
  let result;
  try {
    result = await client.POST("/api/v1/imports", { body: file });
  } catch {
    throw new ApiError("offline", "The server cannot be reached. Check that you are at home.");
  }
  if (result.response.status === 409) {
    return { changed: result.error as unknown as ImportCheck };
  }
  // Any other refusal has the usual error body.
  return { imported: await call(Promise.resolve(result as Result<ImportResult>)) };
}

/** Choosing a file, its check, the import, and the earlier imports. */
export function ImportScreen() {
  const { search } = useLocation();
  const back = { pathname: "/transactions", search };
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [include, setInclude] = useState<number[]>([]);
  const [checked, setChecked] = useState<ImportCheck | null>(null);
  const [problem, setProblem] = useState<Error | null>(null);
  const [changed, setChanged] = useState(false);
  const [done, setDone] = useState<ImportResult | null>(null);
  const [busy, setBusy] = useState(false);

  const check = async (file: Chosen, lines: number[]) => {
    setBusy(true);
    setProblem(null);
    try {
      setChecked(await checkFile({ fileName: file.name, content: file.content, include: lines }));
    } catch (error) {
      setChecked(null);
      setProblem(error as Error);
    } finally {
      setBusy(false);
    }
  };

  const choose = async (file: File | undefined) => {
    setDone(null);
    setChanged(false);
    setChecked(null);
    setInclude([]);
    setProblem(null);
    if (!file) {
      setChosen(null);
      return;
    }
    if (file.size > MAX_BYTES) {
      setChosen(null);
      setProblem(new Error("A file can have at most 10 MB. Split it into parts by date."));
      return;
    }
    try {
      const read = { name: file.name, content: await readText(file) };
      setChosen(read);
      await check(read, []);
    } catch (error) {
      setChosen(null);
      setProblem(error as Error);
    }
  };

  const toggle = async (lines: number[], on: boolean) => {
    const next = on
      ? [...include, ...lines.filter((line) => !include.includes(line))]
      : include.filter((line) => !lines.includes(line));
    setInclude(next);
    setChanged(false);
    if (chosen) {
      await check(chosen, next);
    }
  };

  const save = useChange(importFile, (outcome) => {
    if ("changed" in outcome) {
      setChecked(outcome.changed);
      setChanged(true);
    } else {
      setDone(outcome.imported);
      setChosen(null);
      setChecked(null);
      setInclude([]);
    }
  });

  return (
    <div className="import stack">
      <div className="title">
        <h1>Import</h1>
        <Link to={back}>Back to transactions</Link>
      </div>
      <Choose busy={busy || save.isPending} onChoose={choose} />
      {done && (
        <p className="done" role="status">
          Imported {count(done.transactions)}. <Link to={back}>See the transactions</Link>
        </p>
      )}
      <ErrorNote error={problem} />
      {busy && !checked && <p className="loading">Checking…</p>}
      {checked && chosen && (
        <Checked
          checked={checked}
          busy={busy || save.isPending}
          changed={changed}
          onToggle={toggle}
          onAccountCreated={() => check(chosen, include)}
          onImport={() =>
            save.mutate({
              fileName: chosen.name,
              content: chosen.content,
              include,
              fingerprint: checked.fingerprint,
            })
          }
        />
      )}
      <ErrorNote error={save.error} />
      <Imports />
    </div>
  );
}

function count(transactions: number) {
  return transactions === 1 ? "1 transaction" : `${transactions} transactions`;
}

function Choose(props: { busy: boolean; onChoose: (file: File | undefined) => void }) {
  const id = useId();
  return (
    <div className="choose">
      <label htmlFor={id}>File to import</label>
      <input
        id={id}
        type="file"
        accept=".csv,text/csv,.sta,.940,.mt940,.txt"
        disabled={props.busy}
        onChange={(event) => {
          props.onChoose(event.target.files?.[0]);
          // The same file can be chosen again after it was corrected.
          event.target.value = "";
        }}
      />
      <p className="hint">
        A CSV file in the app’s own format, with the columns Date, Account, Amount and Type, and
        optionally Category, Payee, Note, Tags and Group. Or a statement in MT940 from ABN AMRO. The
        project’s docs/import.md describes both.
      </p>
    </div>
  );
}

function Checked(props: {
  checked: ImportCheck;
  busy: boolean;
  changed: boolean;
  onToggle: (lines: number[], on: boolean) => void;
  onImport: () => void;
  onAccountCreated: () => void;
}) {
  const { checked } = props;
  const rows = checked.rows.length;
  const statement = checked.format === "mt940";
  return (
    <section className="checked" aria-label="Check of the file">
      <h2>
        {checked.fileName}{" "}
        <small>
          {rows === 1 ? "1 row" : `${rows} rows`}
          {checked.firstDate &&
            checked.lastDate &&
            `, ${formatDate(checked.firstDate)} to ${formatDate(checked.lastDate)}`}
        </small>
      </h2>
      {props.changed && (
        <p className="error" role="alert">
          The data changed since the check, so nothing was imported. This is the new check. Look at
          it and import again.
        </p>
      )}
      {checked.errors > 0 && (
        <p className="error" role="alert">
          {checked.errors === 1 ? "1 row has an error" : `${checked.errors} rows have errors`}.
          {statement
            ? " Nothing can be imported until they are solved. Create the missing accounts below, or save the rows as CSV, correct them and choose that file."
            : " Nothing can be imported until the file is corrected. Correct it and choose it again."}
        </p>
      )}
      {(checked.errors === 0 || statement) && (
        <div className="actions">
          {checked.errors === 0 && (
            <button
              type="button"
              className="primary"
              disabled={props.busy || checked.transactions === 0}
              onClick={props.onImport}
            >
              {props.busy ? "Importing…" : `Import ${count(checked.transactions)}`}
            </button>
          )}
          {statement && (
            <button
              type="button"
              disabled={props.busy}
              onClick={() => download(csvName(checked.fileName), csvOf(checked))}
            >
              Save as CSV
            </button>
          )}
          {checked.errors === 0 && checked.transactions === 0 && (
            <span className="hint">Everything in the file is a possible duplicate.</span>
          )}
        </div>
      )}
      {checked.duplicates > 0 && (
        <p className="hint">
          {checked.duplicates === 1
            ? "1 transaction is a possible duplicate of what is already there. It is skipped unless you include it."
            : `${checked.duplicates} transactions are possible duplicates of what is already there. They are skipped unless you include them.`}
        </p>
      )}
      <MissingAccounts missing={checked.missingAccounts} onCreated={props.onAccountCreated} />
      <Summary checked={checked} />
      <NewNames checked={checked} />
      <Rows checked={checked} busy={props.busy} onToggle={props.onToggle} />
    </section>
  );
}

/**
 * Accounts that the file names but that do not exist, each of which the user can create. For a
 * statement, the number can also be given to an account that exists.
 */
function MissingAccounts(props: { missing: Missing[]; onCreated: () => void }) {
  const [open, setOpen] = useState<{ name: string; use: boolean } | null>(null);
  if (props.missing.length === 0) {
    return null;
  }
  const numbers = props.missing.every((missing) => missing.number);
  const done = () => {
    setOpen(null);
    props.onCreated();
  };
  return (
    <section className="missing" aria-labelledby="missing-accounts">
      <h3 id="missing-accounts">Accounts that are not in the app</h3>
      <p className="hint">
        {numbers
          ? "No account has the number of these statements. Create an account with the number, or give the number to an account that exists."
          : "Create each account here, or correct its name in the file and choose the file again."}
      </p>
      <ul className="rows">
        {props.missing.map((missing) => {
          const shown = open?.name === missing.name;
          return (
            <li key={missing.name}>
              <div className="row">
                <span className="name">
                  {missing.number ? `Number ${missing.number}` : missing.name}
                  <small>
                    {missing.currency && `${missing.currency}, `}
                    {missing.rows === 1 ? "1 row" : `${missing.rows} rows`}
                    {missing.firstDate && `, from ${formatDate(missing.firstDate)}`}
                  </small>
                </span>
                {!shown && (
                  <span className="row-actions">
                    <button
                      type="button"
                      onClick={() => setOpen({ name: missing.name, use: false })}
                    >
                      Create account
                    </button>
                    {missing.number && (
                      <button
                        type="button"
                        onClick={() => setOpen({ name: missing.name, use: true })}
                      >
                        Use for an account
                      </button>
                    )}
                  </span>
                )}
              </div>
              {shown && !open.use && (
                <NewAccount missing={missing} onCancel={() => setOpen(null)} onCreated={done} />
              )}
              {shown && open.use && missing.number && (
                <UseAccount
                  number={missing.number}
                  currency={missing.currency ?? "EUR"}
                  onCancel={() => setOpen(null)}
                  onDone={done}
                />
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** Gives the number of a statement to an account in its currency that has no number. */
function UseAccount(props: {
  number: string;
  currency: Currency;
  onCancel: () => void;
  onDone: () => void;
}) {
  const { lists, error } = useLists();
  const offered = (lists?.accounts ?? []).filter(
    (a) => a.currency === props.currency && !a.bankNumber && !a.archived,
  );
  const [chosen, setChosen] = useState<number | null>(null);
  const account = offered.find((a) => a.id === chosen) ?? offered[0];
  const save = useChange(
    (id: number) => {
      const version = offered.find((a) => a.id === id)!.version;
      return call(
        client.PATCH("/api/v1/accounts/{id}", {
          params: { path: { id }, query: { version } },
          body: { bankNumber: props.number },
        }),
      );
    },
    props.onDone,
  );
  return (
    <form
      className="new-account"
      aria-label={`Number ${props.number} for an account`}
      onSubmit={(event) => {
        event.preventDefault();
        if (account) save.mutate(account.id);
      }}
    >
      {lists && offered.length === 0 ? (
        <p className="hint">Every account in {props.currency} already has a number.</p>
      ) : (
        <Field label="Account">
          {(control) => (
            <select
              {...control}
              value={account?.id ?? ""}
              onChange={(event) => setChosen(Number(event.target.value))}
            >
              {offered.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>
          )}
        </Field>
      )}
      <ErrorNote error={save.error ?? error} />
      <div className="actions">
        <button type="submit" className="primary" disabled={!account || save.isPending}>
          Give it the number
        </button>
        <button type="button" className="quiet" onClick={props.onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

/**
 * For a CSV file, the name comes from the file and the rest the user chooses. For a statement,
 * the number, the currency and the opening balance come from it, and the user names the account.
 */
function NewAccount(props: { missing: Missing; onCancel: () => void; onCreated: () => void }) {
  const { number } = props.missing;
  const [name, setName] = useState(number ? "" : props.missing.name);
  const [type, setType] = useState<AccountType>("onBudget");
  const [currency, setCurrency] = useState<Currency>(props.missing.currency ?? "EUR");
  const [opening, setOpening] = useState(props.missing.openingBalance ?? "0.00");
  const [openingDate, setOpeningDate] = useState(props.missing.firstDate ?? today());
  const parsed = parseAmount(opening, true);
  const save = useChange(
    (openingBalance: string) =>
      call(
        client.POST("/api/v1/accounts", {
          body: number
            ? { name, currency, type, openingBalance, openingDate, bankNumber: number }
            : { name, currency, type, openingBalance, openingDate },
        }),
      ),
    props.onCreated,
  );
  return (
    <form
      className="new-account"
      aria-label={`New account ${number ?? name}`}
      onSubmit={(event) => {
        event.preventDefault();
        if (parsed !== null) save.mutate(parsed);
      }}
    >
      {number && (
        <Field label="Name">
          {(control) => (
            <input
              {...control}
              required
              autoFocus
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          )}
        </Field>
      )}
      <div className="pair">
        <Field label="Type">
          {(control) => (
            <select
              {...control}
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
              disabled={Boolean(number)}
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
      <div className="pair">
        <AmountField
          label="Opening balance"
          value={opening}
          onChange={setOpening}
          parsed={parsed}
          currency={currency}
          hint={
            number
              ? "The bank’s balance before the first statement of the file."
              : "The balance before the first row of the file. Use a minus for money you owe."
          }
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
      <ErrorNote error={save.error} />
      <div className="actions">
        <button type="submit" className="primary" disabled={parsed === null || save.isPending}>
          {number ? "Create account" : `Create ${name}`}
        </button>
        <button type="button" className="quiet" onClick={props.onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

function Summary({ checked }: { checked: ImportCheck }) {
  if (checked.accounts.length === 0) {
    return null;
  }
  const money = (amount: string, currency: Currency) => (
    <Money amount={amount} currency={currency} />
  );
  const banks = checked.accounts.some((a) => a.bank);
  return (
    <div className="wide-table">
      <table className="import-summary">
        <caption>Per account</caption>
        <thead>
          <tr>
            <th scope="col">Account</th>
            <th scope="col">Transactions</th>
            <th scope="col">Income</th>
            <th scope="col">Expenses</th>
            <th scope="col">Refunds</th>
            <th scope="col">Transfers</th>
            <th scope="col">Values</th>
            <th scope="col">Balance now</th>
            <th scope="col">After the import</th>
            {banks && <th scope="col">At the bank</th>}
          </tr>
        </thead>
        <tbody>
          {checked.accounts.map((a) => (
            <tr key={a.accountId}>
              <th scope="row">{a.name}</th>
              <td>{a.transactions}</td>
              <td>{money(a.income, a.currency)}</td>
              <td>{money(a.expenses, a.currency)}</td>
              <td>{money(a.refunds, a.currency)}</td>
              <td>{money(a.transfers, a.currency)}</td>
              <td>{money(a.values, a.currency)}</td>
              <td>{money(a.balanceNow, a.currency)}</td>
              <td>{money(a.balanceAfter, a.currency)}</td>
              {banks && (
                <td>
                  {a.bank && (
                    <>
                      {money(a.bank.balance, a.currency)}
                      <small>on {formatDate(a.bank.date)}</small>
                      {a.bank.difference === "0.00" ? (
                        <small className="matches">matches the bank</small>
                      ) : (
                        <small className="problem">
                          The app has {money(a.bank.appBalance, a.currency)} then, a difference
                          of {money(a.bank.difference, a.currency)}
                        </small>
                      )}
                    </>
                  )}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function NewNames({ checked }: { checked: ImportCheck }) {
  const { newCategories, newTags } = checked;
  if (newCategories.length === 0 && newTags.length === 0) {
    return null;
  }
  const list = (title: string, names: ReactNode[]) =>
    names.length > 0 && (
      <div>
        <h3>{title}</h3>
        <ul className="names">{names}</ul>
      </div>
    );
  return (
    <div className="new-names">
      {list(
        "New categories",
        newCategories.map((c) => (
          <li key={`${c.type} ${c.name}`}>
            {c.name} <small>{c.type}</small>
          </li>
        )),
      )}
      {list(
        "New tags",
        newTags.map((t) => <li key={t}>{t}</li>),
      )}
    </div>
  );
}

const SHOWN: Record<Show, (row: Row) => boolean> = {
  all: () => true,
  errors: (row) => row.errors.length > 0,
  duplicates: (row) => row.duplicate,
  new: (row) => row.newNames,
};

function Rows(props: {
  checked: ImportCheck;
  busy: boolean;
  onToggle: (lines: number[], on: boolean) => void;
}) {
  const { rows, accounts } = props.checked;
  const [show, setShow] = useState<Show>("all");
  const [account, setAccount] = useState<number | null>(null);
  const [limit, setLimit] = useState(PART);
  const shown = useMemo(
    () => rows.filter((row) => SHOWN[show](row) && (account === null || row.accountId === account)),
    [rows, show, account],
  );
  /** The rows of each group, so that a whole split or transfer is included at once. */
  const unit = (row: Row) => {
    const group = row.values[8];
    return group ? rows.filter((r) => r.values[8] === group).map((r) => r.line) : [row.line];
  };
  const showId = useId();
  const accountId = useId();
  return (
    <div className="stack">
      <div className="filters">
        <label htmlFor={showId}>Show</label>
        <select
          id={showId}
          value={show}
          onChange={(event) => {
            setShow(event.target.value as Show);
            setLimit(PART);
          }}
        >
          <option value="all">All rows</option>
          <option value="errors">Rows with errors</option>
          <option value="duplicates">Possible duplicates</option>
          <option value="new">New categories or tags</option>
        </select>
        <label htmlFor={accountId}>Account</label>
        <select
          id={accountId}
          value={account ?? ""}
          onChange={(event) => {
            setAccount(event.target.value ? Number(event.target.value) : null);
            setLimit(PART);
          }}
        >
          <option value="">All accounts</option>
          {accounts.map((a) => (
            <option key={a.accountId} value={a.accountId}>
              {a.name}
            </option>
          ))}
        </select>
        <span className="hint">
          {shown.length === rows.length ? "" : `${shown.length} of ${rows.length} rows`}
        </span>
      </div>
      {shown.length === 0 ? (
        <p className="empty">No rows to show.</p>
      ) : (
        <div className="wide-table">
          <table className="import-rows">
            <caption>Rows of the file</caption>
            <thead>
              <tr>
                <th scope="col">Line</th>
                {COLUMNS.map((column) => (
                  <th key={column} scope="col">
                    {column}
                  </th>
                ))}
                <th scope="col">Import</th>
              </tr>
            </thead>
            <tbody>
              {/* An added side of a transfer shares the line of its entry. */}
              {shown.slice(0, limit).map((row, at) => (
                <RowOfFile
                  key={at}
                  row={row}
                  busy={props.busy}
                  onToggle={(on) => props.onToggle(unit(row), on)}
                />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {shown.length > limit && (
        <LoadMore busy={false} error={null} onLoad={() => setLimit((limit) => limit + PART)} />
      )}
    </div>
  );
}

function RowOfFile(props: { row: Row; busy: boolean; onToggle: (on: boolean) => void }) {
  const { row } = props;
  const status = row.errors.length > 0 ? "error" : row.duplicate ? "duplicate" : undefined;
  return (
    <tr data-status={status}>
      <th scope="row">{row.line}</th>
      {COLUMNS.map((column, index) => {
        const errors = row.errors.filter((e) => e.column === column);
        const value = row.values[index] ?? "";
        const recorded = column === "Amount" && row.recorded != null;
        return (
          <td key={column} data-bad={errors.length > 0 || undefined}>
            <span className="value">{value}</span>
            {recorded && <small className="recorded">records {row.recorded}</small>}
            {errors.map((e) => (
              <small key={e.message} className="problem">
                {e.message}
              </small>
            ))}
          </td>
        );
      })}
      <td>
        {row.duplicate ? (
          <label className="check">
            <input
              type="checkbox"
              checked={row.included}
              disabled={props.busy}
              onChange={(event) => props.onToggle(event.target.checked)}
            />
            <span>{row.included ? "Included" : "Possible duplicate"}</span>
          </label>
        ) : row.newNames ? (
          <small>new names</small>
        ) : null}
        {row.added && <small className="added">added: other side of the transfer</small>}
      </td>
    </tr>
  );
}

function Imports() {
  const imports = useQuery({
    queryKey: ["imports"],
    queryFn: () => call(client.GET("/api/v1/imports")),
  });
  const undo = useChange((id: number) =>
    call(client.DELETE("/api/v1/imports/{id}", { params: { path: { id } } })),
  );
  if (!imports.data || imports.data.length === 0) {
    return <ErrorNote error={imports.error} />;
  }
  const when = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
  return (
    <section aria-labelledby="imports">
      <h2 id="imports">Earlier imports</h2>
      <ul className="rows">
        {imports.data.map((i) => {
          const changed =
            i.changed === 0
              ? ""
              : i.changed === 1
                ? " 1 of them was changed after the import."
                : ` ${i.changed} of them were changed after the import.`;
          return (
            <li key={i.id} className="row">
              <span className="name">
                {i.fileName}
                <small>
                  {i.createdBy}, {when.format(new Date(i.createdAt))}, {count(i.transactions)}
                </small>
              </span>
              <ConfirmButton
                label="Undo"
                question={`Undo this import and delete its ${count(i.transactions)}?${changed}`}
                disabled={undo.isPending}
                onConfirm={() => undo.mutate(i.id)}
              />
            </li>
          );
        })}
      </ul>
      <ErrorNote error={undo.error} />
    </section>
  );
}
