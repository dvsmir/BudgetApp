import { type ReactNode, useState } from "react";
import { ApiError, type CategoryGroup } from "./api";
import { useChange, useFreshCopy } from "./data";
import { KeywordsField, keywordsOf } from "./keywords";
import { ConfirmButton, ErrorNote, Field } from "./ui";

/** A category, a group of categories or a tag. Groups cannot be archived. */
export interface Item {
  id: number;
  name: string;
  version: number;
  archived?: boolean;
  groupId?: number | null;
  /** Only categories have keywords. */
  keywords?: string[];
}

export interface Change {
  name?: string;
  archived?: boolean;
  groupId?: number | null;
  keywords?: string[];
}

/** How a list of names is changed on the server. */
export interface Store {
  add: (name: string) => Promise<unknown>;
  change: (item: Item, change: Change) => Promise<unknown>;
  remove: (item: Item) => Promise<unknown>;
}

/** The parameters that tell the server which version a change is based on. */
export const at = (item: Item) => ({ path: { id: item.id }, query: { version: item.version } });

export function AddName(props: { what: string; store: Store }) {
  const [name, setName] = useState("");
  const add = useChange(props.store.add, () => setName(""));
  return (
    <>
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
    </>
  );
}

/** A list without groups, with the archived names behind a click. */
export function NameList(props: {
  title: string;
  items: (Item & { archived: boolean })[];
  what: string;
  store: Store;
}) {
  const row = (item: Item) => (
    <li key={item.id}>
      <NameRow item={item} what={props.what} store={props.store} />
    </li>
  );
  const active = props.items.filter((item) => !item.archived);
  return (
    <section aria-label={props.title}>
      <h2>{props.title}</h2>
      <AddName what={props.what} store={props.store} />
      {active.length > 0 && <ul className="rows">{active.map(row)}</ul>}
      <Archived items={props.items}>{row}</Archived>
    </section>
  );
}

export function Archived<T extends { archived: boolean }>(props: {
  items: T[];
  children: (item: T) => ReactNode;
}) {
  const archived = props.items.filter((item) => item.archived);
  return (
    archived.length > 0 && (
      <details>
        <summary>Archived ({archived.length})</summary>
        <ul className="rows">{archived.map(props.children)}</ul>
      </details>
    )
  );
}

export function NameRow(props: {
  item: Item;
  what: string;
  store: Store;
  /** Offered as a choice when the item can be in a group. */
  groups?: CategoryGroup[];
  /** More buttons. */
  children?: ReactNode;
}) {
  const { item, store } = props;
  const [draft, setDraft] = useState<{
    name: string;
    groupId: number | null;
    keywords: string;
  } | null>(null);
  const change = useChange(
    (input: Change) => store.change(item, input),
    () => setDraft(null),
  );
  const remove = useChange(() => store.remove(item));
  const [, reload] = useFreshCopy();
  const busy = change.isPending || remove.isPending;
  const groupId = item.groupId ?? null;
  const keywords = item.keywords ?? [];
  const keywordsError =
    change.error instanceof ApiError && change.error.field === "keywords" ? change.error : null;
  return (
    <>
      {draft === null ? (
        <div className="row">
          <span className="name">
            {item.name}
            {keywords.length > 0 && (
              <small className="keywords" aria-label={`Keywords: ${keywords.join(", ")}`}>
                {keywords.map((keyword) => (
                  <span key={keyword}>{keyword}</span>
                ))}
              </small>
            )}
          </span>
          <span className="row-actions">
            {props.children}
            <button
              type="button"
              className="quiet"
              aria-label={`Edit ${item.name}`}
              onClick={() => setDraft({ name: item.name, groupId, keywords: keywords.join("\n") })}
            >
              Edit
            </button>
            {item.archived !== undefined && (
              <button
                type="button"
                className="quiet"
                disabled={busy}
                aria-label={`${item.archived ? "Restore" : "Archive"} ${item.name}`}
                onClick={() => change.mutate({ archived: !item.archived })}
              >
                {item.archived ? "Restore" : "Archive"}
              </button>
            )}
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
          className="row edit"
          onSubmit={(event) => {
            event.preventDefault();
            const words = keywordsOf(draft.keywords);
            const same = words.join("\n") === keywords.join("\n");
            change.mutate({
              name: draft.name,
              // Also the same group would move the category to its end.
              ...(draft.groupId !== groupId && { groupId: draft.groupId }),
              ...(item.keywords && !same && { keywords: words }),
            });
          }}
        >
          <input
            aria-label={`Name of the ${props.what}`}
            required
            autoFocus
            value={draft.name}
            onChange={(event) => setDraft({ ...draft, name: event.target.value })}
          />
          {props.groups && props.groups.length > 0 && (
            <select
              aria-label="Group"
              value={draft.groupId ?? ""}
              onChange={(event) =>
                setDraft({ ...draft, groupId: Number(event.target.value) || null })
              }
            >
              <option value="">Without a group</option>
              {props.groups.map((group) => (
                <option key={group.id} value={group.id}>
                  {group.name}
                </option>
              ))}
            </select>
          )}
          {item.keywords && (
            <div className="keywords-edit">
              <KeywordsField
                label={`Keywords of ${item.name}`}
                value={draft.keywords}
                invalid={keywordsError !== null}
                onChange={(keywords) => setDraft({ ...draft, keywords })}
              />
            </div>
          )}
          <span className="actions">
            <button type="submit" disabled={busy}>
              Save
            </button>
            <button type="button" className="quiet" onClick={() => setDraft(null)}>
              Cancel
            </button>
          </span>
        </form>
      )}
      <ErrorNote error={change.error ?? remove.error} onReload={reload} />
    </>
  );
}

/**
 * Buttons that move an item up or down among the ones that are shown. They stay focusable at the
 * ends and while saving, so that the keyboard keeps its place.
 */
export function MoveButtons<T extends Item>(props: {
  item: T;
  /** The ones that are shown, in order. */
  shown: T[];
  /** Sends the item to the place of another one. */
  onMove: (item: T, place: T) => Promise<unknown>;
}) {
  const move = useChange((place: T) => props.onMove(props.item, place));
  const index = props.shown.findIndex((item) => item.id === props.item.id);
  const button = (label: string, sign: string, place: T | undefined) => (
    <button
      type="button"
      className="quiet move"
      aria-label={`Move ${props.item.name} ${label}`}
      aria-disabled={place === undefined || move.isPending}
      onClick={() => place && !move.isPending && move.mutate(place)}
    >
      {sign}
    </button>
  );
  return (
    <>
      {button("up", "↑", props.shown[index - 1])}
      {button("down", "↓", props.shown[index + 1])}
      <ErrorNote error={move.error} />
    </>
  );
}
