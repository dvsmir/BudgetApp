import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ImportCheck } from "../api";
import { FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const HEADER = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group";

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
    ...changes,
  };
}

/** A check of a file without errors: two rows in "Main". */
function checkOf(changes: Partial<ImportCheck> = {}): ImportCheck {
  return {
    fileName: "march.csv",
    format: "csv",
    firstDate: "2026-03-02",
    lastDate: "2026-03-05",
    accounts: [
      {
        accountId: 1,
        name: "Main",
        currency: "EUR",
        transactions: 2,
        income: "2500.00",
        expenses: "-42.10",
        refunds: "0.00",
        transfers: "0.00",
        values: "0.00",
        balanceNow: "1000.00",
        balanceAfter: "3457.90",
        bank: null,
      },
    ],
    newCategories: [{ name: "Bikes", type: "expense" }],
    newTags: ["Holiday"],
    missingAccounts: [],
    errors: 0,
    duplicates: 0,
    transactions: 2,
    rows: [
      row(2, "2026-03-02,Main,-42.10,expense,Bikes,Lidl,,Holiday,", { newNames: true }),
      row(3, "2026-03-05,Main,2500.00,income,Salary,,,,"),
    ],
    fingerprint: "abc",
    ...changes,
  };
}

function file(text: string, name = "march.csv") {
  return new File([text], name, { type: "text/csv" });
}

async function choose(chosen: File) {
  await user.upload(await screen.findByLabelText("File to import"), chosen);
}

const checks = () => server.received.filter((r) => r.path === "/imports/check");

test("Import is next to Add, and going back keeps the filters", async () => {
  const page = open("/transactions?account=1&type=expense", server);
  await user.click(await screen.findByRole("link", { name: "Import" }));
  expect(page.address()).toBe("/import?account=1&type=expense");
  expect(await screen.findByRole("heading", { name: "Import" })).toBeTruthy();
  // The list of transactions is gone, and the menu still shows where the page belongs.
  expect(screen.queryByRole("searchbox", { name: "Search transactions" })).toBeNull();
  const menu = screen.getByRole("navigation", { name: "Main" });
  expect(within(menu).getByRole("link", { name: "Transactions" }).ariaCurrent).toBe("page");

  await user.click(screen.getByRole("link", { name: "Back to transactions" }));
  expect(page.address()).toBe("/transactions?account=1&type=expense");
});

test("a chosen file is checked, and the check is shown", async () => {
  server.answers["POST /imports/check"] = () => [200, checkOf()];
  open("/import", server);
  const content = `${HEADER}\n2026-03-02,Main,-42.10,expense,Bikes,Lidl,,Holiday,\n`;
  // The byte order mark is read as a mark, not as text.
  await choose(file(`\uFEFF${content}`));

  expect(await screen.findByRole("heading", { name: /march\.csv/ })).toBeTruthy();
  expect(checks()).toEqual([
    {
      method: "POST",
      path: "/imports/check",
      body: { fileName: "march.csv", content, include: [] },
    },
  ]);
  expect(screen.getByText(/2 rows/)).toBeTruthy();

  const summary = screen.getByRole("table", { name: "Per account" });
  const main = within(summary).getByRole("row", { name: /Main/ });
  expect(main.textContent).toContain("1,000.00");
  expect(main.textContent).toContain("3,457.90");

  expect(screen.getByRole("heading", { name: "New categories" })).toBeTruthy();
  expect(screen.getByText("Bikes", { selector: ".new-names li, .new-names li *" })).toBeTruthy();
  expect(screen.getByText("Holiday", { selector: ".new-names li" })).toBeTruthy();

  const rows = within(screen.getByRole("table", { name: "Rows of the file" })).getAllByRole("row");
  expect(rows).toHaveLength(3);
  expect(rows[1]!.textContent).toContain("Lidl");
  expect(screen.getByRole("button", { name: "Import 2 transactions" })).toBeTruthy();
});

test("a file in another encoding is not sent", async () => {
  open("/import", server);
  // "Café" in Windows-1252: the é is a single byte that is not UTF-8.
  const bytes = new Uint8Array([...new TextEncoder().encode(`${HEADER}\nCaf`), 0xe9, 0x0a]);
  await choose(new File([bytes], "old.csv", { type: "text/csv" }));
  expect((await screen.findByRole("alert")).textContent).toContain("not UTF-8");
  expect(checks()).toEqual([]);
});

