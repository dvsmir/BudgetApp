import { keepPreviousData, useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Link, Outlet, useLocation, useSearchParams } from "react-router";
import { call, client, type Currency, type Entry, type FilterType, type Total } from "../api";
import { type Lists, nameOf, useChange, useLists } from "../data";
import { currentMonth, daysOf, formatDate, formatShortDate, shiftMonth } from "../dates";
import { CURRENCIES, isNegative } from "../money";
import { ExpenseOptions } from "../pickers";
import type { ListContext } from "../side";
import { ConfirmButton, ErrorNote, Field, Loading, Money, useWide } from "../ui";

interface Filter {
  text?: string;
  type?: FilterType;
  currency?: Currency;
  account?: number;
  category?: number;
  tag?: number;
  from?: string;
  to?: string;
}

const TYPES: { type: FilterType | undefined; name: string }[] = [
  { type: undefined, name: "All" },
  { type: "expense", name: "Expenses" },
  { type: "income", name: "Income" },
  { type: "refund", name: "Refunds" },
  { type: "transfer", name: "Transfers" },
];

/** The filter is part of the address, so it survives opening a form and going back. */
function useFilter(): [Filter, (change: Filter) => void] {
  const [search, setSearch] = useSearchParams();
  // An open form keeps what it got from the other one.
  const { state } = useLocation();
  const number = (name: string) => Number(search.get(name)) || undefined;
  const text = (name: string) => search.get(name) || undefined;
  const filter = {
    text: text("text"),
    type: TYPES.find(({ type }) => type === search.get("type"))?.type,
    currency: CURRENCIES.find((currency) => currency === search.get("currency")),
    account: number("account"),
    category: number("category"),
    tag: number("tag"),
    from: text("from"),
    to: text("to"),
  };
  // The address changes a moment later. A second change in that time must include the first one.
  const latest = useRef<Filter>(filter);
  useLayoutEffect(() => {
    latest.current = filter;
  }, [search.toString()]);
  const change = (change: Filter) => {
    latest.current = { ...latest.current, ...change };
    const next = Object.entries(latest.current).filter(([, value]) => value);
    setSearch(
      next.map(([name, value]) => [name, String(value)] as [string, string]),
      { replace: true, state },
    );
  };
  return [filter, change];
}

/** The list of everything that happened, with the form that the address asks for beside it. */
export function TransactionsScreen() {
  const { lists, error } = useLists();
  const [filter, setFilter] = useFilter();
  const { pathname, search } = useLocation();
  const open = pathname !== "/transactions";
  const remember = usePlace(open);
  const [message, tell] = useMessage();

  if (!lists) {
    return <Loading error={error} />;
  }
  if (lists.accounts.length === 0) {
    return (
      <>
        <h1>Transactions</h1>
        <p className="empty">
          Start by <Link to="/accounts/new">adding an account</Link>. Then every income, expense and
          transfer you add appears here.
        </p>
      </>
    );
  }
  return (
    <>
      <div role="status" aria-label="Saved" className="saved">
        {message && <span>{message}</span>}
      </div>
      <div className="beside">
        <div className="list stack" onClickCapture={remember}>
          <div className="title">
            <h1>Transactions</h1>
            <Link to={{ pathname: "/transactions/new", search }} className="button primary">
              Add
            </Link>
          </div>
          <Search filter={filter} onChange={setFilter} />
          <Filters lists={lists} filter={filter} onChange={setFilter} />
          <Found lists={lists} filter={filter} />
        </div>
        <Outlet context={{ tell } satisfies ListContext} />
      </div>
    </>
  );
}

/**
 * On a narrow screen the form takes the place of the list. Returns a function that remembers how
 * far the list is scrolled, and goes back there when the form closes.
 */
function usePlace(open: boolean): () => void {
  const wide = useWide();
  const place = useRef<number | null>(null);
  useLayoutEffect(() => {
    if (wide) {
      return;
    }
    if (open) {
      window.scrollTo(0, 0);
    } else if (place.current !== null) {
      window.scrollTo(0, place.current);
    }
  }, [open]);
  return () => {
    place.current = window.scrollY;
  };
}

/** A message that disappears by itself. */
function useMessage(): [string | null, (message: string) => void] {
  // An object, so that the same text twice starts the time again.
  const [message, setMessage] = useState<{ text: string } | null>(null);
  useEffect(() => {
    const timer = message && setTimeout(() => setMessage(null), 8000);
    return () => {
      if (timer) clearTimeout(timer);
    };
  }, [message]);
  return [message?.text ?? null, (text) => setMessage({ text })];
}

