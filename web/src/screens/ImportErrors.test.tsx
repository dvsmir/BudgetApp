import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ImportCheck, RowChange } from "../api";
import { FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();
/** The row headers that were brought into view. */
let scrolled: string[];

beforeEach(() => {
  server = new FakeServer();
  scrolled = [];
  // The test DOM does not lay out, so it has no scrolling of its own.
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolled.push(this.textContent ?? "");
  };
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

const NO_TYPE = [{ column: "Type", message: "Enter a type." }];

/** A file of 600 rows of "Main", line 2 to 601, with an error on each of the lines given. */
function rows(wrong: number[], more: (line: number) => Partial<Row> = () => ({})): Row[] {
  return Array.from({ length: 600 }, (_, at) => {
    const line = at + 2;
    return wrong.includes(line)
      ? row(line, `2026-03-02,Main,-1.00,,Food,Shop ${line},,,`, { errors: NO_TYPE, ...more(line) })
      : row(line, `2026-03-02,Main,-1.00,expense,Food,Shop ${line},,,`, more(line));
  });
}

function checkOf(rows: Row[]): ImportCheck {
  const lines = new Set(rows.filter((r) => r.errors.length > 0).map((r) => r.line));
  return {
    fileName: "long.csv",
    format: "csv",
    firstDate: "2026-03-02",
    lastDate: "2026-03-02",
    accounts: [
      {
        accountId: 1,
        name: "Main",
        currency: "EUR",
        transactions: rows.length,
        income: "0.00",
        expenses: "-600.00",
        refunds: "0.00",
        transfers: "0.00",
        values: "0.00",
        balanceNow: "1000.00",
        balanceAfter: "400.00",
        bank: null,
      },
      {
        accountId: 2,
        name: "Savings",
        currency: "EUR",
        transactions: 0,
        income: "0.00",
        expenses: "0.00",
        refunds: "0.00",
        transfers: "0.00",
        values: "0.00",
        balanceNow: "0.00",
        balanceAfter: "0.00",
        bank: null,
      },
    ],
    newCategories: [],
    newTags: [],
    missingAccounts: [],
    errors: lines.size,
    duplicates: rows.filter((r) => r.duplicate).length,
    transactions: rows.length,
    rows,
    fingerprint: "f",
  };
}

async function start(check: ImportCheck | ((changes: RowChange[]) => ImportCheck)) {
  server.answers["POST /imports/check"] = (body) => [
    200,
    typeof check === "function" ? check(body.changes ?? []) : check,
  ];
  open("/import", server);
  const header = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group";
  await user.upload(
    await screen.findByLabelText("File to import"),
    new File([header], "long.csv", { type: "text/csv" }),
  );
  return screen.findByRole("alert");
}

const table = () => screen.getByRole("table", { name: "Rows of the file" });
/** The texts of the row headers. Faster than roles on hundreds of rows. */
const headers = () =>
  [...table().querySelectorAll("tbody th[scope=row]")].map((h) => h.textContent);
const header = (text: string) =>
  [...table().querySelectorAll<HTMLElement>("tbody th[scope=row]")].find(
    (h) => h.textContent === text,
  );

test("the message lists the lines with errors, in the order of the file", async () => {
  const alert = await start(checkOf(rows([450, 12, 601])));
  expect(alert.textContent).toContain("3 rows have errors: lines 12, 450 and 601.");
  const lines = within(alert).getAllByRole("button", { name: /^Go to line/ });
  expect(lines.map((b) => b.textContent)).toEqual(["12", "450", "601"]);
});

test("one line is a line, and an added side of a transfer does not list its line again", async () => {
  const all = rows([]);
  all.splice(10, 0, row(12, "2026-03-02,Savings,1.00,transfer,,,,,T", { added: true }));
  all[10] = row(12, "2026-03-02,Main,-1.00,transfer,,,,,T", { errors: NO_TYPE });
  all[11] = row(12, "2026-03-02,Savings,1.00,transfer,,,,,T", { added: true, errors: NO_TYPE });
  const check = { ...checkOf(all), errors: 1 };
  const alert = await start(check);
  expect(alert.textContent).toContain("1 row has an error: line 12.");
});

test("with many errors, the first 10 are listed and the rest counted", async () => {
  const wrong = Array.from({ length: 40 }, (_, at) => 10 + at * 10);
  const alert = await start(checkOf(rows(wrong)));
  expect(alert.textContent).toContain(
    "40 rows have errors: lines 10, 20, 30, 40, 50, 60, 70, 80, 90, 100 and 30 more.",
  );
  expect(within(alert).getAllByRole("button", { name: /^Go to line/ })).toHaveLength(10);
});

test("a new check lists only the lines that still have errors", async () => {
  // Line 12 has an archived category. Choosing another one fixes it.
  const archived = [{ column: "Category", message: "This category is archived." }];
  const check = (changes: RowChange[]) =>
    checkOf(
      rows([450], (line) =>
        line !== 12
          ? {}
          : changes.some((c) => c.line === 12)
            ? { categoryChoice: "expense" }
            : { categoryChoice: "expense", errors: archived },
      ),
    );
  const alert = await start(check);
  expect(alert.textContent).toContain("2 rows have errors: lines 12 and 450.");
  await user.click(within(alert).getByRole("button", { name: "Go to line 12" }));
  await user.click(screen.getByRole("button", { name: /^Category of line 12:/ }));
  const editor = within(screen.getByRole("group", { name: "Line 12" }));
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toContain("1 row has an error: line 450."),
  );
});

test("a line beyond the rows shown is shown, brought into view and focused", async () => {
  const alert = await start(checkOf(rows([12, 450, 601])));
  expect(header("450, has an error")).toBeUndefined();
  await user.click(within(alert).getByRole("button", { name: "Go to line 450" }));
  await waitFor(() => expect(header("450, has an error")).toBeDefined());
  expect(document.activeElement).toBe(header("450, has an error"));
  expect(scrolled).toEqual(["450, has an error"]);
  // Up to the next step of 200 rows, so that "Load more" goes on from there.
  expect(headers()).toHaveLength(600);
  const cells = header("450, has an error")!.closest("tr")!.querySelectorAll("td");
  expect(cells[3]!.textContent).toBe("Enter a type.");
});

test("a line hidden by the filters shows all rows of all accounts first", async () => {
  const check = checkOf(
    rows([12], (line) => ({
      accountId: line === 12 ? 2 : 1,
      duplicate: line === 30,
    })),
  );
  const alert = await start(check);
  await user.selectOptions(screen.getByLabelText("Show"), "duplicates");
  await user.selectOptions(screen.getByLabelText("Account"), "Main");
  expect(headers()).toEqual(["30"]);

  await user.click(within(alert).getByRole("button", { name: "Go to line 12" }));
  await waitFor(() => expect(document.activeElement).toBe(header("12, has an error")));
  expect((screen.getByLabelText("Show") as HTMLSelectElement).value).toBe("all");
  expect((screen.getByLabelText("Account") as HTMLSelectElement).value).toBe("");
  expect(headers()).toHaveLength(200);
});

test("a filter that shows the line is kept, and another row's editor is closed", async () => {
  const check = checkOf(rows([12, 450], () => ({ categoryChoice: "expense" })));
  const alert = await start(check);
  await user.selectOptions(screen.getByLabelText("Show"), "errors");
  await user.click(screen.getByRole("button", { name: /^Category of line 12:/ }));
  expect(screen.getByRole("group", { name: "Line 12" })).toBeTruthy();

  await user.click(within(alert).getByRole("button", { name: "Go to line 450" }));
  expect(document.activeElement?.textContent).toBe("450, has an error");
  expect((screen.getByLabelText("Show") as HTMLSelectElement).value).toBe("errors");
  expect(screen.queryByRole("group", { name: "Line 12" })).toBeNull();
});

test("a new check after going to a line moves neither the focus nor the page", async () => {
  const check = (changes: RowChange[]) =>
    checkOf(rows([12, 450], () => ({ categoryChoice: "expense" })).map((r) => {
      const change = changes.find((c) => c.line === r.line);
      if (!change) return r;
      const values = [...r.values];
      values[4] = change.category?.name ?? "";
      return { ...r, values };
    }));
  const alert = await start(check);
  await user.click(within(alert).getByRole("button", { name: "Go to line 450" }));
  expect(scrolled).toHaveLength(1);

  const three = within(header("3")!.closest("tr")!);
  await user.click(three.getByRole("button", { name: /^Category of line 3:/ }));
  const editor = within(screen.getByRole("group", { name: "Line 3" }));
  await user.selectOptions(editor.getByLabelText("Category"), "Food");
  await waitFor(() => expect(screen.queryByText("Checking…")).toBeNull());
  expect(scrolled).toHaveLength(1);
  expect(document.activeElement?.textContent).not.toBe("450, has an error");
});

test("Show only these shows the rows with errors of every account", async () => {
  const check = checkOf(rows([12, 450, 601], (line) => ({ accountId: line === 450 ? 2 : 1 })));
  const alert = await start(check);
  await user.selectOptions(screen.getByLabelText("Account"), "Main");
  await user.click(within(alert).getByRole("button", { name: "Show only these" }));
  expect(headers()).toEqual(["12, has an error", "450, has an error", "601, has an error"]);
  expect((screen.getByLabelText("Account") as HTMLSelectElement).value).toBe("");
  // It is not offered while the table shows just that.
  expect(within(screen.getByRole("alert")).queryByRole("button", { name: "Show only these" }))
    .toBeNull();
  await user.selectOptions(screen.getByLabelText("Show"), "all");
  expect(within(screen.getByRole("alert")).getByRole("button", { name: "Show only these" }))
    .toBeTruthy();
});

test("a row with an error is marked as a whole, and a duplicate is not", async () => {
  await start(checkOf(rows([3], (line) => ({ duplicate: line === 4 }))));
  const error = within(table()).getByRole("rowheader", { name: "3, has an error" });
  expect(error.closest("tr")?.dataset.status).toBe("error");
  const duplicate = within(table()).getByRole("rowheader", { name: "4" });
  expect(duplicate.closest("tr")?.dataset.status).toBe("duplicate");
  // The cell of the error stays marked, with its message.
  const cells = within(error.closest("tr")!).getAllByRole("cell");
  expect(cells[3]!.textContent).toBe("Enter a type.");
  expect(cells[3]!.dataset.bad).toBe("true");
});