test("a file of more than 10 MB is not sent", async () => {
  open("/import", server);
  const big = file("x");
  Object.defineProperty(big, "size", { value: 10 * 1024 * 1024 + 1 });
  await choose(big);
  expect((await screen.findByRole("alert")).textContent).toContain("at most 10 MB");
  expect(checks()).toEqual([]);
});

test("an error of the whole file is shown", async () => {
  server.answers["POST /imports/check"] = () => [
    422,
    { code: "invalid", field: "content", message: "The file has no column Amount." },
  ];
  open("/import", server);
  await choose(file("Date,Account\n"));
  expect((await screen.findByRole("alert")).textContent).toContain("no column Amount");
  expect(screen.queryByRole("button", { name: /^Import/ })).toBeNull();
});

test("an error is beside its column, and the file cannot be imported", async () => {
  const rows = Array.from({ length: 2000 }, (_, at) =>
    row(at + 2, `2026-03-02,Main,-1.00,expense,Food,Shop ${at},,,`),
  );
  for (const line of [10, 191, 2001]) {
    rows[line - 2] = row(line, "2026-03-02,Main,-1.00,,Food,,,,", {
      errors: [{ column: "Type", message: "Enter a type." }],
    });
  }
  server.answers["POST /imports/check"] = () => [200, checkOf({ rows, errors: 3 })];
  open("/import", server);
  await choose(file(HEADER));

  expect((await screen.findByRole("alert")).textContent).toContain(
    "3 rows have errors: lines 10, 191 and 2001. Show only these. Nothing can be imported until the file is corrected.",
  );
  expect(screen.queryByRole("button", { name: /^Import/ })).toBeNull();

  // The rows come in parts.
  const table = screen.getByRole("table", { name: "Rows of the file" });
  expect(within(table).getAllByRole("row")).toHaveLength(201);

  await user.selectOptions(screen.getByLabelText("Show"), "Rows with errors");
  const shown = within(table).getAllByRole("row").slice(1);
  expect(shown.map((r) => within(r).getAllByRole("rowheader")[0]!.textContent)).toEqual([
    "10, has an error",
    "191, has an error",
    "2001, has an error",
  ]);
  // The message is in the cell of the column Type, the fifth after the line.
  const cells = within(shown[1]!).getAllByRole("cell");
  expect(cells[3]!.textContent).toBe("Enter a type.");
  expect(cells[3]!.dataset.bad).toBe("true");
});

test("rows can be limited to one account or to new names", async () => {
  const rows = [
    row(2, "2026-03-02,Main,-1.00,expense,Bikes,,,,", { newNames: true }),
    row(3, "2026-03-02,Savings,-2.00,expense,Food,,,,", { accountId: 2 }),
    row(4, "2026-03-02,Main,-3.00,expense,Food,,,,"),
  ];
  const accounts = [
    checkOf().accounts[0]!,
    { ...checkOf().accounts[0]!, accountId: 2, name: "Savings" },
  ];
  server.answers["POST /imports/check"] = () => [200, checkOf({ rows, accounts })];
  open("/import", server);
  await choose(file(HEADER));
  const table = await screen.findByRole("table", { name: "Rows of the file" });
  const lines = () =>
    within(table)
      .getAllByRole("row")
      .slice(1)
      .map((r) => within(r).getAllByRole("rowheader")[0]!.textContent);

  await user.selectOptions(screen.getByLabelText("Account"), "Savings");
  expect(lines()).toEqual(["3"]);
  await user.selectOptions(screen.getByLabelText("Account"), "All accounts");
  await user.selectOptions(screen.getByLabelText("Show"), "New categories or tags");
  expect(lines()).toEqual(["2"]);
});

