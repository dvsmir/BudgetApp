import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ImportCheck } from "../api";
import { account, FakeServer, open } from "../testing";
import { csvOf, isMt940 } from "./ImportScreen";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

type Row = ImportCheck["rows"][number];
type Summary = ImportCheck["accounts"][number];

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

function main(changes: Partial<Summary> = {}): Summary {
  return {
    accountId: 1,
    name: "Main",
    currency: "EUR",
    transactions: 1,
    income: "0.00",
    expenses: "-42.10",
    refunds: "0.00",
    transfers: "0.00",
    values: "0.00",
    balanceNow: "1000.00",
    balanceAfter: "957.90",
    bank: null,
    ...changes,
  };
}

/** A check of a statement of "Main" with one card payment. */
function checkOf(changes: Partial<ImportCheck> = {}): ImportCheck {
  return {
    fileName: "MT940241203.STA",
    format: "mt940",
    firstDate: "2024-12-03",
    lastDate: "2024-12-03",
    accounts: [main()],
    newCategories: [],
    newTags: [],
    missingAccounts: [],
    errors: 0,
    duplicates: 0,
    transactions: 1,
    rows: [row(8, "2024-12-03,Main,-42.10,expense,Groceries,ALBERT HEIJN 1234,AMSTERDAM,,")],
    fingerprint: "abc",
    ...changes,
  };
}

const STATEMENT =
  "ABNANL2A\r\n940\r\nABNANL2A\r\n:20:ABN AMRO BANK NV\r\n:25:417164300\r\n:60F:C241202EUR120,00\r\n";

async function choose(chosen: File) {
  await user.upload(await screen.findByLabelText("File to import"), chosen);
}

const checks = () => server.received.filter((r) => r.path === "/imports/check");

test("statements are recognised by their content", () => {
  expect(isMt940(STATEMENT)).toBe(true);
  expect(isMt940("﻿:20:X\n")).toBe(true);
  expect(isMt940("Date,Account,Amount,Type\n2024-12-03,:20:,1,income\n")).toBe(false);
  expect(isMt940("a\nb\nc\nd\ne\n:20:X\n")).toBe(false);
});

test("a statement from the bank is checked like a CSV file", async () => {
  server.answers["POST /imports/check"] = () => [200, checkOf()];
  open("/import", server);
  const input = await screen.findByLabelText<HTMLInputElement>("File to import");
  expect(input.accept).toBe(".csv,text/csv,.sta,.940,.mt940,.txt");
  await choose(new File([STATEMENT], "MT940241203.STA"));
  expect(await screen.findByRole("heading", { name: /MT940241203\.STA/ })).toBeTruthy();
  expect(checks()[0]!.body).toEqual({
    fileName: "MT940241203.STA",
    content: STATEMENT,
    include: [],
  });
});

test("a statement in Windows-1252 keeps its letters", async () => {
  server.answers["POST /imports/check"] = () => [200, checkOf()];
  open("/import", server);
  // "Café de Paris" in Windows-1252: the é is a single byte that is not UTF-8.
  const text = new TextEncoder();
  const bytes = new Uint8Array([
    ...text.encode(`${STATEMENT}:61:2412031203D1,N426NONREF\r\n:86:Caf`),
    0xe9,
    ...text.encode(" de Paris  AMSTERDAM\r\n"),
  ]);
  await choose(new File([bytes], "MT940241203.STA"));
  await waitFor(() => expect(checks()).toHaveLength(1));
  expect(checks()[0]!.body.content).toContain(":86:Café de Paris  AMSTERDAM");
});

test("a CSV file in Windows-1252 is still refused", async () => {
  open("/import", server);
  const bytes = new Uint8Array([...new TextEncoder().encode("Date,Account\nCaf"), 0xe9, 0x0a]);
  await choose(new File([bytes], "old.csv", { type: "text/csv" }));
  expect((await screen.findByRole("alert")).textContent).toContain("not UTF-8");
  expect(checks()).toEqual([]);
});

/** A statement of the number 417164300, which no account has until the user acts. */
function missingNumber() {
  let found = false;
  const missing = {
    name: "417164300",
    rows: 2,
    firstDate: "2024-12-03",
    number: "417164300",
    currency: "EUR" as const,
    openingBalance: "120.00",
  };
  const error = { column: "Account", message: "No account has the number 417164300." };
  const rows = [
    row(8, "2024-12-03,417164300,-42.10,expense,Groceries,SHOP,,,"),
    row(10, "2024-12-04,417164300,-1.00,expense,Groceries,SHOP,,,"),
  ];
  server.answers["POST /imports/check"] = () =>
    found
      ? [200, checkOf({ rows, transactions: 2 })]
      : [
          200,
          checkOf({
            rows: rows.map((r) => ({ ...r, accountId: null, errors: [error] })),
            errors: 2,
            accounts: [],
            missingAccounts: [missing],
          }),
        ];
  server.answers["POST /accounts"] = (body) => {
    found = true;
    return [201, { id: 7, ...body }];
  };
  server.answers["PATCH /accounts/1"] = (body) => {
    found = true;
    return [200, { ...server.accounts[0], ...body, version: 2 }];
  };
}