function Search(props: { filter: Filter; onChange: (change: Filter) => void }) {
  const { filter, onChange } = props;
  const current = filter.text ?? "";
  const [text, setText] = useState(current);
  // What this field put into the address. Anything else came from a button or a link.
  const sent = useRef(current);
  const change = useRef(onChange);
  useEffect(() => {
    change.current = onChange;
  });
  useEffect(() => {
    if (current !== sent.current) {
      sent.current = current;
      setText(current);
    }
  }, [current]);
  useEffect(() => {
    if (text.trim() === sent.current) {
      return;
    }
    const timer = setTimeout(() => {
      sent.current = text.trim();
      change.current({ text: sent.current || undefined });
    }, 250);
    return () => clearTimeout(timer);
  }, [text]);
  return (
    <div className="search">
      <input
        type="search"
        aria-label="Search transactions"
        placeholder="Search"
        maxLength={100}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <div role="group" aria-label="Type">
        {TYPES.map(({ type, name }) => (
          <button
            key={name}
            type="button"
            aria-pressed={filter.type === type}
            onClick={() => onChange({ type })}
          >
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Totals and entries. While another filter is loading, the ones before stay visible. */
function Found({ lists, filter }: { lists: Lists; filter: Filter }) {
  const entries = useInfiniteQuery({
    queryKey: ["transactions", filter],
    queryFn: ({ pageParam }) =>
      call(
        client.GET("/api/v1/transactions", {
          params: { query: { ...filter, cursor: pageParam } },
        }),
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) => page.nextCursor ?? undefined,
    placeholderData: keepPreviousData,
  });
  const summary = useQuery({
    queryKey: ["summary", filter],
    queryFn: () => call(client.GET("/api/v1/summary", { params: { query: filter } })),
    placeholderData: keepPreviousData,
  });
  const pages = entries.data?.pages.flatMap((page) => page.entries);
  return (
    <>
      {summary.data ? <Totals totals={summary.data} /> : <Loading error={summary.error} />}
      {pages ? <EntryList entries={pages} lists={lists} /> : <Loading error={entries.error} />}
      {entries.hasNextPage && !entries.isPlaceholderData && (
        <LoadMore
          busy={entries.isFetchingNextPage}
          error={entries.error}
          onLoad={() => void entries.fetchNextPage()}
        />
      )}
    </>
  );
}

function Filters(props: { lists: Lists; filter: Filter; onChange: (change: Filter) => void }) {
  const { lists, filter, onChange } = props;
  // The text and the type are always visible above.
  const { text: search, type, ...others } = filter;
  const count = Object.values(others).filter(Boolean).length;
  const choice = (
    label: string,
    name: "account" | "category" | "tag",
    options: ReactNode,
  ) => (
    <Field label={label}>
      {(control) => (
        <select
          {...control}
          value={filter[name] ?? ""}
          onChange={(event) => onChange({ [name]: Number(event.target.value) || undefined })}
        >
          <option value="">All</option>
          {options}
        </select>
      )}
    </Field>
  );
  const text = (item: { name: string; archived: boolean }) =>
    item.archived ? `${item.name} (archived)` : item.name;
  const option = (item: { id: number; name: string; archived: boolean }) => (
    <option key={item.id} value={item.id}>
      {text(item)}
    </option>
  );
  const income = lists.categories.filter((category) => category.type === "income");
  return (
    <details className="filters" open={count > 0 || undefined}>
      <summary>Filter{count > 0 && ` (${count})`}</summary>
      <div className="presets">
        <button type="button" onClick={() => onChange(daysOf(currentMonth()))}>
          This month
        </button>
        <button type="button" onClick={() => onChange(daysOf(shiftMonth(currentMonth(), -1)))}>
          Last month
        </button>
        <button
          type="button"
          className="quiet"
          disabled={count === 0 && !search && !type}
          onClick={() =>
            onChange({
              text: undefined,
              type: undefined,
              currency: undefined,
              account: undefined,
              category: undefined,
              tag: undefined,
              from: undefined,
              to: undefined,
            })
          }
        >
          Show all
        </button>
      </div>
      <div className="grid">
        {choice("Account", "account", lists.accounts.map(option))}
        {choice(
          "Category",
          "category",
          <>
            <ExpenseOptions lists={lists} include={() => true} text={text} />
            {income.length > 0 && <optgroup label="Income">{income.map(option)}</optgroup>}
          </>,
        )}
        {choice("Tag", "tag", lists.tags.map(option))}
        <Field label="Currency">
          {(control) => (
            <select
              {...control}
              value={filter.currency ?? ""}
              onChange={(event) =>
                onChange({ currency: (event.target.value || undefined) as Currency | undefined })
              }
            >
              <option value="">All</option>
              {CURRENCIES.map((currency) => (
                <option key={currency}>{currency}</option>
              ))}
            </select>
          )}
        </Field>
        {(["from", "to"] as const).map((name) => (
          <Field key={name} label={name === "from" ? "From date" : "To date"}>
            {(control) => (
              <input
                {...control}
                type="date"
                value={filter[name] ?? ""}
                onChange={(event) => onChange({ [name]: event.target.value || undefined })}
              />
            )}
          </Field>
        ))}
      </div>
    </details>
  );
}

/** Totals of the filtered entries. Currencies stay separate. */
function Totals({ totals }: { totals: Total[] }) {
  return (
    <table className="totals">
      <caption>Totals</caption>
      <thead>
        <tr>
          <th scope="col">Currency</th>
          <th scope="col">Income</th>
          <th scope="col">Spending</th>
        </tr>
      </thead>
      <tbody>
        {totals.map((total) => (
          <tr key={total.currency}>
            <th scope="row">{total.currency}</th>
            <td>
              <Money amount={total.income} currency={total.currency} />
            </td>
            <td>
              <Money amount={total.spending} currency={total.currency} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function EntryList({ entries, lists }: { entries: Entry[]; lists: Lists }) {
  if (entries.length === 0) {
    return <p className="empty">No transactions match this filter.</p>;
  }
  const days = new Map<string, Entry[]>();
  for (const entry of entries) {
    days.set(entry.date, [...(days.get(entry.date) ?? []), entry]);
  }
  return (
    <div className="entries">
      <div className="entries-head" aria-hidden="true">
        <span>Date</span>
        <span>Shop or person</span>
        <span>Category</span>
        <span>Account</span>
        <span>Amount</span>
      </div>
      {[...days].map(([date, entries]) => (
        <section key={date} aria-label={formatDate(date)}>
          <h2 className="day">{formatDate(date)}</h2>
          <ul className="rows">
            {entries.map((entry) => (
              <li key={entry.id}>
                <EntryRow entry={entry} lists={lists} />
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

/** Where an entry is changed, and what it is called when it has no shop or person. */
function describe(entry: Entry, lists: Lists): { title: string; target: string } {
  if (entry.transfer) {
    const other = nameOf(lists.accounts, entry.transfer.otherAccountId);
    return {
      title: isNegative(entry.amount) ? `Transfer to ${other}` : `Transfer from ${other}`,
      target: `/transfers/${entry.transfer.id}`,
    };
  }
  if (entry.kind === "transaction") {
    const categories = entry.lines.map((line) => nameOf(lists.categories, line.categoryId));
    return {
      title: entry.payee ?? [...new Set(categories)].join(", "),
      target: `/transactions/${entry.id}`,
    };
  }
  return {
    title: entry.kind === "opening" ? "Opening balance" : "Value update",
    target: `/accounts/${entry.accountId}`,
  };
}

function EntryRow({ entry, lists }: { entry: Entry; lists: Lists }) {
  const { pathname, search } = useLocation();
  const { title, target } = describe(entry, lists);
  const several = entry.lines.length > 1;
  const notes = [
    entry.lines.some((line) => line.type === "refund") && "Refund",
    entry.note,
    `Added by ${entry.createdBy}`,
  ];
  return (
    <>
      <Link
        to={target.startsWith("/accounts") ? target : { pathname: target, search }}
        className="row entry"
        data-kind={entry.kind}
        aria-current={pathname === target ? "true" : undefined}
      >
        <span className="date" aria-hidden="true">
          {formatShortDate(entry.date)}
        </span>
        <span className="name">{title}</span>
        <span className="lines">
          {entry.lines.map((line, index) => (
            <span key={index} className="line">
              {nameOf(lists.categories, line.categoryId)}
              {several && (
                <>
                  {" "}
                  <Money amount={line.amount} currency={entry.currency} />
                </>
              )}
              {line.tagIds.map((tag) => (
                <span key={tag} className="tag">
                  #{nameOf(lists.tags, tag)}
                </span>
              ))}
              {line.note && <span className="hint"> {line.note}</span>}
            </span>
          ))}
          {entry.transfer?.categoryId && (
            <span className="line">{nameOf(lists.categories, entry.transfer.categoryId)}</span>
          )}
        </span>
        <span className="account">{nameOf(lists.accounts, entry.accountId)}</span>
        <span className="notes">{notes.filter(Boolean).join(" · ")}</span>
        <Money amount={entry.amount} currency={entry.currency} signed />
      </Link>
      {entry.kind === "revaluation" && <DeleteValueUpdate entry={entry} />}
    </>
  );
}

function DeleteValueUpdate({ entry }: { entry: Entry }) {
  const remove = useChange(() =>
    call(
      client.DELETE("/api/v1/accounts/{id}/value-updates/{entryId}", {
        params: {
          path: { id: entry.accountId, entryId: entry.id },
          query: { version: entry.version },
        },
      }),
    ),
  );
  return (
    <div className="under-row">
      <ConfirmButton
        label="Delete"
        question="Delete this value update?"
        disabled={remove.isPending}
        onConfirm={() => remove.mutate(undefined)}
      />
      <ErrorNote error={remove.error} />
    </div>
  );
}

/** Loads the next part when it comes into view. The button is for keyboards. */
function LoadMore(props: { busy: boolean; error: Error | null; onLoad: () => void }) {
  const button = useRef<HTMLButtonElement>(null);
  const load = useRef(props.onLoad);
  useEffect(() => {
    load.current = props.onLoad;
  });
  useEffect(() => {
    if (props.busy || props.error || !("IntersectionObserver" in window)) {
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => entry?.isIntersecting && load.current(),
      { rootMargin: "400px" },
    );
    observer.observe(button.current!);
    return () => observer.disconnect();
  }, [props.busy, props.error]);
  return (
    <>
      <ErrorNote error={props.error} />
      <button
        ref={button}
        type="button"
        className="load-more"
        disabled={props.busy}
        onClick={props.onLoad}
      >
        {props.busy ? "Loading…" : "Load more"}
      </button>
    </>
  );
}
