import { useState } from "react";
import { call, type Category, type CategoryType, client, type Tag } from "../api";
import { useChange, useFreshCopy, useLists } from "../data";
import { ConfirmButton, ErrorNote, Field, Loading } from "../ui";

type Item = Pick<Tag, "id" | "name" | "archived" | "used" | "version">;

/** How a list of names is changed on the server. */
interface Store {
  add: (name: string) => Promise<unknown>;
  change: (item: Item, change: { name?: string; archived?: boolean }) => Promise<unknown>;
  remove: (item: Item) => Promise<unknown>;
}

const at = (item: Item) => ({ path: { id: item.id }, query: { version: item.version } });

const categories = (type: CategoryType): Store => ({
  add: (name) => call(client.POST("/api/v1/categories", { body: { type, name } })),
  change: (item, body) =>
    call(client.PATCH("/api/v1/categories/{id}", { params: at(item), body })),
  remove: (item) => call(client.DELETE("/api/v1/categories/{id}", { params: at(item) })),
});

const tags: Store = {
  add: (name) => call(client.POST("/api/v1/tags", { body: { name } })),
  change: (item, body) => call(client.PATCH("/api/v1/tags/{id}", { params: at(item), body })),
  remove: (item) => call(client.DELETE("/api/v1/tags/{id}", { params: at(item) })),
};

export function CategoriesScreen() {
  const { lists, error } = useLists();
  if (!lists) {
    return <Loading error={error} />;
  }
  const ofType = (type: CategoryType) =>
    lists.categories.filter((category: Category) => category.type === type);
  return (
    <>
      <h1>Categories</h1>
      <div className="columns">
        <NameList title="Expenses" about="Also for refunds" items={ofType("expense")}
          what="expense category" store={categories("expense")} />
        <NameList title="Income" items={ofType("income")}
          what="income category" store={categories("income")} />
      </div>
    </>
  );
}

export function TagsScreen() {
  const { lists, error } = useLists();
  if (!lists) {
    return <Loading error={error} />;
  }
  return (
    <>
      <h1>Tags</h1>
      <p className="hint">
        Tags attribute spending to a project, such as a trip. Archive a tag when the project is
        done. You can still filter entries by it.
      </p>
      <NameList title="Projects" items={lists.tags} what="tag" store={tags} />
    </>
  );
}

function NameList(props: {
  title: string;
  about?: string;
  items: Item[];
  what: string;
  store: Store;
}) {
  const [name, setName] = useState("");
  const add = useChange(props.store.add, () => setName(""));
  const active = props.items.filter((item) => !item.archived);
  const archived = props.items.filter((item) => item.archived);
  const row = (item: Item) => (
    <NameRow key={`${item.id}.${item.version}`} item={item} what={props.what} store={props.store} />
  );
  return (
    <section aria-label={props.title}>
      <h2>
        {props.title} {props.about && <small>{props.about}</small>}
      </h2>
      <form
        className="inline"
        onSubmit={(event) => {
          event.preventDefault();
          add.mutate(name);
        }}
      >
        <Field label={`New ${props.what}`}>
          {(control) => (
            <input
              {...control}
              required
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          )}
        </Field>
        <button type="submit" disabled={add.isPending}>
          Add
        </button>
      </form>
      <ErrorNote error={add.error} />
      {active.length > 0 && <ul className="rows">{active.map(row)}</ul>}
      {archived.length > 0 && (
        <details>
          <summary>Archived ({archived.length})</summary>
          <ul className="rows">{archived.map(row)}</ul>
        </details>
      )}
    </section>
  );
}

function NameRow({ item, what, store }: { item: Item; what: string; store: Store }) {
  const [name, setName] = useState<string | null>(null);
  const change = useChange((input: { name?: string; archived?: boolean }) =>
    store.change(item, input),
  );
  const remove = useChange(() => store.remove(item));
  const [, reload] = useFreshCopy();
  const busy = change.isPending || remove.isPending;
  return (
    <li>
      {name === null ? (
        <div className="row">
          <span className="name">{item.name}</span>
          <span className="row-actions">
            <button
              type="button"
              className="quiet"
              aria-label={`Rename ${item.name}`}
              onClick={() => setName(item.name)}
            >
              Rename
            </button>
            <button
              type="button"
              className="quiet"
              disabled={busy}
              aria-label={`${item.archived ? "Restore" : "Archive"} ${item.name}`}
              onClick={() => change.mutate({ archived: !item.archived })}
            >
              {item.archived ? "Restore" : "Archive"}
            </button>
            <ConfirmButton
              label="Delete"
              question={`Delete ${item.name}?`}
              disabled={busy}
              onConfirm={() => remove.mutate(undefined)}
            />
          </span>
        </div>
      ) : (
        <form
          className="inline row"
          onSubmit={(event) => {
            event.preventDefault();
            change.mutate({ name });
          }}
        >
          <input
            aria-label={`Name of the ${what}`}
            required
            autoFocus
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <button type="submit" disabled={busy}>
            Save
          </button>
          <button type="button" className="quiet" onClick={() => setName(null)}>
            Cancel
          </button>
        </form>
      )}
      <ErrorNote error={change.error ?? remove.error} onReload={reload} />
    </li>
  );
}