test("the message of a statement says how its errors are solved", async () => {
  const choose12 = { column: "Category", message: "Choose a category." };
  const account = {
    column: "Account",
    message: "No account has the number 417164300.",
  };
  const missing = {
    name: "417164300",
    rows: 12,
    firstDate: "2024-12-03",
    number: "417164300",
    currency: "EUR" as const,
    openingBalance: "120.00",
  };
  const twelve = (errors: Row["errors"]) =>
    Array.from({ length: 12 }, (_, at) =>
      row(8 + 3 * at, "2024-12-03,Main,-1.00,expense,,NEW SHOP,,,", { errors }),
    );
  const csv = "save the rows as CSV, correct them and choose that file.";
  const cases: [Partial<ImportCheck>, string][] = [
    [{ rows: twelve([choose12]) }, `Choose a category for each row without one, or ${csv}`],
    [
      { rows: twelve([account, choose12]), missingAccounts: [missing] },
      `Choose a category for each row without one, and create the missing accounts below, or ${csv}`,
    ],
    [
      { rows: twelve([account]), missingAccounts: [missing] },
      `Create the missing accounts below, or ${csv}`,
    ],
  ];
  for (const [check, fixes] of cases) {
    server.answers["POST /imports/check"] = () => [
      200,
      checkOf({ ...check, errors: 12, transactions: 12 }),
    ];
    open("/import", server);
    await choose(new File([STATEMENT], "MT940241203.STA"));
    const alert = await screen.findByText(/12 rows have errors/, {
      selector: "p",
    });
    expect(alert.textContent).toContain(
      ": lines 8, 11, 14, 17, 20, 23, 26, 29, 32, 35 and 2 more.",
    );
    expect(alert.textContent).toContain(`Nothing can be imported until they are solved. ${fixes}`);
    cleanup();
  }
});

test("an account is created from the statement, with its number", async () => {
  missingNumber();
  open("/import", server);
  await choose(new File([STATEMENT], "MT940241203.STA"));
  const region = await screen.findByRole("region", { name: "Accounts that are not in the app" });
  expect(region.textContent).toContain("Number 417164300");
  expect(region.textContent).toContain("EUR, 2 rows");

  await user.click(within(region).getByRole("button", { name: "Create account" }));
  const form = within(region).getByRole("form", { name: "New account 417164300" });
  const currency = within(form).getByLabelText<HTMLSelectElement>("Currency");
  expect([currency.value, currency.disabled]).toEqual(["EUR", true]);
  expect(within(form).getByLabelText<HTMLInputElement>("Opening balance").value).toBe("120.00");
  expect(within(form).getByLabelText<HTMLInputElement>("Opening date").value).toBe("2024-12-03");
  await user.type(within(form).getByLabelText("Name"), "Joint EUR");
  await user.click(within(form).getByRole("button", { name: "Create account" }));

  expect(await screen.findByRole("button", { name: "Import 2 transactions" })).toBeTruthy();
  expect(server.received.find((r) => r.path === "/accounts")!.body).toEqual({
    name: "Joint EUR",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "120.00",
    openingDate: "2024-12-03",
    bankNumber: "417164300",
  });
  expect(checks()).toHaveLength(2);
});

test("the number is given to an account in its currency that has none", async () => {
  missingNumber();
  server.accounts = [
    account(1, "Main", "EUR", "onBudget"),
    account(2, "Dollars", "USD", "onBudget"),
    { ...account(3, "Savings", "EUR", "onBudget"), bankNumber: "123456789" },
    account(4, "Old", "EUR", "onBudget", "0.00", true),
  ];
  open("/import", server);
  await choose(new File([STATEMENT], "MT940241203.STA"));
  const region = await screen.findByRole("region", { name: "Accounts that are not in the app" });
  await user.click(within(region).getByRole("button", { name: "Use for an account" }));
  const form = within(region).getByRole("form", { name: "Number 417164300 for an account" });
  const offered = within(form).getAllByRole("option").map((o) => o.textContent);
  expect(offered).toEqual(["Main"]);
  await user.click(within(form).getByRole("button", { name: "Give it the number" }));

  expect(await screen.findByRole("button", { name: "Import 2 transactions" })).toBeTruthy();
  const changed = server.received.find((r) => r.method === "PATCH")!;
  expect(changed).toEqual({
    method: "PATCH",
    path: "/accounts/1?version=1",
    body: { bankNumber: "417164300" },
  });
  expect(checks()).toHaveLength(2);
});

