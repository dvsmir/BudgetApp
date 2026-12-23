import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import {
  type AccountType,
  ApiError,
  call,
  type Category,
  type CategoryType,
  client,
  type Currency,
  type ImportCheck,
  type ImportFile,
  type ImportResult,
  type Result,
  type Reason,
  type RowChange,
} from "../api";
import { type Lists, useChange, useLists } from "../data";
import { formatDate, today } from "../dates";
import { useKeep } from "../keep";
import { parseAmount } from "../money";
import { CategoryPicker, KindTabs, type NamedCategory, TagPicker } from "../pickers";
import { REASONS, reasonName } from "../reasons";
import { AmountField, ConfirmButton, download, ErrorNote, Field, LoadMore, Money } from "../ui";

/** The largest file that the service reads. */
const MAX_BYTES = 10 * 1024 * 1024;
/** Rows shown at first, and added each time the end of the table comes into view. */
const PART = 200;
const COLUMNS = ["Date", "Account", "Amount", "Type", "Category", "Payee", "Note", "Tags", "Group"];

type Show = "all" | "errors" | "duplicates" | "new";

/** Which rows the table shows, and which row the user goes to. */
interface View {
  show: Show;
  /** The account the rows are limited to, or none for all accounts. */
  account: number | null;
  /** How many of the rows that fit are shown. */
  limit: number;
  /** The line of the row whose editor is open. */
  open: number | null;
  /** The line to bring into view and focus after the next render. */
  target: number | null;
}

const ALL_ROWS: View = { show: "all", account: null, limit: PART, open: null, target: null };
/** Line numbers that the message about errors lists before "and N more". */
const LISTED_LINES = 10;
type Row = ImportCheck["rows"][number];
type Missing = ImportCheck["missingAccounts"][number];

/** What solves the errors of a statement: categories and accounts on the page, the rest in CSV. */
function statementFixes(checked: ImportCheck): string {
  const toSort = checked.rows.some((row) =>
    row.errors.some((e) => e.column === "Category" && row.values[4] === ""),
  );
  const fixes = [
    toSort && "choose a category for each row without one",
    checked.missingAccounts.length > 0 && "create the missing accounts below",
  ].filter((fix): fix is string => typeof fix === "string");
  const csv = "save the rows as CSV, correct them and choose that file.";
  if (fixes.length === 0) return csv.charAt(0).toUpperCase() + csv.slice(1);
  const first = fixes.join(", and ");
  return `${first.charAt(0).toUpperCase()}${first.slice(1)}, or ${csv}`;
}

const CURRENCIES: Currency[] = ["EUR", "USD", "RUB"];

/** A chosen file, read as text. */
interface Chosen {
  name: string;
  content: string;
}

/** The category and tags chosen for rows, by line. */
type Changes = Map<number, RowChange>;

/** What a check is asked for. Each one gets a number, so that only the newest is shown. */
interface Job {
  file: Chosen;
  include: number[];
  changes: Changes;
  number: number;
}

const COLUMN = { type: 3, category: 4, payee: 5, note: 6, tags: 7, group: 8 } as const;

/** The type of a value change row for each reason, as the column Type writes it. */
const TYPE_OF: Record<Reason, string> = {
  interest: "interest",
  dividend: "dividend",
  costs: "costs",
  market: "change",
};

/** The reason of a value change row: the change, or else its own type. */
function reasonOf(row: Row, changes: Changes): Reason {
  const change = changes.get(row.line)?.reason;
  if (change) return change;
  const type = (row.values[COLUMN.type] ?? "").trim().toLowerCase();
  return (Object.keys(TYPE_OF) as Reason[]).find((r) => TYPE_OF[r] === type) ?? "market";
}

/** A dividend is only offered where the check says it fits: for money in. */
const fitsReason = (row: Row, reason: Reason) => reason !== "dividend" || row.dividendFits;

/** The tags of a row, as its values have them. */
function tagsOf(row: Row): string[] {
  return (row.values[COLUMN.tags] ?? "")
    .split(";")
    .map((tag) => tag.trim())
    .filter((tag) => tag !== "");
}

/** The category of a row, as its values have them. Income has an income category. */
function categoryOf(row: Row): NamedCategory | null {
  const name = (row.values[COLUMN.category] ?? "").trim();
  const type = (row.values[COLUMN.type] ?? "").trim().toLowerCase() === "income";
  return name === "" ? null : { name, type: type ? "income" : "expense" };
}

