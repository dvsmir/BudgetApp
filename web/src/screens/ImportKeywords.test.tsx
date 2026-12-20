import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Category, ImportCheck, RowChange } from "../api";
import { category, FakeServer, open } from "../testing";
import { keywordOfPayee } from "./ImportScreen";

let server: FakeServer;
const user = userEvent.setup();

type Row = ImportCheck["rows"][number];

function row(line: number, values: string, changes: Partial<Row> = {}): Row {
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
    categoryChoice: "expense",
    ...changes,
  };
}

const groceries = () => server.categories.find((c) => c.name === "Groceries")!;

/**
 * A statement of "Main" with a shop that a keyword sorts, two visits to another shop and a
 * transfer. As the service does, the keywords of "Groceries" sort rows that the user did not
 * change, and the other rows wait for a category.
 */
function checkOf(changes: RowChange[]): ImportCheck {
  const lines: [number, string, string][] = [
    [8, "-42.10", "ALBERT HEIJN 1234"],
    [11, "-9.00", "JUMBO AMSTELVEEN BUITE"],
    [14, "-12.00", "JUMBO DIEMEN 0021"],
  ];
  const rows = lines.map(([line, amount, payee]) => {
    const changed = changes.find((change) => change.line === line);
    const keyword = groceries().keywords.find((k) => payee.startsWith(k.toUpperCase()));
    const name = changed?.category?.name ?? (keyword ? "Groceries" : "");
    return row(line, `2024-12-03,Main,${amount},expense,${name},${payee},,,`, {
      keyword: !changed && keyword ? keyword : null,
      errors: name ? [] : [{ column: "Category", message: "Choose a category." }],
      original: changed ? [`2024-12-03`, "Main", amount, "expense", "", payee, "", "", ""] : null,
    });
  });
  rows.push(
    row(17, "2024-12-03,Main,-500.00,transfer,,,Saving,,T17", { categoryChoice: "transfer" }),
  );
  const errors = rows.filter((r) => r.errors.length > 0).length;
  return {
    fileName: "MT940241203.STA",
    format: "mt940",
    firstDate: "2024-12-03",
    lastDate: "2024-12-03",
    accounts: [],
    newCategories: [],
    newTags: [],
    missingAccounts: [],
    errors,
    duplicates: 0,
    transactions: 4,
    rows,
    fingerprint: "abc",
  };
}

