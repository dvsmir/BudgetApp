import { call, client } from "../api";
import { useLists } from "../data";
import { at, NameList, type Store } from "../names";
import { Loading } from "../ui";

const tags: Store = {
  add: (name) => call(client.POST("/api/v1/tags", { body: { name } })),
  change: (item, { name, archived }) =>
    call(client.PATCH("/api/v1/tags/{id}", { params: at(item), body: { name, archived } })),
  remove: (item) => call(client.DELETE("/api/v1/tags/{id}", { params: at(item) })),
};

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
        done. You can still filter transactions by it.
      </p>
      <NameList title="Projects" items={lists.tags} what="tag" store={tags} />
    </>
  );
}
