import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Entry } from "../api";
import { account, FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  localStorage.clear();
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const entry: Entry = {
  id: 5,
  kind: "transaction",
  accountId: 1,
  currency: "EUR",
  date: "2026-12-10",
  amount: "-87.40",
  payee: "Globus",
  note: "for the party",
  lines: [
    { type: "expense", amount: "60.00", categoryId: 1, tagIds: [], note: null },
    { type: "expense", amount: "20.00", categoryId: 2, tagIds: [1], note: "paint" },
    { type: "expense", amount: "7.40", categoryId: 1, tagIds: [], note: null },
  ],
  transfer: null,
  createdBy: "Anna",
  version: 1,
};

test("the list is searched shortly after typing, and the address has the text", async () => {
  const { address } = open("/transactions?account=1", server);
  const field = await screen.findByRole("searchbox", { name: "Search transactions" });
  server.read = [];
  await user.type(field, " Пятёр ");
  await waitFor(() =>
    expect(server.read).toContain(
      `/transactions?account=1&text=${encodeURIComponent("Пятёр")}`.replace(
        /\?(.*)&(.*)/,
        "?$2&$1",
      ),
    ),
  );
  // One question for the list and one for the totals, not one for each letter.
  expect(server.read).toHaveLength(2);
  expect(server.read[1]).toContain("/summary?text=");
  expect(new URLSearchParams(address().split("?")[1]).get("text")).toBe("Пятёр");

  await user.click(screen.getByText(/^Filter/));
  await user.click(screen.getByRole("button", { name: "Show all" }));
  expect(address()).toBe("/transactions");
  expect(screen.getByRole<HTMLInputElement>("searchbox").value).toBe("");
});

test("two quick changes of the filter are both kept", async () => {
  const { address } = open("/transactions", server);
  await screen.findByRole("searchbox");
  // The page is not drawn again in between.
  act(() => {
    fireEvent.change(screen.getByLabelText("Tag"), { target: { value: "1" } });
    fireEvent.change(screen.getByLabelText("To date"), { target: { value: "2026-12-31" } });
    fireEvent.click(screen.getByRole("button", { name: "Expenses" }));
  });
  await waitFor(() => expect(address()).toBe("/transactions?type=expense&tag=1&to=2026-12-31"));
});

test("a type can be chosen together with a search", async () => {
  const { address } = open("/transactions?text=lidl", server);
  expect((await screen.findByRole<HTMLInputElement>("searchbox")).value).toBe("lidl");
  const type = (name: string) =>
    within(screen.getByRole("group", { name: "Type" })).getByRole("button", { name });
  expect(type("All").getAttribute("aria-pressed")).toBe("true");
  await user.click(type("Refunds"));
  expect(address()).toBe("/transactions?text=lidl&type=refund");
  expect(type("Refunds").getAttribute("aria-pressed")).toBe("true");
  expect(type("All").getAttribute("aria-pressed")).toBe("false");
  await waitFor(() => expect(server.read).toContain("/summary?text=lidl&type=refund"));
  await user.click(type("All"));
  expect(address()).toBe("/transactions?text=lidl");
});

test("a row has everything about an entry", async () => {
  const transfer: Entry = {
    ...entry,
    id: 6,
    kind: "transfer",
    amount: "-10.00",
    payee: null,
    note: null,
    lines: [],
    transfer: { id: 3, otherAccountId: 2, categoryId: 2 },
  };
  const opening: Entry = { ...transfer, id: 7, kind: "opening", transfer: null };
  server.accounts.push(account(2, "Savings", "EUR", "onBudget"));
  server.entries = [entry, transfer, opening];
  open("/transactions?account=1", server);

  const receipt = await screen.findByRole("link", { name: /Globus/ });
  expect(receipt.getAttribute("href")).toBe("/transactions/5?account=1");
  const lines = [...receipt.querySelectorAll(".line")].map((line) => line.textContent);
  expect(lines).toEqual(["Food €60.00", "Household €20.00 paint", "Food €7.40"]);
  // The note and the tags have columns of their own. Who added it is in the opened entry.
  expect(receipt.querySelector(".notes")!.textContent).toBe("for the party");
  expect(receipt.querySelector(".tags")!.textContent).toBe("#Renovation");
  expect(receipt.textContent).not.toContain("Anna");
  expect(receipt.textContent).toContain("-€87.40");

  const moved = screen.getByRole("link", { name: /Transfer to Savings/ });
  expect(moved.getAttribute("href")).toBe("/transfers/3?account=1");
  expect(moved.textContent).toContain("Household");
  const start = screen.getByRole("link", { name: /Opening balance/ });
  expect(start.getAttribute("href")).toBe("/accounts/1");
});

test("an empty ledger leads to adding an account", async () => {
  server.accounts = [];
  for (const path of ["/transactions", "/budget"]) {
    open(path, server);
    const link = await screen.findByRole("link", { name: "adding an account" });
    expect(link.getAttribute("href")).toBe("/accounts/new");
    cleanup();
  }
});