test("a possible duplicate can be included, with every row of its transfer", async () => {
  const rows = [
    row(2, "2026-03-09,Main,-300.00,transfer,,,,,T1", { duplicate: true }),
    row(3, "2026-03-10,Rubles,27000.00,transfer,,,,,T1", { duplicate: true, accountId: 2 }),
    row(4, "2026-03-11,Main,-5.00,expense,Food,,,,"),
  ];
  server.answers["POST /imports/check"] = (body) => {
    const included = body.include.length > 0;
    const marked = rows.map((r) => (r.duplicate ? { ...r, included } : r));
    return [200, checkOf({ rows: marked, duplicates: 1, transactions: included ? 2 : 1 })];
  };
  open("/import", server);
  await choose(file(HEADER));
  expect(await screen.findByText(/1 transaction is a possible duplicate/)).toBeTruthy();
  expect(screen.getByRole("button", { name: "Import 1 transaction" })).toBeTruthy();

  const boxes = screen.getAllByRole("checkbox", { name: "Possible duplicate" });
  expect(boxes).toHaveLength(2);
  await user.click(boxes[0]!);
  expect(await screen.findByRole("button", { name: "Import 2 transactions" })).toBeTruthy();
  expect(checks().at(-1)!.body.include).toEqual([2, 3]);
  expect(screen.getAllByRole("checkbox", { name: "Included" })).toHaveLength(2);

  await user.click(screen.getAllByRole("checkbox", { name: "Included" })[1]!);
  expect(await screen.findByRole("button", { name: "Import 1 transaction" })).toBeTruthy();
  expect(checks().at(-1)!.body.include).toEqual([]);
});

test("an import sends the fingerprint and says how many were imported", async () => {
  server.answers["POST /imports/check"] = () => [200, checkOf()];
  server.answers["POST /imports"] = () => [201, { id: 7, transactions: 2 }];
  const page = open("/import?account=1", server);
  const content = `${HEADER}\n`;
  await choose(file(content));
  server.imports = [
    {
      id: 7,
      fileName: "march.csv",
      createdBy: "Anna",
      createdAt: "2026-12-15T18:46:19Z",
      transactions: 2,
      changed: 0,
    },
  ];
  await user.click(await screen.findByRole("button", { name: "Import 2 transactions" }));

  const done = await screen.findByRole("status", { name: "" });
  expect(done.textContent).toContain("Imported 2 transactions.");
  const sent = server.received.find((r) => r.path === "/imports")!;
  expect(sent.body).toEqual({ fileName: "march.csv", content, include: [], fingerprint: "abc" });
  // The check is gone, and the list of imports starts with the new one.
  expect(screen.queryByRole("table", { name: "Rows of the file" })).toBeNull();
  const list = await screen.findByRole("region", { name: "Earlier imports" });
  expect(within(list).getAllByRole("listitem")[0]!.textContent).toContain("march.csv");
  expect(within(list).getAllByRole("listitem")[0]!.textContent).toContain("Anna");

  await user.click(within(done).getByRole("link", { name: "See the transactions" }));
  expect(page.address()).toBe("/transactions?account=1");
});

test("when the data changed meanwhile, the new check is shown", async () => {
  server.answers["POST /imports/check"] = () => [200, checkOf()];
  const changed = checkOf({
    duplicates: 1,
    transactions: 1,
    fingerprint: "def",
    rows: [
      row(2, "2026-03-02,Main,-42.10,expense,Bikes,Lidl,,Holiday,", { duplicate: true }),
      row(3, "2026-03-05,Main,2500.00,income,Salary,,,,"),
    ],
  });
  server.answers["POST /imports"] = () => [409, changed];
  open("/import", server);
  await choose(file(HEADER));
  await user.click(await screen.findByRole("button", { name: "Import 2 transactions" }));

  expect((await screen.findByRole("alert")).textContent).toContain(
    "The data changed since the check, so nothing was imported.",
  );
  expect(screen.getByRole("checkbox", { name: "Possible duplicate" })).toBeTruthy();

  server.answers["POST /imports"] = () => [201, { id: 8, transactions: 1 }];
  await user.click(screen.getByRole("button", { name: "Import 1 transaction" }));
  await waitFor(() => expect(server.received.at(-1)!.body.fingerprint).toBe("def"));
});