beforeEach(() => {
  server = new FakeServer();
  server.categories = [
    { ...category(1, "expense", "Groceries"), keywords: ["Albert Heijn"] },
    category(2, "expense", "Pets"),
    category(3, "income", "Salary"),
  ];
  server.answers["POST /imports/check"] = (body) => [200, checkOf(body.changes ?? [])];
  server.answers["PATCH /categories/1"] = (body) => {
    const changed: Category = { ...groceries(), ...body, version: groceries().version + 1 };
    server.categories = server.categories.map((c) => (c.id === 1 ? changed : c));
    return [200, changed];
  };
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const STATEMENT = ":20:ABN AMRO BANK NV\r\n:25:417164300\r\n";

async function start() {
  open("/import", server);
  const file = new File([STATEMENT], "MT940241203.STA");
  await user.upload(await screen.findByLabelText("File to import"), file);
  await screen.findByRole("heading", { name: /MT940241203\.STA/ });
}

const tableRow = (line: number) =>
  within(
    screen
      .getAllByRole("row")
      .find((r) => r.querySelector("th")?.textContent?.split(",")[0] === String(line))!,
  );

async function openCategory(line: number) {
  const name = new RegExp(`^Category of line ${line}:`);
  await user.click(await screen.findByRole("button", { name }));
  return within(screen.getByRole("group", { name: `Line ${line}` }));
}

const checks = () => server.received.filter((r) => r.path === "/imports/check");

test("the payee offers a keyword without the digits and signs at its end", () => {
  expect(keywordOfPayee("ALBERT HEIJN 1391")).toBe("ALBERT HEIJN");
  expect(keywordOfPayee("JUMBO DIEMEN 0021 ")).toBe("JUMBO DIEMEN");
  expect(keywordOfPayee("BCK*BAKKERIJ 12-3 /")).toBe("BCK*BAKKERIJ");
  expect(keywordOfPayee("Café Één 2")).toBe("Café Één");
  expect(keywordOfPayee("1234")).toBe("");
});

test("a row that a keyword sorted says which keyword", async () => {
  await start();
  expect(tableRow(8).getByRole("button", { name: /^Category of line 8: Groceries/ })).toBeTruthy();
  expect(tableRow(8).getByText("by keyword “Albert Heijn”")).toBeTruthy();
  expect(tableRow(11).queryByText(/^by keyword/)).toBeNull();
});

test("a keyword added from a row sorts the other rows, and the user's change stays", async () => {
  await start();
  const editor = await openCategory(11);
  await user.selectOptions(editor.getByLabelText("Category"), "Groceries");
  const adding = within(screen.getByRole("form", { name: "Add a keyword" }));
  const field = adding.getByLabelText("Keyword of Groceries");
  expect(field).toHaveProperty("value", "JUMBO AMSTELVEEN BUITE");
  await user.clear(field);
  await user.type(field, "JUMBO");
  const before = checks().length;
  await user.click(adding.getByRole("button", { name: "Add a keyword" }));

  expect((await screen.findByRole("status")).textContent).toBe(
    "“JUMBO” is a keyword of Groceries. The file is checked again.",
  );
  const patch = server.received.find((r) => r.method === "PATCH")!;
  expect(patch.path).toBe("/categories/1?version=1");
  expect(patch.body).toEqual({ keywords: ["Albert Heijn", "JUMBO"] });
  await waitFor(() => expect(checks().length).toBe(before + 1));
  expect(checks().at(-1)!.body.changes).toEqual([
    { line: 11, category: { type: "expense", name: "Groceries" }, tags: [] },
  ]);
  await waitFor(() => expect(tableRow(14).getByText("by keyword “JUMBO”")).toBeTruthy());
  expect(
    tableRow(14).getByRole("button", { name: /^Category of line 14: Groceries/ }),
  ).toBeTruthy();
  // The row the user changed is the user's, not the keyword's.
  expect(tableRow(11).queryByText(/^by keyword/)).toBeNull();
});

test("a keyword that the category has already is refused beside the field", async () => {
  const message = "The category has the keyword “albert heijn” already.";
  server.answers["PATCH /categories/1"] = () => [
    422,
    { code: "invalid", message, field: "keywords" },
  ];
  await start();
  const editor = await openCategory(11);
  await user.selectOptions(editor.getByLabelText("Category"), "Groceries");
  const adding = within(screen.getByRole("form", { name: "Add a keyword" }));
  const field = adding.getByLabelText("Keyword of Groceries");
  await user.clear(field);
  await user.type(field, "albert heijn");
  await user.click(adding.getByRole("button", { name: "Add a keyword" }));
  expect((await adding.findByRole("alert")).textContent).toBe(message);
  expect(field.getAttribute("aria-invalid")).toBe("true");
});

test("the offer of a keyword can be declined, and is not made without a category", async () => {
  await start();
  const editor = await openCategory(11);
  await user.selectOptions(editor.getByLabelText("Category"), "Pets");
  const adding = within(screen.getByRole("form", { name: "Add a keyword" }));
  expect(adding.getByLabelText("Keyword of Pets")).toBeTruthy();
  await user.click(adding.getByRole("button", { name: "No" }));
  expect(screen.queryByRole("form", { name: "Add a keyword" })).toBeNull();
  expect(server.received.filter((r) => r.method === "PATCH")).toHaveLength(0);
});

test("a transfer and a new category offer no keyword", async () => {
  await start();
  const transfer = await openCategory(17);
  expect(transfer.queryByRole("form", { name: "Add a keyword" })).toBeNull();
  await user.click(transfer.getByRole("button", { name: "Done" }));

  const editor = await openCategory(11);
  await user.click(editor.getByRole("button", { name: "New category" }));
  await user.type(editor.getByLabelText("New expense category"), "Supermarket");
  await user.click(editor.getByRole("button", { name: "Add" }));
  await waitFor(() =>
    expect(checks().at(-1)!.body.changes).toEqual([
      { line: 11, category: { type: "expense", name: "Supermarket" }, tags: [] },
    ]),
  );
  expect(screen.queryByRole("form", { name: "Add a keyword" })).toBeNull();
});
