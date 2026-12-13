import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { Link, useSearchParams } from "react-router";
import { call, client, type Entry, type Total } from "../api";
import { type Lists, nameOf, useChange, useLists } from "../data";
import { formatDate, month } from "../dates";
import { isNegative } from "../money";
import { ConfirmButton, ErrorNote, Field, Loading, Money } from "../ui";

interface Filter {
  account?: number;
  category?: number;
  tag?: number;
  from?: string;
  to?: string;
}

/** The filter is part of the address, so it survives opening an entry and going back. */
function useFilter(): [Filter, (change: Filter) => void] {
  const [search, setSearch] = useSearchParams();
  const number = (name: string) => Number(search.get(name)) || undefined;
  const date = (name: string) => search.get(name) || undefined;
  const filter = {
    account: number("account"),
    category: number("category"),
    tag: number("tag"),
    from: date("from"),
    to: date("to"),
  };
  const change = (change: Filter) => {
    const next = Object.entries({ ...filter, ...change }).filter(([, value]) => value);
    setSearch(
      next.map(([name, value]) => [name, String(value)] as [string, string]),
      { replace: true },
    );
  };
  return [filter, change];
}

export function EntriesScreen() {
  const { lists, error } = useLists();
  const [filter, setFilter] = useFilter();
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
  });
  const summary = useQuery({
    queryKey: ["summary", filter],
    queryFn: () => call(client.GET("/api/v1/summary", { params: { query: filter } })),
  });

  if (!lists) {
    return <Loading error={error} />;
  }
  if (lists.accounts.length === 0) {
    return (
      <>
        <h1>Entries</h1>
        <p className="empty">
          Start by <Link to="/accounts/new">adding an account</Link>. Then every income, expense and
          transfer you add appears here.
        </p>
      </>
    );
  }
  const pages = entries.data?.pages.flatMap((page) => page.entries);
  return (
    <>
      <h1>Entries</h1>
      <Filters lists={lists} filter={filter} onChange={setFilter} />
      {summary.data ? <Totals totals={summary.data} /> : <Loading error={summary.error} />}
      {pages ? <EntryList entries={pages} lists={lists} /> : <Loading error={entries.error} />}
      {entries.hasNextPage && (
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
  const count = Object.values(filter).filter(Boolean).length;
  const choice = (
    label: string,
    name: "account" | "category" | "tag",
    items: { id: number; name: string; archived: boolean }[],
  ) => (
    <Field label={label}>
      {(control) => (
        <select
          {...control}
          value={filter[name] ?? ""}
          onChange={(event) => onChange({ [name]: Number(event.target.value) || undefined })}
        >
          <option value="">All</option>
          {items.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
              {item.archived && " (archived)"}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
  const ofType = (type: string) =>
    lists.categories.filter((category) => category.type === type);
  const expenses = ofType("expense");
  return (
    <details className="filters" open={count > 0 || undefined}>
      <summary>Filter{count > 0 && ` (${count})`}</summary>
      <div className="presets">
        <button type="button" onClick={() => onChange(month(0))}>
          This month
        </button>
        <button type="button" onClick={() => onChange(month(-1))}>
          Last month
        </button>
        <button
          type="button"
          className="quiet"
          disabled={count === 0}
          onClick={() =>
            onChange({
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
        {choice("Account", "account", lists.accounts)}
        {choice("Category", "category", [
          ...expenses,
          // The same name can be in both lists.
          ...ofType("income").map((category) => ({
            ...category,
            name: expenses.some((other) => other.name === category.name)
              ? `${category.name} (income)`
              : category.name,
          })),
        ])}
        {choice("Tag", "tag", lists.tags)}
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
    return <p className="empty">No entries match this filter.</p>;
  }
  const days = new Map<string, Entry[]>();
  for (const entry of entries) {
    days.set(entry.date, [...(days.get(entry.date) ?? []), entry]);
  }
  return [...days].map(([date, entries]) => (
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
  ));
}

function EntryRow({ entry, lists }: { entry: Entry; lists: Lists }) {
  const account = nameOf(lists.accounts, entry.accountId);
  const categories = entry.lines.map((line) => nameOf(lists.categories, line.categoryId));
  let title: string;
  let target: string;
  const details: string[] = [account];
  if (entry.transfer) {
    const other = nameOf(lists.accounts, entry.transfer.otherAccountId);
    title = isNegative(entry.amount) ? `Transfer to ${other}` : `Transfer from ${other}`;
    target = `/transfers/${entry.transfer.id}`;
    if (entry.transfer.categoryId) {
      details.push(nameOf(lists.categories, entry.transfer.categoryId));
    }
  } else if (entry.kind === "transaction") {
    title = entry.payee ?? [...new Set(categories)].join(", ");
    target = `/transactions/${entry.id}`;
  } else {
    title = entry.kind === "opening" ? "Opening balance" : "Value update";
    target = `/accounts/${entry.accountId}`;
  }
  if (entry.lines.some((line) => line.type === "refund")) {
    details.push("Refund");
  }
  if (entry.note) {
    details.push(entry.note);
  }
  const several = entry.lines.length > 1;
  return (
    <>
      <Link to={target} className="row entry" data-kind={entry.kind}>
        <span className="what">
          <span className="name">{title}</span>
          <span className="details">
            {entry.lines.map((line, index) => (
              <span key={index} className="line">
                {categories[index]}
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
              </span>
            ))}
            <span>{details.join(" · ")}</span>
            <span>Added by {entry.createdBy}</span>
          </span>
        </span>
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
