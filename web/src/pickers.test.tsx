import { QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { type ReactNode, useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createQueryClient, type Lists } from "./data";
import { CategoryPicker, type NamedCategory, TagPicker } from "./pickers";
import { FakeServer } from "./testing";

const user = userEvent.setup();
let server: FakeServer;

beforeEach(() => {
  server = new FakeServer();
  vi.stubGlobal("fetch", (request: Request) => server.handle(request));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function lists(): Lists {
  return {
    accounts: server.accounts,
    categories: [
      ...server.categories,
      { id: 4, type: "expense", name: "Old", archived: true, used: true, keywords: [], version: 2 },
    ],
    groups: [],
    tags: [
      ...server.tags,
      { id: 2, name: "Gone", archived: true, used: true, version: 2 },
    ],
  };
}

function shown(node: ReactNode) {
  render(<QueryClientProvider client={createQueryClient()}>{node}</QueryClientProvider>);
}

/** The picker of the Import page, which keeps what was chosen. */
function ByName(props: {
  type: "expense" | "both";
  start?: NamedCategory | null;
  seen: NamedCategory[];
}) {
  const [value, setValue] = useState<NamedCategory | null>(props.start ?? null);
  return (
    <CategoryPicker
      names
      label="Category"
      type={props.type}
      lists={lists()}
      value={value}
      onChange={(chosen) => {
        if (chosen) props.seen.push(chosen);
        setValue(chosen);
      }}
    />
  );
}

const labels = (select: HTMLElement) =>
  within(select)
    .getAllByRole("option")
    .map((option) => option.textContent);

test("money in offers income first and then expense categories, by name", async () => {
  const seen: NamedCategory[] = [];
  shown(<ByName type="both" seen={seen} />);
  const select = screen.getByLabelText("Category");
  expect(labels(select)).toEqual(["Choose…", "Salary", "Food", "Household"]);
  expect(select.querySelector("optgroup")?.label).toBe("Income");
  await user.selectOptions(select, "Food");
  await user.selectOptions(select, "Salary");
  expect(seen).toEqual([
    { name: "Food", type: "expense" },
    { name: "Salary", type: "income" },
  ]);
});

test("a new category by name is only typed, not saved", async () => {
  const seen: NamedCategory[] = [];
  shown(<ByName type="both" seen={seen} />);
  await user.click(screen.getByRole("button", { name: "New category" }));
  await user.selectOptions(screen.getByLabelText("Type of the new category"), "expense");
  await user.type(screen.getByLabelText("New category"), "Bikes{Enter}");
  expect(seen).toEqual([{ name: "Bikes", type: "expense" }]);
  const select = screen.getByLabelText<HTMLSelectElement>("Category");
  expect(select.selectedOptions[0]?.textContent).toBe("Bikes (new)");
  // A name that exists, in other letter case, is that category.
  await user.click(screen.getByRole("button", { name: "New category" }));
  await user.type(screen.getByLabelText("New category"), "salary{Enter}");
  expect(seen.at(-1)).toEqual({ name: "Salary", type: "income" });
  expect(server.received).toEqual([]);
});

test("money out offers expense categories, and an archived one of the file stays shown", () => {
  shown(<ByName type="expense" start={{ name: "Old", type: "expense" }} seen={[]} />);
  const select = screen.getByLabelText<HTMLSelectElement>("Category");
  expect(labels(select)).toEqual(["Choose…", "Old (archived)", "Food", "Household"]);
  expect(select.selectedOptions[0]?.textContent).toBe("Old (archived)");
});

test("tags by name, and a new one is only typed", async () => {
  const seen: string[][] = [];
  function Tags() {
    const [value, setValue] = useState<string[]>(["Gone"]);
    return (
      <TagPicker
        names
        tags={lists().tags}
        value={value}
        onChange={(names) => {
          seen.push(names);
          setValue(names);
        }}
      />
    );
  }
  shown(<Tags />);
  expect(screen.getByLabelText<HTMLInputElement>("Gone (archived)").checked).toBe(true);
  await user.click(screen.getByLabelText("Renovation"));
  await user.click(screen.getByRole("button", { name: "New tag" }));
  await user.type(screen.getByLabelText("New tag"), "Trip{Enter}");
  await user.click(screen.getByLabelText("Gone (archived)"));
  expect(seen).toEqual([
    ["Gone", "Renovation"],
    ["Gone", "Renovation", "Trip"],
    ["Renovation", "Trip"],
  ]);
  expect(screen.getByLabelText<HTMLInputElement>("Trip (new)").checked).toBe(true);
  expect(server.received).toEqual([]);
});

test("in a form, a new category and tag are saved at once", async () => {
  const ids: (number | null)[] = [];
  shown(
    <>
      <CategoryPicker
        label="Category"
        type="expense"
        lists={lists()}
        value={null}
        onChange={(id) => ids.push(id)}
      />
      <TagPicker tags={lists().tags} value={[]} used={[]} onChange={(tags) => ids.push(...tags)} />
    </>,
  );
  await user.click(screen.getByRole("button", { name: "New category" }));
  await user.type(screen.getByLabelText("New expense category"), "Bikes{Enter}");
  await user.click(await screen.findByRole("button", { name: "New tag" }));
  await user.type(screen.getByLabelText("New tag"), "Trip{Enter}");
  await vi.waitFor(() => expect(ids).toEqual([9, 99]));
  expect(server.received.map((r) => `${r.method} ${r.path}`)).toEqual([
    "POST /categories",
    "POST /tags",
  ]);
  expect(server.received[0]?.body).toEqual({ type: "expense", name: "Bikes" });
});