/** What the user chose for a row: the change, or else the row's own values. */
function stateOf(row: Row, changes: Changes): { category: NamedCategory | null; tags: string[] } {
  const change = changes.get(row.line);
  if (change) {
    return { category: change.category ?? null, tags: change.tags ?? [] };
  }
  return { category: categoryOf(row), tags: tagsOf(row) };
}

/** Whether a row with this state has tags: expenses and refunds do. */
function hasTags(row: Row, category: NamedCategory | null): boolean {
  if (row.categoryChoice === "both") {
    const refund = row.values[COLUMN.type]?.toLowerCase() === "refund";
    return category ? category.type === "expense" : refund;
  }
  return row.categoryChoice === "expense";
}

/** The changes of a request. A file without changes is sent as before there were any. */
function sent(changes: Changes): { changes?: RowChange[] } {
  return changes.size > 0 ? { changes: [...changes.values()] } : {};
}

const sameName = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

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
  const [changes, setChanges] = useState<Changes>(new Map());
  /** Another file that the user chose while this one has changes. */
  const [asking, setAsking] = useState<File | null>(null);
  const { question } = useKeep(changes.size > 0, "The changes of this file are not imported yet.");
  // One check runs at a time. Changes made meanwhile wait, and then only the newest state is sent.
  const asked = useRef(0);
  const running = useRef(false);
  const waiting = useRef<Job | null>(null);

  const run = async (job: Job) => {
    running.current = true;
    setBusy(true);
    try {
      const answer = await checkFile({
        fileName: job.file.name,
        content: job.file.content,
        include: job.include,
        ...sent(job.changes),
      });
      if (job.number === asked.current) {
        setProblem(null);
        setChecked(answer);
      }
    } catch (error) {
      if (job.number === asked.current) {
        // A change that is refused keeps the rows that the user was looking at.
        if (job.changes.size === 0) setChecked(null);
        setProblem(error as Error);
      }
    } finally {
      running.current = false;
      const next = waiting.current;
      waiting.current = null;
      if (next) {
        void run(next);
      } else {
        setBusy(false);
      }
    }
  };

  const check = (file: Chosen, lines: number[], chosen: Changes) => {
    asked.current += 1;
    const job = { file, include: lines, changes: chosen, number: asked.current };
    if (running.current) {
      waiting.current = job;
      setBusy(true);
    } else {
      void run(job);
    }
  };

  const edit = (next: Changes) => {
    setChanges(next);
    setChanged(false);
    if (chosen) check(chosen, include, next);
  };

  const choose = async (file: File | undefined) => {
    setDone(null);
    setChanged(false);
    setChecked(null);
    setInclude([]);
    setChanges(new Map());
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
      check(read, [], new Map());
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
      check(chosen, next, changes);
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
      setChanges(new Map());
    }
  });

  return (
    <div className="import stack">
      <div className="title">
        <h1>Import</h1>
        <Link to={back}>Back to transactions</Link>
      </div>
      {question}
      <Choose
        busy={busy || save.isPending}
        onChoose={(file) => {
          if (changes.size === 0) {
            void choose(file);
          } else if (file) {
            setAsking(file);
          }
        }}
      />
      {asking && (
        <div className="question" role="group" aria-label="Changes that are not imported">
          <p>The changes of this file are not imported yet.</p>
          <button type="button" className="primary" autoFocus onClick={() => setAsking(null)}>
            Keep
          </button>
          <button
            type="button"
            className="danger"
            onClick={() => {
              setAsking(null);
              void choose(asking);
            }}
          >
            Discard
          </button>
        </div>
      )}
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
          changes={changes}
          onEdit={(edits) => {
            const next = new Map(changes);
            for (const change of edits) next.set(change.line, change);
            edit(next);
          }}
          onUndo={(lines) => {
            const next = new Map(changes);
            for (const line of lines ?? [...changes.keys()]) next.delete(line);
            edit(next);
          }}
          onRecheck={() => check(chosen, include, changes)}
          onAccountCreated={() => check(chosen, include, changes)}
          onImport={() =>
            save.mutate({
              fileName: chosen.name,
              content: chosen.content,
              include,
              ...sent(changes),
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

/** Changes of rows, and undoing them: of some lines, or of all without lines. */
interface Editing {
  changes: Changes;
  onEdit: (changes: RowChange[]) => void;
  onUndo: (lines?: number[]) => void;
  /** Checks the file again with the same changes, after something that it depends on changed. */
  onRecheck: () => void;
}

function Checked(props: {
  checked: ImportCheck;
  busy: boolean;
  changed: boolean;
  onToggle: (lines: number[], on: boolean) => void;
} & Editing & {
  onImport: () => void;
  onAccountCreated: () => void;
}) {
  const { checked } = props;
  const rows = checked.rows.length;
  const statement = checked.format === "mt940";
  const [view, setView] = useState<View>(ALL_ROWS);
  const lines = useMemo(() => linesWithErrors(checked.rows), [checked.rows]);
  const onlyErrors = view.show === "errors" && view.account === null;
  const goTo = (line: number) => setView((view) => viewOf(checked.rows, view, line));
  const onView = useCallback((next: Partial<View>) => setView((view) => ({ ...view, ...next })), []);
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
          {checked.errors === 1 ? "1 row has an error" : `${checked.errors} rows have errors`}
          {lines.length > 0 && <ErrorLines lines={lines} onGo={goTo} />}.
          {!onlyErrors && (
            <>
              {" "}
              <button
                type="button"
                className="bare go"
                onClick={() => setView({ ...ALL_ROWS, show: "errors" })}
              >
                Show only these
              </button>
              .
            </>
          )}
          {statement
            ? ` Nothing can be imported until they are solved. ${statementFixes(checked)}`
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
      <Rows
        checked={checked}
        view={view}
        onView={onView}
        busy={props.busy}
        onToggle={props.onToggle}
        statement={statement}
        changes={props.changes}
        onEdit={props.onEdit}
        onUndo={props.onUndo}
        onRecheck={props.onRecheck}
      />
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
            <th scope="col">Value updates</th>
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

/** The rows that the Show and Account filters let through. */
const shownOf = (rows: Row[], show: Show, account: number | null) =>
  rows.filter((row) => SHOWN[show](row) && (account === null || row.accountId === account));

/** The lines of the rows with errors, each once, in the order of the file. */
function linesWithErrors(rows: Row[]): number[] {
  const lines = new Set(rows.filter((row) => row.errors.length > 0).map((row) => row.line));
  return [...lines].sort((a, b) => a - b);
}

/**
 * The view that shows the row of a line: all rows of all accounts if the filters would hide it,
 * and enough rows to reach it. The editor of another row is closed.
 */
function viewOf(rows: Row[], view: View, line: number): View {
  const hidden = !shownOf(rows, view.show, view.account).some((row) => row.line === line);
  const show = hidden ? "all" : view.show;
  const account = hidden ? null : view.account;
  const at = shownOf(rows, show, account).findIndex((row) => row.line === line);
  const limit = Math.max(hidden ? PART : view.limit, Math.ceil((at + 1) / PART) * PART);
  return { show, account, limit, open: view.open === line ? line : null, target: line };
}

/** The id of the row header of a line, which the message about errors goes to. */
const lineId = (prefix: string, line: number) => `${prefix}-line-${line}`;

/** "lines 12, 450 and 803", each a button that goes to its row. */
function ErrorLines(props: { lines: number[]; onGo: (line: number) => void }) {
  const listed = props.lines.slice(0, LISTED_LINES);
  const more = props.lines.length - listed.length;
  return (
    <>
      {listed.length === 1 ? ": line " : ": lines "}
      {listed.map((line, at) => (
        <span key={line}>
          {at === 0 ? "" : at === listed.length - 1 && more === 0 ? " and " : ", "}
          <button
            type="button"
            className="bare go"
            aria-label={`Go to line ${line}`}
            onClick={() => props.onGo(line)}
          >
            {line}
          </button>
        </span>
      ))}
      {more > 0 && ` and ${more} more`}
    </>
  );
}

function Rows(
  props: {
    checked: ImportCheck;
    view: View;
    onView: (next: Partial<View>) => void;
    busy: boolean;
    statement: boolean;
    onToggle: (lines: number[], on: boolean) => void;
  } & Editing,
) {
  const { rows, accounts } = props.checked;
  const { changes, view, onView } = props;
  const { show, account, limit, open, target } = view;
  const shown = useMemo(() => shownOf(rows, show, account), [rows, show, account]);
  /** Where each line first is among the rows shown: only that row header can be gone to. */
  const first = useMemo(() => {
    const first = new Map<number, number>();
    shown.forEach((row, at) => first.has(row.line) || first.set(row.line, at));
    return first;
  }, [shown]);
  const prefix = useId();
  useEffect(() => {
    if (target === null) return;
    // Once, so that a later check does not move the page.
    onView({ target: null });
    const header = document.getElementById(lineId(prefix, target));
    header?.scrollIntoView?.({ block: "center" });
    header?.focus({ preventScroll: true });
  }, [target, prefix, onView]);
  const setOpen = (open: number | null) => onView({ open });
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
          onChange={(event) => onView({ show: event.target.value as Show, limit: PART })}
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
          onChange={(event) =>
            onView({ account: event.target.value ? Number(event.target.value) : null, limit: PART })
          }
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
        {changes.size > 0 && (
          <button type="button" onClick={() => props.onUndo()}>
            Undo all changes ({changes.size === 1 ? "1 row" : `${changes.size} rows`})
          </button>
        )}
        {props.busy && (
          <span className="hint checking" role="status">
            Checking…
          </span>
        )}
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
              {shown.slice(0, limit).map((row, at) => {
                const editing = open === row.line && !row.added;
                return (
                  <RowWithEditor
                    key={at}
                    editing={editing}
                    row={
                      <RowOfFile
                        row={row}
                        id={first.get(row.line) === at ? lineId(prefix, row.line) : undefined}
                        busy={props.busy}
                        changed={changes.has(row.line)}
                        editing={editing}
                        onOpen={() => setOpen(editing ? null : row.line)}
                        onToggle={(on) => props.onToggle(unit(row), on)}
                      />
                    }
                    editor={
                      <RowEditor
                        row={row}
                        rows={rows}
                        statement={props.statement}
                        changes={changes}
                        onEdit={props.onEdit}
                        onUndo={props.onUndo}
                        onRecheck={props.onRecheck}
                        onClose={() => setOpen(null)}
                      />
                    }
                  />
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {shown.length > limit && (
        <LoadMore busy={false} error={null} onLoad={() => onView({ limit: limit + PART })} />
      )}
    </div>
  );
}

function RowWithEditor(props: { row: ReactNode; editor: ReactNode; editing: boolean }) {
  return (
    <>
      {props.row}
      {props.editing && (
        <tr className="editor">
          <td colSpan={COLUMNS.length + 2}>{props.editor}</td>
        </tr>
      )}
    </>
  );
}

function RowOfFile(props: {
  row: Row;
  /** The id of the row header, for the first row of a line. */
  id: string | undefined;
  busy: boolean;
  /** Whether the user changed the row, also before the check of the change is back. */
  changed: boolean;
  editing: boolean;
  onOpen: () => void;
  onToggle: (on: boolean) => void;
}) {
  const { row } = props;
  const status = row.errors.length > 0 ? "error" : row.duplicate ? "duplicate" : undefined;
  const editable = row.categoryChoice != null && !row.added;
  // A value change has a reason, which is its type, instead of a category.
  const reasoned = editable && row.categoryChoice === "reason";
  const tagged = editable && !reasoned && hasTags(row, categoryOf(row));
  return (
    <tr data-status={status} data-changed={props.changed || undefined}>
      <th
        scope="row"
        id={props.id}
        tabIndex={props.id ? -1 : undefined}
        aria-label={status === "error" ? `${row.line}, has an error` : undefined}
      >
        {row.line}
        {/* Also for the text of the row, which a screen reader reads in the table. */}
        {status === "error" && (
          <span className="unseen" aria-hidden="true">
            , has an error
          </span>
        )}
      </th>
      {COLUMNS.map((column, index) => {
        const errors = row.errors.filter((e) => e.column === column);
        const value = row.values[index] ?? "";
        const recorded = column === "Amount" && row.recorded != null;
        const was = row.original?.[index];
        const differs = was != null && was !== value;
        const button =
          (column === "Category" && editable && !reasoned) ||
          (column === "Type" && reasoned) ||
          (column === "Tags" && tagged) ? (
            <button
              type="button"
              className="cell"
              aria-expanded={props.editing}
              aria-label={`${column} of line ${row.line}: ${value || "none"}`}
              onClick={props.onOpen}
            >
              {value || (column === "Tags" ? "Add tags" : "Choose")}
            </button>
          ) : null;
        return (
          <td
            key={column}
            data-bad={errors.length > 0 || undefined}
            data-changed={differs || undefined}
            title={differs ? `In the file: ${was || "none"}` : undefined}
          >
            {button ?? <span className="value">{value}</span>}
            {differs && <small className="was">in the file: {was || "none"}</small>}
            {column === "Category" && row.keyword && (
              <small className="by-keyword">by keyword “{row.keyword}”</small>
            )}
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

/** The rows that choosing a category for a row offers to change too: the same payee, no change. */
function samePayee(row: Row, rows: Row[], changes: Changes, category: NamedCategory): Row[] {
  if (!row.payeeKey) return [];
  return rows.filter((other) => {
    if (other === row || other.added || other.payeeKey !== row.payeeKey) return false;
    if (changes.has(other.line)) return false;
    // Money out cannot be income, and transfers have rules of their own.
    const fits =
      category.type === "income"
        ? other.categoryChoice === "both"
        : other.categoryChoice === "expense" || other.categoryChoice === "both";
    const now = categoryOf(other);
    const already = now !== null && now.type === category.type && sameName(now.name, category.name);
    return fits && !already;
  });
}

/** The rows that choosing a reason offers to change too: the same payee, no change, a fit. */
function samePayeeReason(row: Row, rows: Row[], changes: Changes, reason: Reason): Row[] {
  if (!row.payeeKey) return [];
  return rows.filter(
    (other) =>
      other !== row &&
      !other.added &&
      other.categoryChoice === "reason" &&
      other.payeeKey === row.payeeKey &&
      !changes.has(other.line) &&
      fitsReason(other, reason) &&
      reasonOf(other, changes) !== reason,
  );
}

/** The rows that one change of a transfer goes to: both of its sides that the file has. */
function sidesOf(row: Row, rows: Row[]): Row[] {
  const group = row.values[COLUMN.group];
  if (row.categoryChoice !== "transfer" || !group) return [row];
  return rows.filter(
    (other) =>
      !other.added && other.categoryChoice === "transfer" && other.values[COLUMN.group] === group,
  );
}

/**
 * The keyword that a payee offers: the payee without the digits, spaces and signs at its end,
 * such as "ALBERT HEIJN" from "ALBERT HEIJN 1391".
 */
export function keywordOfPayee(payee: string): string {
  return payee.replace(/[\s\p{N}\p{P}\p{S}]+$/u, "").trim();
}

/** Chooses the category and tags of a row, below it in the table. */
function RowEditor(
  props: { row: Row; rows: Row[]; statement: boolean; onClose: () => void } & Editing,
) {
  const { row, rows, changes } = props;
  const { lists, error } = useLists();
  const [offer, setOffer] = useState<{ category: NamedCategory; rows: Row[] } | null>(null);
  /** The category that a keyword can be added to, after the user chose it for this row. */
  const [keywordFor, setKeywordFor] = useState<NamedCategory | null>(null);
  const state = stateOf(row, changes);
  const file = row.original ?? row.values;
  const choice = row.categoryChoice;
  if (!choice) return null;
  if (choice === "reason") return <ReasonEditor {...props} />;
  const sides = sidesOf(row, rows);
  const changed = sides.some((side) => changes.has(side.line));

  const chooseCategory = (category: NamedCategory | null) => {
    const tags = category && hasTags(row, category) ? state.tags : [];
    props.onEdit(
      sides.map((side) => ({ line: side.line, category, tags: side === row ? tags : [] })),
    );
    const others = category ? samePayee(row, rows, changes, category) : [];
    setOffer(category && others.length > 0 ? { category, rows: others } : null);
    // Keywords sort money in and out of statements, not transfers.
    const sorted = props.statement && (choice === "expense" || choice === "both");
    setKeywordFor(sorted ? category : null);
  };
  const apply = (offered: { category: NamedCategory; rows: Row[] }) => {
    props.onEdit(
      offered.rows.map((other) => ({
        line: other.line,
        category: offered.category,
        tags: offered.category.type === "income" ? [] : tagsOf(other),
      })),
    );
    setOffer(null);
  };
  // What the user chose, written as the values of the row are.
  const chosen = {
    [COLUMN.category]: state.category?.name ?? "",
    [COLUMN.tags]: state.tags.join(";"),
  };
  const inFile = (index: typeof COLUMN.category | typeof COLUMN.tags, text: string) => {
    const was = file[index] ?? "";
    const differs = changed && !sameName(was, chosen[index]);
    return differs ? (
      <small className="was">
        {text} in the file: {was || "none"}
      </small>
    ) : null;
  };
  const payee = row.values[COLUMN.payee] || "this payee";
  const others = offer?.rows.length ?? 0;
  // Only a category that exists has keywords. A new one is created by the import.
  const owner =
    keywordFor &&
    lists?.categories.find((c) => c.type === keywordFor.type && sameName(c.name, keywordFor.name));

  return (
    <div
      className="row-editor"
      role="group"
      aria-label={`Line ${row.line}`}
      onKeyDown={(event) => {
        if (event.key === "Escape") props.onClose();
      }}
    >
      {lists ? (
        <Pickers
          lists={lists}
          row={row}
          state={state}
          onCategory={chooseCategory}
          onTags={(tags) => props.onEdit([{ line: row.line, category: state.category, tags }])}
        />
      ) : (
        <ErrorNote error={error} />
      )}
      {inFile(COLUMN.category, "Category")}
      {inFile(COLUMN.tags, "Tags")}
      {offer && (
        <div className="question" role="group" aria-label="Same payee">
          <p>
            Apply “{offer.category.name}” to{" "}
            {others === 1 ? "the other row" : `the ${others} other rows`} of {payee}?
          </p>
          <button type="button" className="primary" onClick={() => apply(offer)}>
            Apply
          </button>
          <button type="button" className="quiet" onClick={() => setOffer(null)}>
            No
          </button>
        </div>
      )}
      {owner && (
        <AddKeyword
          key={owner.id}
          category={owner}
          text={keywordOfPayee(row.values[COLUMN.payee] || row.values[COLUMN.note] || "")}
          onAdded={props.onRecheck}
          onClose={() => setKeywordFor(null)}
        />
      )}
      <div className="actions">
        <button type="button" className="primary" onClick={props.onClose}>
          Done
        </button>
        {changed && (
          <button
            type="button"
            onClick={() => {
              setOffer(null);
              setKeywordFor(null);
              props.onUndo(sides.map((side) => side.line));
            }}
          >
            Undo change
          </button>
        )}
      </div>
    </div>
  );
}

/** Adds a keyword to a category that the user chose for a row, and checks the file again. */
function AddKeyword(props: {
  category: Category;
  text: string;
  onAdded: () => void;
  onClose: () => void;
}) {
  const { category } = props;
  const [text, setText] = useState(props.text);
  const [added, setAdded] = useState<string | null>(null);
  const add = useChange(
    (keyword: string) =>
      call(
        client.PATCH("/api/v1/categories/{id}", {
          params: { path: { id: category.id }, query: { version: category.version } },
          body: { keywords: [...category.keywords, keyword] },
        }),
      ),
    (_, keyword) => {
      setAdded(keyword);
      props.onAdded();
    },
  );
  if (added) {
    return (
      <p className="keyword-added" role="status">
        “{added}” is a keyword of {category.name}. The file is checked again.
      </p>
    );
  }
  const refused = add.error instanceof ApiError && add.error.field === "keywords";
  return (
    <form
      className="add-keyword"
      aria-label="Add a keyword"
      onSubmit={(event) => {
        event.preventDefault();
        if (text.trim()) add.mutate(text.trim());
      }}
    >
      <Field
        label={`Keyword of ${category.name}`}
        hint="Rows of statements with a word in the payee or note that starts with it get this category."
      >
        {(control) => (
          <input
            {...control}
            value={text}
            autoComplete="off"
            spellCheck={false}
            aria-invalid={refused || undefined}
            onChange={(event) => setText(event.target.value)}
          />
        )}
      </Field>
      {refused && (
        <p className="problem" role="alert">
          {add.error!.message}
        </p>
      )}
      <ErrorNote error={refused ? null : add.error} />
      <div className="actions">
        <button type="submit" disabled={add.isPending || !text.trim()}>
          Add a keyword
        </button>
        <button type="button" className="quiet" onClick={props.onClose}>
          No
        </button>
      </div>
    </form>
  );
}

/** Chooses the reason of a value change row, which becomes its type. */
function ReasonEditor(props: { row: Row; rows: Row[]; onClose: () => void } & Editing) {
  const { row, rows, changes } = props;
  const [offer, setOffer] = useState<{ reason: Reason; rows: Row[] } | null>(null);
  const id = useId();
  const reason = reasonOf(row, changes);
  const changed = changes.has(row.line);
  const was = (row.original ?? row.values)[COLUMN.type] ?? "";
  const choose = (next: Reason) => {
    props.onEdit([{ line: row.line, reason: next }]);
    const others = samePayeeReason(row, rows, changes, next);
    setOffer(others.length > 0 ? { reason: next, rows: others } : null);
  };
  const apply = (offered: { reason: Reason; rows: Row[] }) => {
    props.onEdit(offered.rows.map((other) => ({ line: other.line, reason: offered.reason })));
    setOffer(null);
  };
  const payee = row.values[COLUMN.payee] || "this payee";
  const others = offer?.rows.length ?? 0;
  return (
    <div
      className="row-editor"
      role="group"
      aria-label={`Line ${row.line}`}
      onKeyDown={(event) => {
        if (event.key === "Escape") props.onClose();
      }}
    >
      <div className="field">
        <label htmlFor={id}>Reason</label>
        <select id={id} value={reason} onChange={(event) => choose(event.target.value as Reason)}>
          {REASONS.filter(([r]) => fitsReason(row, r)).map(([r, name]) => (
            <option key={r} value={r}>
              {name}
            </option>
          ))}
        </select>
        <p className="hint">A value change of a tracking account. A dividend is above zero.</p>
      </div>
      {changed && !sameName(was, TYPE_OF[reason]) && (
        <small className="was">Type in the file: {was || "none"}</small>
      )}
      {offer && (
        <div className="question" role="group" aria-label="Same payee">
          <p>
            Apply “{reasonName(offer.reason)}” to{" "}
            {others === 1 ? "the other row" : `the ${others} other rows`} of {payee}?
          </p>
          <button type="button" className="primary" onClick={() => apply(offer)}>
            Apply
          </button>
          <button type="button" className="quiet" onClick={() => setOffer(null)}>
            No
          </button>
        </div>
      )}
      <div className="actions">
        <button type="button" className="primary" onClick={props.onClose}>
          Done
        </button>
        {changed && (
          <button
            type="button"
            onClick={() => {
              setOffer(null);
              props.onUndo([row.line]);
            }}
          >
            Undo change
          </button>
        )}
      </div>
    </div>
  );
}

/** What money in can be. The type decides which categories are offered. */
const MONEY_IN = [
  { value: "income", label: "Income" },
  { value: "refund", label: "Refund" },
];

function Pickers(props: {
  lists: Lists;
  row: Row;
  state: { category: NamedCategory | null; tags: string[] };
  onCategory: (category: NamedCategory | null) => void;
  onTags: (tags: string[]) => void;
}) {
  const { row, state, lists } = props;
  const choice = row.categoryChoice;
  const moneyIn = choice === "both";
  /** The type chosen here, until a category is chosen for it: the row changes only then. */
  const [turned, setTurned] = useState<CategoryType | null>(null);
  const refund = row.values[COLUMN.type]?.trim().toLowerCase() === "refund";
  const type: CategoryType = moneyIn
    ? (turned ?? state.category?.type ?? (refund ? "expense" : "income"))
    : "expense";
  return (
    <>
      {moneyIn && (
        <KindTabs
          value={type === "income" ? "income" : "refund"}
          options={MONEY_IN}
          onChange={(kind) => setTurned(kind === "income" ? "income" : "expense")}
        />
      )}
      <CategoryPicker
        key={type}
        names
        label="Category"
        lists={lists}
        type={type}
        none={choice === "transfer" ? "No category" : undefined}
        hint={
          moneyIn && type === "expense"
            ? "Money back for an earlier expense, in the category of that expense."
            : undefined
        }
        value={state.category?.type === type ? state.category : null}
        onChange={(category) => {
          setTurned(category ? null : type);
          props.onCategory(category);
        }}
      />
      {type === "expense" && hasTags(row, state.category) && (
        <TagPicker names tags={lists.tags} value={state.tags} onChange={props.onTags} />
      )}
    </>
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
