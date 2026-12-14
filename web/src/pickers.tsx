import { type ReactNode, useState } from "react";
import { call, type Category, type CategoryType, client, type Tag } from "./api";
import { byGroup, choices, type Lists, useChange } from "./data";
import { ErrorNote, Field } from "./ui";

/** Options for expense categories, in the groups and order chosen by the users. */
export function ExpenseOptions(props: {
  lists: Lists;
  include: (category: Category) => boolean;
  text?: (category: Category) => string;
}) {
  return byGroup(props.lists).map(({ group, members }) => {
    const options = members.filter(props.include).map((category) => (
      <option key={category.id} value={category.id}>
        {props.text?.(category) ?? category.name}
      </option>
    ));
    if (group === null || options.length === 0) {
      return options;
    }
    return (
      <optgroup key={`group ${group.id}`} label={group.name}>
        {options}
      </optgroup>
    );
  });
}

/** Chooses a category of one type. A new one can be added without leaving the form. */
export function CategoryPicker(props: {
  label: string;
  type: CategoryType;
  lists: Lists;
  value: number | null;
  onChange: (id: number | null) => void;
  /** The category of the saved record, which stays available when it is archived. */
  used?: number | null;
  /** Text for choosing nothing, when the category is optional. */
  none?: string;
  hint?: ReactNode;
}) {
  const [adding, setAdding] = useState(false);
  const options = choices(
    props.lists.categories.filter((category) => category.type === props.type),
    [props.used],
  );
  if (adding) {
    return (
      <NewName
        label={props.type === "income" ? "New income category" : "New expense category"}
        add={(name) =>
          call(client.POST("/api/v1/categories", { body: { type: props.type, name } }))
        }
        onAdded={(id) => {
          props.onChange(id);
          setAdding(false);
        }}
        onCancel={() => setAdding(false)}
      />
    );
  }
  return (
    <Field label={props.label} hint={props.hint}>
      {(control) => (
        <span className="with-button">
          <select
            {...control}
            value={props.value ?? ""}
            onChange={(event) => props.onChange(Number(event.target.value) || null)}
          >
            <option value="">{props.none ?? "Choose…"}</option>
            {props.type === "expense" ? (
              <ExpenseOptions
                lists={props.lists}
                include={(category) => options.includes(category)}
              />
            ) : (
              options.map((category) => (
                <option key={category.id} value={category.id}>
                  {category.name}
                </option>
              ))
            )}
          </select>
          <button type="button" aria-label="New category" onClick={() => setAdding(true)}>
            New
          </button>
        </span>
      )}
    </Field>
  );
}

/** Chooses any number of tags. */
export function TagPicker(props: {
  tags: Tag[];
  value: number[];
  onChange: (ids: number[]) => void;
  used: number[];
}) {
  const [adding, setAdding] = useState(false);
  return (
    <fieldset className="tags">
      <legend>Tags</legend>
      {choices(props.tags, props.used).map((tag) => (
        <label key={tag.id} className="chip">
          <input
            type="checkbox"
            checked={props.value.includes(tag.id)}
            onChange={(event) =>
              props.onChange(
                event.target.checked
                  ? [...props.value, tag.id]
                  : props.value.filter((id) => id !== tag.id),
              )
            }
          />
          {tag.name}
        </label>
      ))}
      {adding ? (
        <NewName
          label="New tag"
          add={(name) => call(client.POST("/api/v1/tags", { body: { name } }))}
          onAdded={(id) => {
            props.onChange([...props.value, id]);
            setAdding(false);
          }}
          onCancel={() => setAdding(false)}
        />
      ) : (
        <button type="button" className="quiet" onClick={() => setAdding(true)}>
          New tag
        </button>
      )}
    </fieldset>
  );
}

/** Adds a category or tag inside another form, so it cannot be a form itself. */
function NewName(props: {
  label: string;
  add: (name: string) => Promise<{ id: number }>;
  onAdded: (id: number) => void;
  onCancel: () => void;
}) {
  const [name, setName] = useState("");
  const add = useChange(props.add);
  const submit = async () => {
    if (name.trim() === "" || add.isPending) {
      return;
    }
    try {
      // Continues when the lists are loaded again and have the new name.
      props.onAdded((await add.mutateAsync(name)).id);
    } catch {
      // The error is shown below.
    }
  };
  return (
    <div className="new-name">
      <Field label={props.label}>
        {(control) => (
          <span className="with-button">
            <input
              {...control}
              autoFocus
              value={name}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void submit();
                }
              }}
            />
            <button type="button" disabled={add.isPending} onClick={() => void submit()}>
              Add
            </button>
            <button type="button" className="quiet" onClick={props.onCancel}>
              Cancel
            </button>
          </span>
        )}
      </Field>
      <ErrorNote error={add.error} />
    </div>
  );
}

/** Chooses what is being added: a kind of transaction, or a transfer. */
export function KindTabs(props: {
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <fieldset className="tabs">
      <legend>Type</legend>
      {props.options.map((option) => (
        <label key={option.value}>
          <input
            type="radio"
            name="kind"
            checked={props.value === option.value}
            onChange={() => props.onChange(option.value)}
          />
          <span>{option.label}</span>
        </label>
      ))}
    </fieldset>
  );
}

/** The types in the form for transactions. Transfers have a form of their own. */
export const KINDS = [
  { value: "expense", label: "Expense" },
  { value: "income", label: "Income" },
  { value: "refund", label: "Refund" },
];
