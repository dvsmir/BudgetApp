import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Entry, Line } from "../api";
import { today } from "../dates";
import { account, amounts, FakeServer, inCurrency, open } from "../testing";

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

const save = () => screen.getByRole<HTMLButtonElement>("button", { name: "Save" });
const options = (select: HTMLElement) =>
  within(select)
    .getAllByRole("option")
    .map((option) => option.textContent);

const saved: Entry = {
  id: 5,
  kind: "transaction",
  accountId: 1,
  currency: "EUR",
  date: "2026-12-10",
  amount: "-50.00",
  payee: "Lidl",
  note: null,
  lines: [{ type: "expense", amount: "50.00", categoryId: 1, tagIds: [1], note: null }],
  transfer: null,
  createdBy: "Anna",
  version: 3,
};

test("an expense needs only an amount and a category", async () => {
  open("/transactions/new", server);
  await user.type(await screen.findByLabelText("Amount"), "12,50");
  // The only account is chosen already.
  expect(screen.getByLabelText<HTMLSelectElement>("Account").value).toBe("1");
  expect(save().disabled).toBe(true);
  await user.selectOptions(screen.getByLabelText("Category"), "Food");
  await user.click(save());

  await screen.findByRole("heading", { name: "Entries" });
  expect(server.received).toEqual([
    {
      method: "POST",
      path: "/transactions",
      body: {
        accountId: 1,
        date: today(),
        amount: "-12.50",
        payee: "",
        note: "",
        lines: [{ type: "expense", amount: "12.50", categoryId: 1, tagIds: [], note: "" }],
      },
    },
  ]);
});

test("only categories of the chosen type are offered", async () => {
  open("/transactions/new", server);
  const category = () => screen.getByLabelText<HTMLSelectElement>("Category");
  await screen.findByLabelText("Category");
  expect(options(category())).toEqual(["Choose…", "Food", "Household"]);
  await user.selectOptions(category(), "Food");

  // A refund uses the same list, so the choice stays.
  await user.click(screen.getByLabelText("Refund"));
  expect(category().value).toBe("1");

  await user.click(screen.getByLabelText("Income"));
  expect(options(category())).toEqual(["Choose…", "Salary"]);
  expect(category().value).toBe("");
  expect(screen.queryByRole("group", { name: "Tags" })).toBeNull();
});

test("a split can be saved only when nothing remains and every line has a category", async () => {
  open("/transactions/new", server);
  await user.type(await screen.findByLabelText("Amount"), "87.40");
  await user.selectOptions(screen.getByLabelText("Category"), "Food");
  await user.click(screen.getByRole("button", { name: "Split into categories" }));

  const line = (number: number) => within(screen.getByRole("group", { name: `Line ${number}` }));
  const status = () => screen.getByRole("status").textContent;
  // The first line keeps the category that was chosen before.
  expect(line(1).getByLabelText<HTMLSelectElement>("Category").value).toBe("1");
  expect(status()).toBe("87.40 remaining");

  await user.type(line(1).getByLabelText("Amount"), "60");
  await user.type(line(2).getByLabelText("Amount"), "20");
  await user.selectOptions(line(2).getByLabelText("Category"), "Household");
  expect(status()).toBe("7.40 remaining");
  expect(save().disabled).toBe(true);

  await user.click(screen.getByRole("button", { name: "Add line" }));
  await user.click(line(3).getByRole("button", { name: "Use the remaining 7.40" }));
  expect(status()).toBe("Nothing remaining");
  expect(save().disabled).toBe(true);
  await user.selectOptions(line(3).getByLabelText("Category"), "Household");
  await user.click(line(3).getByLabelText("Renovation"));
  expect(save().disabled).toBe(false);

  await user.type(line(3).getByLabelText("Amount"), "{Backspace}5");
  expect(status()).toBe("0.05 too much");
  expect(save().disabled).toBe(true);
  await user.type(line(3).getByLabelText("Amount"), "{Backspace}0");

  await user.click(save());
  await waitFor(() => expect(server.received).toHaveLength(1));
  const { amount, lines } = server.received[0]!.body;
  expect(amount).toBe("-87.40");
  expect(lines.map((l: any) => [l.type, l.amount, l.categoryId, l.tagIds])).toEqual([
    ["expense", "60.00", 1, []],
    ["expense", "20.00", 2, []],
    ["expense", "7.40", 2, [1]],
  ]);
});

test("a category can be created during entry without losing anything", async () => {
  server.categories = [];
  open("/transactions/new", server);
  await user.type(await screen.findByLabelText("Amount"), "5");
  await user.type(screen.getByLabelText("Note"), "first expense");
  await user.click(screen.getByRole("button", { name: "New category" }));
  await user.type(screen.getByLabelText("New expense category"), "Coffee{Enter}");

  const category = await screen.findByLabelText<HTMLSelectElement>("Category");
  expect(category.value).toBe("9");
  expect(screen.getByLabelText<HTMLInputElement>("Amount").value).toBe("5");
  expect(screen.getByLabelText<HTMLInputElement>("Note").value).toBe("first expense");
  expect(server.received[0]!.body).toEqual({ type: "expense", name: "Coffee" });

  await user.click(save());
  await waitFor(() => expect(server.received).toHaveLength(2));
  expect(server.received[1]!.body.lines[0].categoryId).toBe(9);
});

