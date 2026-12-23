import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ImportCheck, RowChange } from "../api";
import { FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
  fileRows = ROWS;
  server.answers["POST /imports/check"] = (body) => [200, checkOf(body.changes)];
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

type Row = ImportCheck["rows"][number];

function row(line: number, values: string, more: Partial<Row> = {}): Row {
  return {
    line,
    values: values.split(","),
    errors: [],
    accountId: 1,
    duplicate: false,
    included: false,
    newNames: false,
    recorded: null,
    added: false,
    dividendFits: false,
    original: null,
    payeeKey: null,
    categoryChoice: null,
    ...more,
  };
}

const out = { categoryChoice: "expense" as const };
const into = { categoryChoice: "both" as const };

/**
 * A statement of "Main": three visits to one shop, money back, a refund, and a transfer. The
 * rows without history have no category.
 */
const ROWS: Row[] = [
  row(8, "2024-12-03,Main,-42.10,expense,,ALBERT HEIJN 1234,AMSTERDAM,,", {
    ...out,
    payeeKey: "albert heijn",
  }),
  row(11, "2024-12-04,Main,-9.00,expense,,ALBERT HEIJN 1391,DELFT,,", {
    ...out,
    payeeKey: "albert heijn",
  }),
  row(14, "2024-12-05,Main,-15.00,expense,,ALBERT HEIJN 5678,UTRECHT,,", {
    ...out,
    payeeKey: "albert heijn",
  }),
  row(17, "2024-12-05,Main,35.00,income,,ZALANDO,Retour,,", { ...into, payeeKey: "zalando" }),
  row(20, "2024-12-06,Main,12.00,refund,Household,ACME B.V.,,Renovation,", {
    ...into,
    payeeKey: "acme b v",
  }),
  row(23, "2024-12-06,Main,-5.00,expense,,ACME B.V.,,,", {
    ...out,
    payeeKey: "acme b v",
  }),
  row(26, "2024-12-07,Main,-100.00,transfer,,,Saving,,T26"),
  row(26, "2024-12-07,Savings,100.00,transfer,,,,,T26", { added: true }),
];

/** The same statement, with history for every row. */
const SORTED: Row[] = ROWS.map((r) => {
  const values = [...r.values];
  if (values[3] === "expense" && values[4] === "") values[4] = "Household";
  if (values[3] === "income" && values[4] === "") values[4] = "Salary";
  return { ...r, values };
});

/** The rows of the file that the fake service checks. */
let fileRows = ROWS;

const CHOOSE = { column: "Category", message: "Choose a category." };

/** A check as the service gives it, with the changes in the values of the rows. */
function checkOf(changes: RowChange[] = [], more: Partial<ImportCheck> = {}): ImportCheck {
  const known = server.categories.map((c) => `${c.type} ${c.name.toLowerCase()}`);
  const fresh: ImportCheck["newCategories"] = [];
  const rows = fileRows.map((r) => {
    const change = changes.find((c) => c.line === r.line);
    if (!change || r.added) return waiting(r);
    const values = [...r.values];
    values[4] = change.category?.name ?? "";
    values[7] = (change.tags ?? []).join(";");
    if (r.categoryChoice === "both" && change.category) {
      values[3] = change.category.type === "income" ? "income" : "refund";
    }
    const category = change.category;
    if (category && !known.includes(`${category.type} ${category.name.toLowerCase()}`)) {
      fresh.push({ name: category.name, type: category.type });
    }
    const same = values.every((v, i) => v === r.values[i]);
    return waiting({ ...r, values, original: same ? null : r.values });
  });
  return {
    fileName: "MT940241203.STA",
    format: "mt940",
    firstDate: "2024-12-03",
    lastDate: "2024-12-07",
    accounts: [],
    newCategories: fresh,
    newTags: [],
    missingAccounts: [],
    errors: rows.filter((r) => r.errors.length > 0).length,
    duplicates: 0,
    transactions: 7,
    rows,
    fingerprint: `f${changes.length}`,
    ...more,
  };
}

/** A row without a category waits for one, as the service says. */
function waiting(r: Row): Row {
  const empty = !r.added && r.values[3] !== "transfer" && r.values[4] === "";
  return { ...r, errors: empty ? [CHOOSE] : [] };
}

/** The message about errors. */
const message = () =>
  screen
    .getAllByRole("alert")
    .find((a) => /rows? (has an error|have errors)/.test(a.textContent ?? ""))?.textContent;

const STATEMENT = "ABNANL2A\r\n940\r\n:20:ABN AMRO BANK NV\r\n:25:417164300\r\n";

async function start() {
  const page = open("/import", server);
  await user.upload(
    await screen.findByLabelText("File to import"),
    new File([STATEMENT], "MT940241203.STA"),
  );
  await screen.findByRole("table", { name: "Rows of the file" });
  return page;
}

/** The changes of the latest check. */
const sent = () =>
  server.received.filter((r) => r.path === "/imports/check").at(-1)?.body.changes ?? [];
const checks = () => server.received.filter((r) => r.path === "/imports/check").length;

const tableRow = (line: number) =>
  within(
    screen
      .getAllByRole("row")
      // The header of a row with an error also says so, after a comma.
      .find((r) => r.querySelector("th")?.textContent?.split(",")[0] === String(line))!,
  );

async function openCategory(line: number) {
  const name = new RegExp(`^Category of line ${line}:`);
  await user.click(await screen.findByRole("button", { name }));
  return within(screen.getByRole("group", { name: `Line ${line}` }));
}

/** Answers the offer to apply a category to the same payee. */
const answer = (name: "Apply" | "No") =>
  user.click(
    within(screen.getByRole("group", { name: "Same payee" })).getByRole("button", { name }),
  );

/** Waits until the button can be used: the check of the newest changes is back. */
const usable = (name: string) =>
  waitFor(() => expect(screen.getByRole("button", { name })).toHaveProperty("disabled", false));

const food = { name: "Food", type: "expense" };
const salary = { name: "Salary", type: "income" };

test("sorting a card payment, and offering the same payee", async () => {
  await start();
  expect(message()).toContain("5 rows have errors: lines 8, 11, 14, 17 and 23.");
  expect(tableRow(8).getByText("Choose a category.")).toBeTruthy();
  const editor = await openCategory(8);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  expect(sent()).toEqual([{ line: 8, category: food, tags: [] }]);
  const sorted = /^Category of line 8: Food/;
  await waitFor(() => expect(tableRow(8).getByRole("button", { name: sorted })).toBeTruthy());
  expect(tableRow(8).getByText("in the file: none")).toBeTruthy();
  expect(tableRow(8).queryByText("Choose a category.")).toBeNull();

  const offer = within(screen.getByRole("group", { name: "Same payee" }));
  expect(offer.getByText("Apply “Food” to the 2 other rows of ALBERT HEIJN 1234?")).toBeTruthy();
  await user.click(offer.getByRole("button", { name: "Apply" }));
  expect(sent()).toEqual([
    { line: 8, category: food, tags: [] },
    { line: 11, category: food, tags: [] },
    { line: 14, category: food, tags: [] },
  ]);
  expect(screen.queryByRole("group", { name: "Same payee" })).toBeNull();
  // All visits to the shop are sorted, and only money in from ZALANDO and ACME B.V. waits.
  await waitFor(() => expect(message()).toContain("2 rows have errors: lines 17 and 23."));
  // The editor stays open while the file is checked again.
  expect(screen.getByRole("group", { name: "Line 8" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("group", { name: "Line 8" })).toBeNull();
});

test("money back becomes a refund, and a refund in an income category loses its tags", async () => {
  await start();
  let editor = await openCategory(17);
  const offered = () =>
    [...editor.getByLabelText<HTMLSelectElement>("Category").options].map((o) => o.textContent);
  expect(offered()).toEqual(["Choose…", "Salary"]);
  // The type alone changes only what is offered.
  await user.click(editor.getByLabelText("Refund"));
  expect(offered()).toEqual(["Choose…", "Food", "Household"]);
  expect(sent()).toEqual([]);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  expect(sent()).toEqual([{ line: 17, category: food, tags: [] }]);
  await waitFor(() => expect(tableRow(17).getByText("refund")).toBeTruthy());
  // A refund has tags, and its payee has no other rows to offer.
  expect(editor.getByRole("group", { name: "Tags" })).toBeTruthy();
  expect(screen.queryByRole("group", { name: "Same payee" })).toBeNull();
  await user.click(editor.getByRole("button", { name: "Done" }));

  editor = await openCategory(20);
  expect(editor.getByLabelText<HTMLInputElement>("Renovation").checked).toBe(true);
  expect(offered()).toEqual(["Choose…", "Food", "Household"]);
  await user.click(editor.getByLabelText("Income"));
  expect(offered()).toEqual(["Choose…", "Salary"]);
  await user.selectOptions(editor.getByLabelText("Category"), "Salary");
  expect(sent()).toContainEqual({ line: 20, category: salary, tags: [] });
  expect(editor.queryByRole("group", { name: "Tags" })).toBeNull();
  // Money out to the same payee cannot be income, so nothing is offered.
  expect(screen.queryByRole("group", { name: "Same payee" })).toBeNull();
});

/** The names that the category of an open editor offers. */
const offers = (editor: Awaited<ReturnType<typeof openCategory>>) =>
  [...editor.getByLabelText<HTMLSelectElement>("Category").options].map((o) => o.textContent);

test("selecting a type without choosing a category changes nothing", async () => {
  fileRows = SORTED;
  await start();
  let editor = await openCategory(17);
  expect(editor.getByLabelText("Income")).toHaveProperty("checked", true);
  expect(editor.getByLabelText<HTMLSelectElement>("Category").selectedOptions[0]?.text).toBe(
    "Salary",
  );
  const before = checks();
  await user.click(editor.getByLabelText("Refund"));
  expect(editor.getByLabelText<HTMLSelectElement>("Category").selectedOptions[0]?.text).toBe(
    "Choose…",
  );
  await user.click(editor.getByRole("button", { name: "Done" }));
  expect(checks()).toBe(before);
  expect(tableRow(17).getByText("income")).toBeTruthy();
  editor = await openCategory(17);
  expect(editor.getByLabelText("Income")).toHaveProperty("checked", true);
  expect(offers(editor)).toEqual(["Choose…", "Salary"]);
});

test("a new category typed for a refund is an expense category", async () => {
  await start();
  const editor = await openCategory(17);
  await user.click(editor.getByLabelText("Refund"));
  await user.click(editor.getByRole("button", { name: "New category" }));
  await user.type(editor.getByLabelText("New expense category"), "Bikes{Enter}");
  expect(sent()).toEqual([{ line: 17, category: { name: "Bikes", type: "expense" }, tags: [] }]);
  await waitFor(() => expect(tableRow(17).getByText("refund")).toBeTruthy());
  const list = (await screen.findByText("New categories")).closest(".new-names");
  expect(list?.querySelector("li")?.textContent).toBe("Bikes expense");
});

test("undoing a refund selects income again", async () => {
  await start();
  const editor = await openCategory(17);
  await user.click(editor.getByLabelText("Refund"));
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await waitFor(() => expect(tableRow(17).getByText("refund")).toBeTruthy());
  expect(editor.getByLabelText("Refund")).toHaveProperty("checked", true);
  await user.click(editor.getByRole("button", { name: "Undo change" }));
  await waitFor(() => expect(editor.getByLabelText("Income")).toHaveProperty("checked", true));
  expect(offers(editor)).toEqual(["Choose…", "Salary"]);
  expect(sent()).toEqual([]);
});

test("tags of an expense, and a transfer between two budget accounts has no category", async () => {
  await start();
  await user.click(screen.getByRole("button", { name: "Tags of line 8: none" }));
  const editor = within(screen.getByRole("group", { name: "Line 8" }));
  await user.click(editor.getByLabelText("Renovation"));
  expect(sent()).toEqual([{ line: 8, category: null, tags: ["Renovation"] }]);
  // Tags alone do not sort a row.
  await waitFor(() => expect(tableRow(8).getByText("Renovation")).toBeTruthy());
  expect(tableRow(8).getByText("Choose a category.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Category of line 26/ })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Tags of line 17/ })).toBeNull();
});

test("a new category is typed for a row and listed by the check", async () => {
  await start();
  const editor = await openCategory(8);
  await user.click(editor.getByRole("button", { name: "New category" }));
  await user.type(editor.getByLabelText("New expense category"), "Bikes{Enter}");
  expect(sent()).toEqual([{ line: 8, category: { name: "Bikes", type: "expense" }, tags: [] }]);
  expect(await screen.findByText("New categories")).toBeTruthy();
  expect(server.received.filter((r) => r.path === "/categories")).toEqual([]);
});

test("a row changed by hand keeps its category when the same payee is sorted", async () => {
  await start();
  let editor = await openCategory(11);
  await user.selectOptions(editor.getByLabelText("Category"), "Household");
  await answer("No");
  await user.click(editor.getByRole("button", { name: "Done" }));
  editor = await openCategory(8);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  const offer = within(screen.getByRole("group", { name: "Same payee" }));
  expect(offer.getByText("Apply “Food” to the other row of ALBERT HEIJN 1234?")).toBeTruthy();
  await user.click(offer.getByRole("button", { name: "Apply" }));
  const household = { name: "Household", type: "expense" };
  expect(sent()).toContainEqual({ line: 11, category: household, tags: [] });
  expect(sent()).toContainEqual({ line: 14, category: food, tags: [] });
});

test("undoing the change of a row, and all changes", async () => {
  await start();
  const editor = await openCategory(8);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await answer("Apply");
  await screen.findByRole("button", { name: "Undo all changes (3 rows)" });
  expect(editor.getByText("Category in the file: none")).toBeTruthy();

  await user.click(editor.getByRole("button", { name: "Undo change" }));
  expect(sent().map((c: RowChange) => c.line)).toEqual([11, 14]);
  await waitFor(() => expect(tableRow(8).queryByText(/in the file/)).toBeNull());
  expect(tableRow(8).getByRole("button", { name: /^Category of line 8: none/ })).toBeTruthy();
  // Without a category again, the row has its error again.
  expect(tableRow(8).getByText("Choose a category.")).toBeTruthy();
  expect(message()).toContain("3 rows have errors: lines 8, 17 and 23.");
  expect(editor.queryByRole("button", { name: "Undo change" })).toBeNull();

  await user.click(screen.getByRole("button", { name: "Undo all changes (2 rows)" }));
  expect(sent()).toEqual([]);
  await waitFor(() => expect(screen.queryByText(/in the file/)).toBeNull());
  expect(screen.queryByRole("button", { name: /^Undo all changes/ })).toBeNull();
});

test("one check at a time, with the newest changes, and an older answer is dropped", async () => {
  fileRows = SORTED;
  await start();
  const answers: (() => void)[] = [];
  server.answers["POST /imports/check"] = (body) =>
    new Promise((resolve) => {
      // An answer that would be wrong if it were shown.
      const late = answers.length === 0 ? { errors: 1 } : {};
      answers.push(() => resolve([200, checkOf(body.changes, late)]));
    });
  const before = checks();
  await user.click(screen.getByRole("button", { name: "Tags of line 8: none" }));
  const editor = within(screen.getByRole("group", { name: "Line 8" }));
  const tag = editor.getByLabelText("Renovation");
  await user.click(tag);
  expect(await screen.findByText("Checking…")).toBeTruthy();
  expect(screen.getByRole("button", { name: /^Import/ })).toHaveProperty("disabled", true);
  await user.click(tag);
  await user.click(tag);
  await waitFor(() => expect(answers.length).toBe(1));

  answers[0]!();
  await waitFor(() => expect(answers.length).toBe(2));
  expect(checks() - before).toBe(2);
  expect(sent()).toEqual([
    {
      line: 8,
      category: { name: "Household", type: "expense" },
      tags: ["Renovation"],
    },
  ]);
  expect(screen.queryByText(/1 row has an error/)).toBeNull();
  answers[1]!();
  await waitFor(() => expect(screen.queryByText("Checking…")).toBeNull());
  expect(screen.queryByText(/1 row has an error/)).toBeNull();
  expect(tableRow(8).getByRole("button", { name: "Tags of line 8: Renovation" })).toBeTruthy();
  expect(screen.getByRole("group", { name: "Line 8" })).toBeTruthy();
});

test("the import sends the changes that the user saw", async () => {
  fileRows = SORTED;
  server.answers["POST /imports"] = () => [201, { id: 5, transactions: 7 }];
  const page = await start();
  const editor = await openCategory(8);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await usable("Import 7 transactions");
  await user.click(screen.getByRole("button", { name: "Import 7 transactions" }));
  const imported = server.received.find((r) => r.path === "/imports");
  expect(imported?.body.changes).toEqual([{ line: 8, category: food, tags: [] }]);
  expect(imported?.body.fingerprint).toBe("f1");
  await screen.findByText(/Imported 7 transactions/);
  // Nothing is left to ask about.
  await user.click(screen.getByRole("link", { name: "Back to transactions" }));
  await waitFor(() => expect(page.address()).toBe("/transactions"));
});

test("leaving, and choosing another file, asks first; a filter does not", async () => {
  const page = await start();
  const editor = await openCategory(8);
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await screen.findByRole("button", { name: /^Undo all changes/ });

  await user.selectOptions(screen.getByLabelText("Show"), "errors");
  expect(screen.queryByText("The changes of this file are not imported yet.")).toBeNull();
  await user.selectOptions(screen.getByLabelText("Show"), "all");

  await user.click(screen.getByRole("link", { name: "Back to transactions" }));
  const question = within(await screen.findByRole("group", { name: "Unsaved text" }));
  expect(question.getByText("The changes of this file are not imported yet.")).toBeTruthy();
  await user.click(question.getByRole("button", { name: "Keep" }));
  expect(page.address()).toBe("/import");
  expect(screen.getByRole("button", { name: "Undo all changes (1 row)" })).toBeTruthy();

  const before = checks();
  await user.upload(screen.getByLabelText("File to import"), new File(["Date"], "other.csv"));
  const asked = within(screen.getByRole("group", { name: "Changes that are not imported" }));
  await user.click(asked.getByRole("button", { name: "Keep" }));
  expect(checks()).toBe(before);
  expect(screen.getByRole("button", { name: "Undo all changes (1 row)" })).toBeTruthy();

  await user.upload(screen.getByLabelText("File to import"), new File(["Date"], "other.csv"));
  await user.click(
    within(screen.getByRole("group", { name: "Changes that are not imported" })).getByRole(
      "button",
      { name: "Discard" },
    ),
  );
  await waitFor(() => expect(checks()).toBe(before + 1));
  const other = { fileName: "other.csv", content: "Date", include: [] };
  expect(server.received.at(-1)?.body).toEqual(other);
  const undo = /^Undo all changes/;
  await waitFor(() => expect(screen.queryByRole("button", { name: undo })).toBeNull());
});

test("the saved CSV has the chosen categories, types and tags", async () => {
  const saved: Blob[] = [];
  Object.assign(URL, {
    createObjectURL: (blob: Blob) => {
      saved.push(blob);
      return "blob:saved";
    },
    revokeObjectURL: () => {},
  });
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
  await start();
  let editor = await openCategory(17);
  await user.click(editor.getByLabelText("Refund"));
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await user.click(editor.getByRole("button", { name: "Done" }));
  await user.click(screen.getByRole("button", { name: "Tags of line 8: none" }));
  editor = within(screen.getByRole("group", { name: "Line 8" }));
  await user.click(editor.getByLabelText("Renovation"));
  await usable("Save as CSV");
  await user.click(screen.getByRole("button", { name: "Save as CSV" }));
  const lines = (await saved[0]!.text()).split("\n");
  expect(lines[1]).toBe("2024-12-03,Main,-42.10,expense,,ALBERT HEIJN 1234,AMSTERDAM,Renovation,");
  expect(lines[4]).toBe("2024-12-05,Main,35.00,refund,Food,ZALANDO,Retour,,");
});