test("undo asks first, and says how many were changed after the import", async () => {
  server.imports = [
    {
      id: 3,
      fileName: "2025.csv",
      createdBy: "Boris",
      createdAt: "2026-12-01T09:00:00Z",
      transactions: 2045,
      changed: 2,
    },
    {
      id: 2,
      fileName: "2024.csv",
      createdBy: "Anna",
      createdAt: "2026-11-01T09:00:00Z",
      transactions: 1,
      changed: 0,
    },
  ];
  server.answers["DELETE /imports/3"] = () => {
    server.imports = server.imports.slice(1);
    return [204, null];
  };
  open("/import", server);
  const list = await screen.findByRole("region", { name: "Earlier imports" });
  const first = within(list).getAllByRole("listitem")[0]!;
  expect(first.textContent).toContain("2025.csv");
  expect(first.textContent).toContain("Boris");
  expect(first.textContent).toContain("2045 transactions");

  await user.click(within(first).getByRole("button", { name: "Undo" }));
  const question = within(first).getByRole("group");
  expect(question.ariaLabel).toBe(
    "Undo this import and delete its 2045 transactions? 2 of them were changed after the import.",
  );
  expect(server.received).toEqual([]);
  await user.click(within(question).getByRole("button", { name: "Undo" }));

  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  expect(within(list).getByRole("listitem").textContent).toContain("2024.csv");
  expect(server.received).toEqual([{ method: "DELETE", path: "/imports/3", body: null }]);
});

/** A file whose rows name "Emergency fund", which does not exist until it is created. */
function missingFund() {
  let created = false;
  server.answers["POST /accounts"] = (body) => {
    created = true;
    return [201, { id: 7, ...body }];
  };
  server.answers["POST /imports/check"] = () => {
    const error = { column: "Account", message: "There is no account with this name." };
    const rows = [
      row(2, "2026-01-05,Emergency fund,-1.00,expense,Food,,,,", { accountId: null }),
      row(3, "2026-01-02,Emergency fund,-2.00,expense,Food,,,,", { accountId: null }),
    ].map((r) => (created ? { ...r, accountId: 7 } : { ...r, errors: [error] }));
    return created
      ? [200, checkOf({ rows, missingAccounts: [] })]
      : [
          200,
          checkOf({
            rows,
            errors: 2,
            missingAccounts: [
              {
                name: "Emergency fund",
                rows: 2,
                firstDate: "2026-01-02",
                number: null,
                currency: null,
                openingBalance: null,
              },
            ],
          }),
        ];
  };
}

test("a missing account is created on the page, and the file is checked again", async () => {
  missingFund();
  open("/import", server);
  await choose(file(HEADER));
  const missing = await screen.findByRole("region", { name: "Accounts that are not in the app" });
  expect(missing.textContent).toContain("Emergency fund");
  expect(missing.textContent).toContain("2 rows");
  expect(screen.queryByRole("button", { name: /^Import \d/ })).toBeNull();

  await user.click(within(missing).getByRole("button", { name: "Create account" }));
  const form = within(missing).getByRole("form", { name: "New account Emergency fund" });
  expect(within(form).getByLabelText<HTMLInputElement>("Opening date").value).toBe("2026-01-02");
  await user.selectOptions(within(form).getByLabelText("Currency"), "EUR");
  await user.click(within(form).getByRole("button", { name: "Create Emergency fund" }));

  expect(await screen.findByRole("button", { name: "Import 2 transactions" })).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Accounts that are not in the app" })).toBeNull();
  const created = server.received.find((r) => r.path === "/accounts")!;
  expect(created.body).toEqual({
    name: "Emergency fund",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2026-01-02",
  });
  // The same file is checked again, without choosing it again.
  expect(checks()).toHaveLength(2);
  expect(checks()[1]!.body).toEqual(checks()[0]!.body);
});

test("a missing account that is not created stays missing", async () => {
  missingFund();
  open("/import", server);
  await choose(file(HEADER));
  const missing = await screen.findByRole("region", { name: "Accounts that are not in the app" });
  await user.click(within(missing).getByRole("button", { name: "Create account" }));
  await user.click(within(missing).getByRole("button", { name: "Cancel" }));
  expect(within(missing).queryByRole("form")).toBeNull();
  expect(server.received.filter((r) => r.path === "/accounts")).toEqual([]);
  expect((await screen.findAllByRole("alert"))[0]!.textContent).toContain("2 rows have errors");
});

test("an archived account is not offered to be created", async () => {
  const archived = { column: "Account", message: "This account is archived." };
  server.answers["POST /imports/check"] = () => [
    200,
    checkOf({
      rows: [row(2, "2026-01-05,Old,-1.00,expense,Food,,,,", { errors: [archived] })],
      errors: 1,
    }),
  ];
  open("/import", server);
  await choose(file(HEADER));
  expect(await screen.findByText("This account is archived.")).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Accounts that are not in the app" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Create account" })).toBeNull();
});