test("a change sends the version it is based on, and a conflict offers to reload", async () => {
  server.entries = [saved];
  server.refusals = [
    { status: 409, code: "version_conflict", message: "This record was changed elsewhere." },
  ];
  open("/transactions/5", server);
  const payee = () => screen.getByLabelText<HTMLInputElement>("Shop or person");
  await screen.findByDisplayValue("Lidl");
  expect(screen.getByLabelText<HTMLInputElement>("Renovation").checked).toBe(true);
  await user.clear(payee());
  await user.type(payee(), "Mine");
  await user.click(save());
  expect(server.received[0]!.path).toBe("/transactions/5?version=3");
  expect((await screen.findByRole("alert")).textContent).toContain("changed elsewhere");
  // Nothing is lost until the user decides.
  expect(payee().value).toBe("Mine");

  server.entries = [{ ...saved, payee: "Theirs", version: 4 }];
  await user.click(screen.getByRole("button", { name: "Reload" }));
  await screen.findByDisplayValue("Theirs");
  await user.click(save());
  await waitFor(() => expect(server.received).toHaveLength(2));
  expect(server.received[1]!.path).toBe("/transactions/5?version=4");
});

test("an archived category is offered only where it is used already", async () => {
  server.categories[0]!.archived = true;
  server.entries = [saved];
  const first = open("/transactions/new", server);
  expect(options(await screen.findByLabelText("Category"))).toEqual(["Choose…", "Household"]);
  first.unmount();
  open("/transactions/5", server);
  const category = await screen.findByLabelText<HTMLSelectElement>("Category");
  expect(options(category)).toEqual(["Choose…", "Food", "Household"]);
  expect(category.value).toBe("1");
});

test("a transaction with lines of different types can only be deleted here", async () => {
  const refund: Line = { type: "refund", amount: "5.00", categoryId: 1, tagIds: [], note: null };
  server.entries = [{ ...saved, amount: "-45.00", lines: [...saved.lines, refund] }];
  open("/transactions/5", server);
  await screen.findByRole("heading", { name: "Mixed transaction" });
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
});

test("an expense shows what its category has left", async () => {
  server.accounts = [
    account(1, "Main", "EUR", "onBudget"),
    account(2, "Rubles", "RUB", "onBudget"),
  ];
  localStorage.setItem("lastAccount", "1");
  server.budget = (month) => ({
    firstMonth: "2026-12",
    currencies:
      month < "2026-12"
        ? []
        : [
            inCurrency("EUR", "0.00", {
              1: amounts({ available: month === "2026-12" ? "340.00" : "90.00" }),
              2: amounts({ available: "-20.00" }),
            }),
            inCurrency("RUB", "0.00", {}),
          ],
  });
  open("/transactions/new", server);
  const date = await screen.findByLabelText("Date");
  const change = async (value: string) => {
    await user.clear(date);
    await user.type(date, value);
  };
  await change("2026-12-10");
  expect(screen.queryByText(/available in/)).toBeNull();
  await user.selectOptions(screen.getByLabelText("Category"), "Food");
  await screen.findByText("€340.00 available in December 2026");

  // The currency of the account and the month of the expense count.
  await user.selectOptions(screen.getByLabelText("Account"), "Rubles (RUB)");
  await screen.findByText("₽0.00 available in December 2026");
  await user.selectOptions(screen.getByLabelText("Account"), "Main (EUR)");
  await change("2027-01-05");
  await screen.findByText("€90.00 available in January 2027");
  await change("2026-11-30");
  await waitFor(() => expect(screen.queryByText(/available in/)).toBeNull());
  await change("2026-12-10");

  // Each line has its own.
  await user.click(screen.getByRole("button", { name: "Split into categories" }));
  const second = within(screen.getByRole("group", { name: "Line 2" }));
  await user.selectOptions(second.getByLabelText("Category"), "Household");
  await second.findByText("Overspent by €20.00 in December 2026");
  expect(screen.getByText("€340.00 available in December 2026")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Remove line 2" }));

  // Other types do not use this money.
  await user.click(screen.getByRole("radio", { name: "Refund" }));
  expect(screen.queryByText(/available in/)).toBeNull();
  await user.click(screen.getByRole("radio", { name: "Expense" }));

  // It is information and does not prevent saving.
  await user.clear(screen.getByLabelText("Amount"));
  await user.type(screen.getByLabelText("Amount"), "400");
  await screen.findByText("€340.00 available in December 2026");
  await user.click(save());
  await waitFor(() => expect(server.received[0]?.body.amount).toBe("-400.00"));
});

test("categories are offered in their groups and order", async () => {
  server.groups = [{ id: 7, name: "Home", version: 1 }];
  server.categories = [
    { ...server.categories[1]!, groupId: 7 },
    server.categories[0]!,
    server.categories[2]!,
  ];
  open("/transactions/new", server);
  const category = await screen.findByLabelText("Category");
  expect(options(category)).toEqual(["Choose…", "Household", "Food"]);
  const home = within(category).getByRole("group", { name: "Home" });
  expect(options(home)).toEqual(["Household"]);
});
