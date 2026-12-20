import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ImportCheck, RowChange } from "../api";
import { FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

type Row = ImportCheck["rows"][number];

const TYPES = { interest: "interest", dividend: "dividend", costs: "costs", market: "change" };

function row(line: number, values: string, payeeKey: string | null = "broker"): Row {
  return {
    line,
    values: values.split(","),
    errors: [],
    accountId: 3,
    duplicate: false,
    included: false,
    newNames: false,
    recorded: null,
    added: false,
    original: null,
    payeeKey,
    categoryChoice: "reason",
    dividendFits: !values.split(",")[2]!.startsWith("-"),
  };
}

/** A statement of "Brokerage": twelve payouts of a broker, a fee and interest of the bank. */
const ROWS: Row[] = [
  ...Array.from({ length: 12 }, (_, i) =>
    row(10 + i * 3, `2024-${String(i + 1).padStart(2, "0")}-15,Brokerage,40.00,interest,,BROKER,,,`),
  ),
  row(50, "2024-12-20,Brokerage,-2.00,costs,,BROKER,Fee,,"),
  row(53, "2024-12-31,Brokerage,1.20,interest,,ABN AMRO BANK N.V.,RENTE,,", "abn amro bank n v"),
];

function checkOf(changes: RowChange[] = []): ImportCheck {
  const rows = ROWS.map((r) => {
    const change = changes.find((c) => c.line === r.line);
    if (!change?.reason) return r;
    const values = [...r.values];
    values[3] = TYPES[change.reason];
    const same = values.every((v, i) => v === r.values[i]);
    return { ...r, values, original: same ? null : r.values };
  });
  return {
    fileName: "MT940241231.STA",
    format: "mt940",
    firstDate: "2024-01-15",
    lastDate: "2024-12-31",
    accounts: [],
    newCategories: [],
    newTags: [],
    missingAccounts: [],
    errors: 0,
    duplicates: 0,
    transactions: rows.length,
    rows,
    fingerprint: `f${changes.length}`,
  };
}

beforeEach(() => {
  server = new FakeServer();
  server.answers["POST /imports/check"] = (body) => [200, checkOf(body.changes)];
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function start() {
  open("/import", server);
  await user.upload(
    await screen.findByLabelText("File to import"),
    new File(["ABNANL2A\r\n940\r\n:20:ABN AMRO BANK NV\r\n:25:417164300\r\n"], "MT940241231.STA"),
  );
  await screen.findByRole("table", { name: "Rows of the file" });
}

const sent = (): RowChange[] =>
  server.received.filter((r) => r.path === "/imports/check").at(-1)?.body.changes ?? [];

async function openReason(line: number) {
  const name = new RegExp(`^Type of line ${line}:`);
  await user.click(await screen.findByRole("button", { name }));
  return within(screen.getByRole("group", { name: `Line ${line}` }));
}

const options = (editor: ReturnType<typeof within>) =>
  [...(editor.getByLabelText("Reason") as HTMLSelectElement).options].map((o) => o.textContent);

test("a dividend imported as interest", async () => {
  await start();
  // A value change has no category to choose.
  expect(screen.queryByRole("button", { name: /^Category of line 10:/ })).toBeNull();
  const editor = await openReason(10);
  expect(editor.getByLabelText<HTMLSelectElement>("Reason").value).toBe("interest");
  await user.selectOptions(editor.getByLabelText("Reason"), "dividend");
  await waitFor(() => expect(sent()).toEqual([{ line: 10, reason: "dividend" }]));
  expect(await editor.findByText("Type in the file: interest")).toBeTruthy();
  // The cell is marked as changed.
  await screen.findByRole("button", { name: "Type of line 10: dividend" });

  await user.click(editor.getByRole("button", { name: "Done" }));
  await user.click(screen.getByRole("button", { name: /^Import/ }));
  await waitFor(() =>
    expect(server.received.find((r) => r.path === "/imports")?.body.changes).toEqual([
      { line: 10, reason: "dividend" },
    ]),
  );
});

test("every payout of a broker", async () => {
  await start();
  const editor = await openReason(13);
  await user.selectOptions(editor.getByLabelText("Reason"), "dividend");
  const offer = within(await screen.findByRole("group", { name: "Same payee" }));
  // Money out of the same payee cannot be a dividend, so it is not offered.
  expect(offer.getByText("Apply “Dividend” to the 11 other rows of BROKER?")).toBeTruthy();
  await user.click(offer.getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(sent()).toHaveLength(12));
  expect(sent().every((c) => c.reason === "dividend")).toBe(true);
  expect(sent().some((c) => c.line === 50)).toBe(false);
});

test("a dividend is offered only for money in", async () => {
  await start();
  const costs = await openReason(50);
  expect(options(costs)).toEqual(["Interest", "Costs", "Market change"]);
  await user.click(costs.getByRole("button", { name: "Done" }));
  const interest = await openReason(53);
  expect(options(interest)).toEqual(["Interest", "Dividend", "Costs", "Market change"]);
});

test("a change can be undone", async () => {
  await start();
  const editor = await openReason(53);
  await user.selectOptions(editor.getByLabelText("Reason"), "market");
  await waitFor(() => expect(sent()).toEqual([{ line: 53, reason: "market" }]));
  await user.click(await editor.findByRole("button", { name: "Undo change" }));
  await waitFor(() => expect(sent()).toEqual([]));
  await screen.findByRole("button", { name: "Type of line 53: interest" });
});
