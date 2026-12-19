import { type ReactNode, useState } from "react";
import { call, type Category, type CategoryType, client, type Tag } from "./api";
import { byGroup, choices, type Lists, useChange } from "./data";
import { ErrorNote, Field } from "./ui";

/** Options for expense categories, in the groups and order chosen by the users. */
export function ExpenseOptions(props: {
  lists: Lists;
  include: (category: Category) => boolean;
  text?: (category: Category) => string;
  /** The value of an option. By default the id. */
  value?: (category: Category) => string;
}) {
  return byGroup(props.lists).map(({ group, members }) => {
    const options = members.filter(props.include).map((category) => (
      <option key={category.id} value={props.value?.(category) ?? category.id}>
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

/** A category by its name, as the Import page chooses it. It may not exist yet. */
export interface NamedCategory {
  name: string;
  type: CategoryType;
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/** The category that exists with this name, ignoring letter case, if any. */
function existing(lists: Lists, name: string, type: CategoryType) {
  return lists.categories.find((c) => c.type === type && same(c.name, name));
}

/** A typed name, written as the category that exists with it, if there is one. */
function named(lists: Lists, name: string, type: CategoryType): NamedCategory {
  const found = existing(lists, name, type);
  return { name: found && !found.archived ? found.name : name.trim(), type };
}

/** Chooses a category by its id, and adds a new one at once. */
interface ById {
  names?: false;
  type: CategoryType;
  value: number | null;
  onChange: (id: number | null) => void;
  /** The category of the saved record, which stays available when it is archived. */
  used?: number | null;
}

/** Chooses a category by its name. A new one is only typed: the import creates it. */
interface ByName {
  names: true;
  /** `both` is for money in: an income category, or an expense category for a refund. */
  type: CategoryType | "both";
  value: NamedCategory | null;
  onChange: (category: NamedCategory | null) => void;
}

/** Chooses a category of one type. A new one can be added without leaving the form. */
export function CategoryPicker(
  props: {
    label: string;
    lists: Lists;
    /** Text for choosing nothing, when the category is optional. */
    none?: string;
    hint?: ReactNode;
  } & (ById | ByName),
) {
  const [adding, setAdding] = useState(false);
  const typeName = props.type === "income" ? "income " : props.type === "expense" ? "expense " : "";
  if (adding) {
    const done = () => setAdding(false);
    return props.names ? (
      <NewName
        label={`New ${typeName}category`}
        types={props.type === "both"}
        onName={(name, type) => {
          const kind = props.type === "both" ? (type ?? "income") : props.type;
          props.onChange(named(props.lists, name, kind));
          done();
        }}
        onCancel={done}
      />
    ) : (
      <NewName
        label={`New ${typeName}category`}
        add={(name) =>
          call(client.POST("/api/v1/categories", { body: { type: props.type, name } }))
        }
        onAdded={(id) => {
          props.onChange(id);
          done();
        }}
        onCancel={done}
      />
    );
  }
  return (
    <Field label={props.label} hint={props.hint}>
      {(control) => (
        <span className="with-button">
          {props.names ? (
            <NamedSelect control={control} {...props} />
          ) : (
            <select
              {...control}
              value={props.value ?? ""}
              onChange={(event) => props.onChange(Number(event.target.value) || null)}
            >
              <option value="">{props.none ?? "Choose…"}</option>
              <IdOptions lists={props.lists} type={props.type} used={props.used} />
            </select>
          )}
          <button type="button" aria-label="New category" onClick={() => setAdding(true)}>
            New
          </button>
        </span>
      )}
    </Field>
  );
}

function IdOptions(props: { lists: Lists; type: CategoryType; used?: number | null }) {
  const options = choices(
    props.lists.categories.filter((category) => category.type === props.type),
    [props.used],
  );
  return props.type === "expense" ? (
    <ExpenseOptions lists={props.lists} include={(category) => options.includes(category)} />
  ) : (
    options.map((category) => (
      <option key={category.id} value={category.id}>
        {category.name}
      </option>
    ))
  );
}

/** The value of an option of a category by name. */
const key = (category: NamedCategory) => `${category.type}:${category.name}`;

function NamedSelect(
  props: ByName & { lists: Lists; none?: string; control: { id: string } },
) {
  const { lists, value } = props;
  const income = choices(lists.categories.filter((c) => c.type === "income"));
  const expense = choices(lists.categories.filter((c) => c.type === "expense"));
  const shown = value && existing(lists, value.name, value.type);
  // A name that is new, or archived, is not among the choices, so it gets an option of its own.
  const other = value && (!shown || shown.archived) ? value : null;
  const expenseOptions = (
    <ExpenseOptions
      lists={lists}
      include={(category) => expense.includes(category)}
      value={(category) => key({ name: category.name, type: "expense" })}
    />
  );
  const incomeOptions = income.map((category) => (
    <option key={category.id} value={key({ name: category.name, type: "income" })}>
      {category.name}
    </option>
  ));
  return (
    <select
      {...props.control}
      value={value ? key(shown && !shown.archived ? { ...value, name: shown.name } : value) : ""}
      onChange={(event) => {
        const chosen = event.target.value;
        if (chosen === "") {
          props.onChange(null);
          return;
        }
        const at = chosen.indexOf(":");
        props.onChange({
          type: chosen.slice(0, at) as CategoryType,
          name: chosen.slice(at + 1),
        });
      }}
    >
      <option value="">{props.none ?? "Choose…"}</option>
      {other && (
        <option value={key(other)}>
          {other.name} {shown ? "(archived)" : "(new)"}
        </option>
      )}
      {props.type === "both" ? (
        <>
          <optgroup label="Income">{incomeOptions}</optgroup>
          {expenseOptions}
        </>
      ) : props.type === "income" ? (
        incomeOptions
      ) : (
        expenseOptions
      )}
    </select>
  );
}

interface TagsById {
  names?: false;
  value: number[];
  onChange: (ids: number[]) => void;
  used: number[];
}

/** Tags by their names. A new one is only typed: the import creates it. */
interface TagsByName {
  names: true;
  value: string[];
  onChange: (names: string[]) => void;
}

/** Chooses any number of tags. */
export function TagPicker(props: { tags: Tag[] } & (TagsById | TagsByName)) {
  const [adding, setAdding] = useState(false);
  const done = () => setAdding(false);
  let chips: ReactNode;
  let adder: ReactNode;
  if (props.names) {
    const { value, onChange } = props;
    const offered = choices(props.tags);
    const has = (name: string) => value.some((v) => same(v, name));
    const others = value.filter((name) => !offered.some((tag) => same(tag.name, name)));
    const chip = (name: string, keyed: string, suffix = "") => (
      <label key={keyed} className="chip">
        <input
          type="checkbox"
          checked={has(name)}
          onChange={(event) =>
            onChange(
              event.target.checked ? [...value, name] : value.filter((v) => !same(v, name)),
            )
          }
        />
        {name}
        {suffix}
      </label>
    );
    chips = [
      ...offered.map((tag) => chip(tag.name, String(tag.id))),
      ...others.map((name) => {
        const archived = props.tags.some((tag) => same(tag.name, name));
        return chip(name, `new ${name}`, archived ? " (archived)" : " (new)");
      }),
    ];
    adder = (
      <NewName
        label="New tag"
        onName={(name) => {
          const found = offered.find((tag) => same(tag.name, name));
          const written = found ? found.name : name.trim();
          if (!has(written)) onChange([...value, written]);
          done();
        }}
        onCancel={done}
      />
    );
  } else {
    const { value, onChange } = props;
    chips = choices(props.tags, props.used).map((tag) => (
      <label key={tag.id} className="chip">
        <input
          type="checkbox"
          checked={value.includes(tag.id)}
          onChange={(event) =>
            onChange(
              event.target.checked ? [...value, tag.id] : value.filter((id) => id !== tag.id),
            )
          }
        />
        {tag.name}
      </label>
    ));
    adder = (
      <NewName
        label="New tag"
        add={(name) => call(client.POST("/api/v1/tags", { body: { name } }))}
        onAdded={(id) => {
          onChange([...value, id]);
          done();
        }}
        onCancel={done}
      />
    );
  }
  return (
    <fieldset className="tags">
      <legend>Tags</legend>
      {chips}
      {adding ? (
        adder
      ) : (
        <button type="button" className="quiet" onClick={() => setAdding(true)}>
          New tag
        </button>
      )}
    </fieldset>
  );
}

const nothing = async () => ({ id: 0 });

/**
 * Adds a category or tag inside another form, so it cannot be a form itself. With `add`, the
 * name is saved at once. Without it, the name is given back with `onName`.
 */
function NewName(props: {
  label: string;
  add?: (name: string) => Promise<{ id: number }>;
  onAdded?: (id: number) => void;
  onName?: (name: string, type?: CategoryType) => void;
  /** Whether the user chooses between an income and an expense category. */
  types?: boolean;
  onCancel: () => void;
}) {
  const [name, setName] = useState("");
  const [type, setType] = useState<CategoryType>("income");
  const add = useChange(props.add ?? nothing);
  const submit = async () => {
    if (name.trim() === "" || add.isPending) {
      return;
    }
    if (!props.add) {
      props.onName?.(name, props.types ? type : undefined);
      return;
    }
    try {
      // Continues when the lists are loaded again and have the new name.
      props.onAdded?.((await add.mutateAsync(name)).id);
    } catch {
      // The error is shown below.
    }
  };
  return (
    <div className="new-name">
      {props.types && (
        <Field label="Type of the new category">
          {(control) => (
            <select
              {...control}
              value={type}
              onChange={(event) => setType(event.target.value as CategoryType)}
            >
              <option value="income">Income</option>
              <option value="expense">Expense, which makes the row a refund</option>
            </select>
          )}
        </Field>
      )}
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
