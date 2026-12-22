import { call, type Category, type CategoryChange, type CategoryType, client } from "../api";
import { Configuration } from "../configuration";
import { byGroup, type Lists, useLists } from "../data";
import { AddName, Archived, at, type Item, MoveButtons, NameList, NameRow, type Store } from "../names";
import { Loading } from "../ui";

const changeCategory = (item: Item, body: CategoryChange) =>
  call(client.PATCH("/api/v1/categories/{id}", { params: at(item), body }));
const changeGroup = (item: Item, body: { name?: string; position?: number }) =>
  call(client.PATCH("/api/v1/category-groups/{id}", { params: at(item), body }));

const categories = (type: CategoryType): Store => ({
  add: (name) => call(client.POST("/api/v1/categories", { body: { type, name } })),
  change: changeCategory,
  remove: (item) => call(client.DELETE("/api/v1/categories/{id}", { params: at(item) })),
});

const groups: Store = {
  add: (name) => call(client.POST("/api/v1/category-groups", { body: { name } })),
  change: (item, { name }) => changeGroup(item, { name }),
  remove: (item) => call(client.DELETE("/api/v1/category-groups/{id}", { params: at(item) })),
};

export function CategoriesScreen() {
  const { lists, error } = useLists();
  if (!lists) {
    return <Loading error={error} />;
  }
  return (
    <>
      <h1>Categories</h1>
      <div className="columns">
        <Expenses lists={lists} />
        <NameList
          title="Income"
          items={lists.categories.filter((category) => category.type === "income")}
          what="income category"
          store={categories("income")}
        />
      </div>
      <Configuration />
    </>
  );
}

/** Expense categories in the groups and order that the budget uses too. */
function Expenses({ lists }: { lists: Lists }) {
  const what = "expense category";
  const store = categories("expense");
  const row = (category: Category, shown?: Category[], members: Category[] = []) => (
    <li key={category.id}>
      <NameRow item={category} what={what} store={store} groups={lists.groups}>
        {shown && (
          <MoveButtons
            item={category}
            shown={shown}
            // The server counts archived categories too.
            onMove={(item, place) => changeCategory(item, { position: members.indexOf(place) })}
          />
        )}
      </NameRow>
    </li>
  );
  return (
    <section aria-label="Expenses">
      <h2>
        Expenses <small>Also for refunds</small>
      </h2>
      <AddName what={what} store={store} />
      {byGroup(lists).map(({ group, members }) => {
        const shown = members.filter((category) => !category.archived);
        if (!group && shown.length === 0) {
          return null;
        }
        return (
          <section key={group?.id ?? 0} aria-label={group?.name ?? "Without a group"}>
            {group ? (
              <div className="group">
                <NameRow item={group} what="group" store={groups}>
                  <MoveButtons
                    item={group}
                    shown={lists.groups}
                    onMove={(item, place) =>
                      changeGroup(item, { position: lists.groups.indexOf(place) })
                    }
                  />
                </NameRow>
              </div>
            ) : (
              lists.groups.length > 0 && <h3>Without a group</h3>
            )}
            {shown.length > 0 ? (
              <ul className="rows">{shown.map((category) => row(category, shown, members))}</ul>
            ) : (
              <p className="hint">Edit a category to put it in this group.</p>
            )}
          </section>
        );
      })}
      <Archived items={lists.categories.filter(({ type }) => type === "expense")}>
        {(category) => row(category)}
      </Archived>
      <AddName what="group" store={groups} />
    </section>
  );
}
