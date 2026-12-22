import { call, client } from "../api";
import type { Lists } from "../data";
import { at, NameList, type Store } from "../names";
import { Section } from "../ui";

const tags: Store = {
  add: (name) => call(client.POST("/api/v1/tags", { body: { name } })),
  change: (item, { name, archived }) =>
    call(client.PATCH("/api/v1/tags/{id}", { params: at(item), body: { name, archived } })),
  remove: (item) => call(client.DELETE("/api/v1/tags/{id}", { params: at(item) })),
};

export function TagsSection({ lists }: { lists: Lists }) {
  return (
    <Section id="tags" title="Tags">
      <p className="hint">
        Tags attribute spending to a project, such as a trip. Archive a tag when the project is
        done. You can still filter transactions by it.
      </p>
      <NameList items={lists.tags} what="tag" store={tags} />
    </Section>
  );
}