test("an added side of a transfer is marked", async () => {
  server.answers["POST /imports/check"] = () => [
    200,
    checkOf({
      rows: [
        row(8, "2024-12-03,Main,-500.00,transfer,,,Saving,,T8"),
        row(8, "2024-12-03,Savings,500.00,transfer,,,,,T8", { accountId: 2, added: true }),
      ],
    }),
  ];
  open("/import", server);
  await choose(new File([STATEMENT], "MT940241203.STA"));
  const table = await screen.findByRole("table", { name: "Rows of the file" });
  const rows = within(table).getAllByRole("row").slice(1);
  expect(rows).toHaveLength(2);
  expect(rows.map((r) => within(r).getByRole("rowheader").textContent)).toEqual(["8", "8"]);
  expect(rows[0]!.textContent).not.toContain("added");
  expect(rows[1]!.textContent).toContain("added: other side of the transfer");
});

test("the bank's balance is shown, and whether it matches", async () => {
  const bank = { date: "2024-12-31", balance: "2318.40", appBalance: "2318.40", difference: "0.00" };
  server.answers["POST /imports/check"] = () => [
    200,
    checkOf({
      accounts: [
        main({ bank }),
        main({
          accountId: 2,
          name: "Savings",
          bank: { ...bank, appBalance: "2000.00", difference: "318.40" },
        }),
      ],
    }),
  ];
  open("/import", server);
  await choose(new File([STATEMENT], "MT940241203.STA"));
  const summary = await screen.findByRole("table", { name: "Per account" });
  expect(within(summary).getByRole("columnheader", { name: "At the bank" })).toBeTruthy();
  const matching = within(summary).getByRole("row", { name: /Main/ });
  expect(matching.textContent).toContain("2,318.40");
  expect(matching.textContent).toContain("matches the bank");
  const differing = within(summary).getByRole("row", { name: /Savings/ });
  expect(differing.textContent).not.toContain("matches");
  expect(differing.textContent).toContain("The app has €2,000.00 then, a difference of €318.40");
  // A difference does not block the import.
  expect(screen.getByRole("button", { name: "Import 1 transaction" })).toBeTruthy();
});

test("a CSV check has no bank column and nothing to save", async () => {
  server.answers["POST /imports/check"] = () => [
    200,
    checkOf({ fileName: "march.csv", format: "csv" }),
  ];
  open("/import", server);
  await choose(new File(["Date,Account,Amount,Type\n"], "march.csv"));
  const summary = await screen.findByRole("table", { name: "Per account" });
  expect(within(summary).queryByRole("columnheader", { name: "At the bank" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Save as CSV" })).toBeNull();
});

test("the rows are saved as CSV without the skipped duplicates", async () => {
  const rows = [
    row(8, "2024-12-03,Main,-42.10,expense,Groceries,ALBERT HEIJN 1234,AMSTERDAM,,"),
    row(10, "2024-12-03,Main,-5.00,expense,Groceries,SHOP,,,", { duplicate: true }),
    row(12, "2024-12-04,Main,-6.00,expense,Groceries,SHOP,,,", { duplicate: true, included: true }),
    row(14, "2024-12-04,Main,-1.00,expense,Groceries,SHOP,x,,", {
      values: ["2024-12-04", "Main", "-1.00", "expense", "Groceries", "J, DE VRIES", 'say "hi"', "", ""],
      errors: [{ column: "Category", message: "This category is archived." }],
    }),
  ];
  server.answers["POST /imports/check"] = () => [200, checkOf({ rows, errors: 1, duplicates: 2 })];
  const saved: Blob[] = [];
  // Missing in jsdom.
  Object.assign(URL, {
    createObjectURL: (blob: Blob) => {
      saved.push(blob);
      return "blob:saved";
    },
    revokeObjectURL: () => {},
  });
  const names: string[] = [];
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
    names.push(this.download);
  });
  open("/import", server);
  await choose(new File([STATEMENT], "MT940241203.STA"));
  // Also when rows have errors.
  await user.click(await screen.findByRole("button", { name: "Save as CSV" }));

  expect(names).toEqual(["MT940241203.csv"]);
  expect(await saved[0]!.text()).toBe(
    [
      "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group",
      "2024-12-03,Main,-42.10,expense,Groceries,ALBERT HEIJN 1234,AMSTERDAM,,",
      "2024-12-04,Main,-6.00,expense,Groceries,SHOP,,,",
      '2024-12-04,Main,-1.00,expense,Groceries,"J, DE VRIES","say ""hi""",,',
      "",
    ].join("\n"),
  );
  expect(csvOf(checkOf({ rows: [] }))).toBe("Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n");
});
