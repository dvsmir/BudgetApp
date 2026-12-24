import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Entry, Line } from "../api";
import { today } from "../dates";
import { account, amounts, FakeServer, inCurrency, open, openForm, side } from "../testing";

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

const save = () => side().getByRole<HTMLButtonElement>("button", { name: /^Save( and close)?$/ });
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
  await openForm("/transactions/new", server);
  await user.type(await side().findByLabelText("Amount"), "12,50");
  // The only account is chosen already.
  expect(side().getByLabelText<HTMLSelectElement>("Account").value).toBe("1");
  expect(save().disabled).toBe(true);
  await user.selectOptions(side().getByLabelText("Category"), "Food");
  await user.click(save());

  await waitFor(() => expect(document.querySelector(".side")).toBeNull());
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
  await openForm("/transactions/new", server);
  const category = () => side().getByLabelText<HTMLSelectElement>("Category");
  await side().findByLabelText("Category");
  expect(options(category())).toEqual(["Choose…", "Food", "Household"]);
  await user.selectOptions(category(), "Food");

  // A refund uses the same list, so the choice stays.
  await user.click(side().getByLabelText("Refund"));
  expect(category().value).toBe("1");

  await user.click(side().getByLabelText("Income"));
  expect(options(category())).toEqual(["Choose…", "Salary"]);
  expect(category().value).toBe("");
  expect(side().queryByRole("group", { name: "Tags" })).toBeNull();
});

test("a split can be saved only when nothing remains and every line has a category", async () => {
  await openForm("/transactions/new", server);
  await user.type(await side().findByLabelText("Amount"), "87.40");
  await user.selectOptions(side().getByLabelText("Category"), "Food");
  await user.click(side().getByRole("button", { name: "Split into categories" }));

  const line = (number: number) => within(side().getByRole("group", { name: `Line ${number}` }));
  const status = () => side().getByRole("status").textContent;
  // The first line keeps the category that was chosen before.
  expect(line(1).getByLabelText<HTMLSelectElement>("Category").value).toBe("1");
  expect(status()).toBe("87.40 remaining");

  await user.type(line(1).getByLabelText("Amount"), "60");
  await user.type(line(2).getByLabelText("Amount"), "20");
  await user.selectOptions(line(2).getByLabelText("Category"), "Household");
  expect(status()).toBe("7.40 remaining");
  expect(save().disabled).toBe(true);

  await user.click(side().getByRole("button", { name: "Add line" }));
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
  await openForm("/transactions/new", server);
  await user.type(await side().findByLabelText("Amount"), "5");
  await user.type(side().getByLabelText("Note"), "first expense");
  await user.click(side().getByRole("button", { name: "New category" }));
  await user.type(side().getByLabelText("New expense category"), "Coffee{Enter}");

  const category = await side().findByLabelText<HTMLSelectElement>("Category");
  expect(category.value).toBe("9");
  expect(side().getByLabelText<HTMLInputElement>("Amount").value).toBe("5");
  expect(side().getByLabelText<HTMLInputElement>("Note").value).toBe("first expense");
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
  await openForm("/transactions/5", server);
  const payee = () => side().getByLabelText<HTMLInputElement>("Shop or person");
  await side().findByDisplayValue("Lidl");
  expect(side().getByLabelText<HTMLInputElement>("Renovation").checked).toBe(true);
  await user.clear(payee());
  await user.type(payee(), "Mine");
  await user.click(save());
  expect(server.received[0]!.path).toBe("/transactions/5?version=3");
  expect((await side().findByRole("alert")).textContent).toContain("changed elsewhere");
  // Nothing is lost until the user decides.
  expect(payee().value).toBe("Mine");

  server.entries = [{ ...saved, payee: "Theirs", version: 4 }];
  await user.click(side().getByRole("button", { name: "Reload" }));
  await side().findByDisplayValue("Theirs");
  await user.click(save());
  await waitFor(() => expect(server.received).toHaveLength(2));
  expect(server.received[1]!.path).toBe("/transactions/5?version=4");
});

test("an archived category is offered only where it is used already", async () => {
  server.categories[0]!.archived = true;
  server.entries = [saved];
  const first = await openForm("/transactions/new", server);
  expect(options(await side().findByLabelText("Category"))).toEqual(["Choose…", "Household"]);
  first.unmount();
  await openForm("/transactions/5", server);
  const category = await side().findByLabelText<HTMLSelectElement>("Category");
  expect(options(category)).toEqual(["Choose…", "Food", "Household"]);
  expect(category.value).toBe("1");
});

test("a transaction with lines of different types can only be deleted here", async () => {
  const refund: Line = { type: "refund", amount: "5.00", categoryId: 1, tagIds: [], note: null };
  server.entries = [{ ...saved, amount: "-45.00", lines: [...saved.lines, refund] }];
  open("/transactions/5", server);
  await screen.findByRole("heading", { name: "Mixed transaction" });
  expect(side().queryByRole("button", { name: /^Save/ })).toBeNull();
  expect(side().getByRole("button", { name: "Delete" })).toBeTruthy();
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
  await openForm("/transactions/new", server);
  const date = await side().findByLabelText("Date");
  const change = async (value: string) => {
    await user.clear(date);
    await user.type(date, value);
  };
  await change("2026-12-10");
  expect(side().queryByText(/available in/)).toBeNull();
  await user.selectOptions(side().getByLabelText("Category"), "Food");
  await side().findByText("€340.00 available in December 2026");

  // The currency of the account and the month of the expense count.
  await user.selectOptions(side().getByLabelText("Account"), "Rubles (RUB)");
  await side().findByText("₽0.00 available in December 2026");
  await user.selectOptions(side().getByLabelText("Account"), "Main (EUR)");
  await change("2027-01-05");
  await side().findByText("€90.00 available in January 2027");
  await change("2026-11-30");
  await waitFor(() => expect(side().queryByText(/available in/)).toBeNull());
  await change("2026-12-10");

  // Each line has its own.
  await user.click(side().getByRole("button", { name: "Split into categories" }));
  const second = within(side().getByRole("group", { name: "Line 2" }));
  await user.selectOptions(second.getByLabelText("Category"), "Household");
  await second.findByText("Overspent by €20.00 in December 2026");
  expect(side().getByText("€340.00 available in December 2026")).toBeTruthy();
  await user.click(side().getByRole("button", { name: "Remove line 2" }));

  // Other types do not use this money.
  await user.click(side().getByRole("radio", { name: "Refund" }));
  expect(side().queryByText(/available in/)).toBeNull();
  await user.click(side().getByRole("radio", { name: "Expense" }));

  // It is information and does not prevent saving.
  await user.clear(side().getByLabelText("Amount"));
  await user.type(side().getByLabelText("Amount"), "400");
  await side().findByText("€340.00 available in December 2026");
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
  await openForm("/transactions/new", server);
  const category = await side().findByLabelText("Category");
  expect(options(category)).toEqual(["Choose…", "Household", "Food"]);
  const home = within(category).getByRole("group", { name: "Home" });
  expect(options(home)).toEqual(["Household"]);
});

const value = (label: string) => side().getByLabelText<HTMLInputElement>(label).value;
const typeExpense = async (amount: string, category = "Food") => {
  await user.type(side().getByLabelText("Amount"), amount);
  await user.selectOptions(side().getByLabelText("Category"), category);
};
const setDate = async (label: string, date: string) => {
  await user.clear(side().getByLabelText(label));
  await user.type(side().getByLabelText(label), date);
};
const isClosed = () => waitFor(() => expect(document.querySelector(".side")).toBeNull());

test("several receipts are entered one after the other with the keyboard", async () => {
  server.accounts.push(account(2, "Cash", "EUR", "onBudget"));
  const { address } = await openForm("/transactions/new?account=1", server);
  await user.click(side().getByRole("radio", { name: "Refund" }));
  await user.selectOptions(side().getByLabelText("Account"), "Cash (EUR)");
  await setDate("Date", "2026-12-03");
  await typeExpense("12.50");
  await user.click(side().getByLabelText("Renovation"));
  await user.type(side().getByLabelText("Shop or person"), "Lidl");
  await user.type(side().getByLabelText("Note"), "bread{Enter}");

  await waitFor(() => expect(value("Amount")).toBe(""));
  const status = screen.getByRole("status", { name: "Saved" });
  expect(status.textContent).toBe("Refund of €12.50 in Cash saved.");
  expect(server.received[0]?.body).toMatchObject({ accountId: 2, date: "2026-12-03" });
  expect(side().getByRole<HTMLInputElement>("radio", { name: "Refund" }).checked).toBe(true);
  expect(value("Account")).toBe("2");
  expect(value("Date")).toBe("2026-12-03");
  expect(value("Category")).toBe("");
  expect(value("Shop or person")).toBe("");
  expect(value("Note")).toBe("");
  expect(side().getByLabelText<HTMLInputElement>("Renovation").checked).toBe(false);
  expect(document.activeElement).toBe(side().getByLabelText("Amount"));
  expect(address()).toBe("/transactions/new?account=1");

  // Nothing is typed, so the form closes without a question. Later it starts with today again.
  await user.click(side().getByRole("link", { name: "Close" }));
  await isClosed();
  expect(address()).toBe("/transactions?account=1");
  await user.click(screen.getByRole("link", { name: "Add" }));
  await waitFor(() => expect(value("Date")).toBe(today()));
  expect(value("Account")).toBe("2");
});

test("saving and closing returns to the filtered list", async () => {
  const { address } = await openForm("/transactions/new?type=income", server);
  await typeExpense("7");
  await user.click(save());
  await isClosed();
  expect(address()).toBe("/transactions?type=income");
  expect(screen.getByRole("status", { name: "Saved" }).textContent).toContain("€7.00");
});

test("typed text is kept until the user drops it", async () => {
  server.entries = [saved];
  const { address, router } = await openForm("/transactions/new", server);
  await user.type(side().getByLabelText("Amount"), "5");
  await user.click(await screen.findByRole("link", { name: /Lidl/ }));
  await user.click(side().getByRole("button", { name: "Keep" }));
  expect(address()).toBe("/transactions/new");
  expect(value("Amount")).toBe("5");
  expect(side().queryByRole("button", { name: "Keep" })).toBeNull();
  expect(document.activeElement).toBe(side().getByLabelText("Amount"));

  // Another page, the settings with logging out, and closing the form ask too.
  for (const leave of ["Budget", "Settings", "Close"]) {
    await user.click(screen.getByRole("link", { name: leave, hidden: true }));
    await user.click(side().getByRole("button", { name: "Keep" }));
    expect(address()).toBe("/transactions/new");
  }
  expect(server.received).toEqual([]);

  // Filters and the search change only the list.
  await user.click(screen.getByRole("button", { name: "Income" }));
  await user.type(screen.getByRole("searchbox"), "lidl");
  await waitFor(() => expect(address()).toBe("/transactions/new?text=lidl&type=income"));
  expect(value("Amount")).toBe("5");

  await user.click(await screen.findByRole("link", { name: /Lidl/ }));
  await user.click(side().getByRole("button", { name: "Discard" }));
  await side().findByDisplayValue("Lidl");
  expect(address()).toBe("/transactions/5?text=lidl&type=income");
  expect(router.state.location.state).toBeNull();
});

test("going back asks before a change is dropped, saving and deleting do not", async () => {
  server.entries = [saved];
  const { address, router } = open("/transactions", server);
  const openSaved = async () => {
    await user.click(await screen.findByRole("link", { name: /Lidl/ }));
    await side().findByDisplayValue("Lidl");
  };
  await openSaved();
  await user.type(side().getByLabelText("Shop or person"), " 2");
  void router.navigate(-1);
  await user.click(await side().findByRole("button", { name: "Keep" }));
  expect(value("Shop or person")).toBe("Lidl 2");
  await user.click(save());
  await isClosed();
  expect(address()).toBe("/transactions");

  await openSaved();
  await user.type(side().getByLabelText("Shop or person"), " 3");
  await user.click(side().getByRole("button", { name: "Delete" }));
  await user.click(side().getByRole("button", { name: "Delete" }));
  await isClosed();

  // Without a change there is no question.
  await openSaved();
  await user.click(side().getByRole("link", { name: "Close" }));
  await isClosed();
});

test("the browser asks before the tab is closed with typed text", async () => {
  await openForm("/transactions/new", server);
  const asks = () => !window.dispatchEvent(new Event("beforeunload", { cancelable: true }));
  expect(asks()).toBe(false);
  await user.type(side().getByLabelText("Note"), "x");
  expect(asks()).toBe(true);
});

test("changing between an expense and a transfer takes everything along", async () => {
  server.accounts = [
    account(1, "Main", "EUR", "onBudget"),
    account(2, "Cash", "EUR", "onBudget"),
    account(3, "Flat", "EUR", "tracking"),
  ];
  const { address } = await openForm("/transactions/new?tag=1", server);
  await typeExpense("40");
  await user.selectOptions(side().getByLabelText("Account"), "Main (EUR)");
  await setDate("Date", "2026-12-03");
  await user.type(side().getByLabelText("Shop or person"), "Lidl");
  await user.type(side().getByLabelText("Note"), "for the trip");

  await user.click(side().getByRole("radio", { name: "Transfer" }));
  await side().findByLabelText("From account");
  expect(address()).toBe("/transfers/new?tag=1");
  expect(value("Amount")).toBe("40");
  expect(value("From account")).toBe("1");
  expect(value("To account")).toBe("");
  expect(value("Left on")).toBe("2026-12-03");
  expect(value("Arrived on")).toBe("2026-12-03");
  expect(value("Note")).toBe("for the trip");

  await user.selectOptions(side().getByLabelText("To account"), "Cash (EUR)");
  await user.clear(side().getByLabelText("Amount"));
  await user.type(side().getByLabelText("Amount"), "45");
  await setDate("Left on", "2026-12-04");

  // Income arrives in the account that the money goes to.
  await user.click(side().getByRole("radio", { name: "Income" }));
  await side().findByLabelText("From");
  expect(value("Amount")).toBe("45");
  expect(value("Account")).toBe("2");
  expect(value("Date")).toBe("2026-12-04");
  expect(value("Note")).toBe("for the trip");
  expect(value("From")).toBe("Lidl");

  await user.click(side().getByRole("radio", { name: "Transfer" }));
  await side().findByLabelText("From account");
  expect(value("From account")).toBe("1");
  expect(value("To account")).toBe("2");

  // It is still typed text.
  await user.click(side().getByRole("link", { name: "Close" }));
  await user.click(side().getByRole("button", { name: "Keep" }));
  await user.click(side().getByRole("button", { name: "Save" }));
  await isClosed();
  expect(server.received[0]?.body).toMatchObject({
    from: { accountId: 1, amount: "45.00", date: "2026-12-04" },
    to: { accountId: 2, amount: "45.00", date: "2026-12-04" },
    note: "for the trip",
  });
});

test("a type that was only looked at leaves no question", async () => {
  server.accounts.push(account(2, "Cash", "EUR", "onBudget"));
  localStorage.setItem("lastAccount", "1");
  await openForm("/transactions/new", server);
  await user.click(side().getByRole("radio", { name: "Transfer" }));
  await side().findByLabelText("From account");
  await user.click(side().getByRole("link", { name: "Close" }));
  await isClosed();
});

test("an opened transaction or transfer says who added it", async () => {
  server.entries = [{ ...saved, createdBy: "Boris" }];
  server.accounts.push(account(2, "Savings", "EUR", "onBudget"));
  server.transfers = [
    {
      id: 3,
      from: { accountId: 1, amount: "10.00", date: "2026-12-10" },
      to: { accountId: 2, amount: "10.00", date: "2026-12-10" },
      categoryId: null,
      note: null,
      rate: null,
      createdBy: "Boris",
      version: 1,
    },
  ];
  await openForm("/transactions/5", server);
  expect(side().getByText("Added by Boris")).toBeTruthy();
  cleanup();

  open("/transfers/3", server);
  expect(await screen.findByText("Added by Boris")).toBeTruthy();
  expect(side().getByText("Added by Boris")).toBeTruthy();
});

test("an entry opened again right after saving has the saved values", async () => {
  server.entries = [saved];
  server.accounts.push(account(2, "Savings", "EUR", "onBudget"));
  const side1 = { accountId: 1, amount: "10.00", date: "2026-12-10" };
  const transfer = { id: 3, from: side1, to: { ...side1, accountId: 2 }, categoryId: null };
  server.transfers = [{ ...transfer, note: null, rate: null, createdBy: "Anna", version: 1 }];
  server.answers["PUT /transactions/5"] = (body) => {
    server.entries = [{ ...saved, note: body.note, version: 4 }];
    return [200, server.entries[0]];
  };
  server.answers["PUT /transfers/3"] = (body) => {
    server.transfers = [{ ...server.transfers[0]!, note: body.note, version: 2 }];
    return [200, server.transfers[0]];
  };
  // After a change, the entry loads only when the test lets it.
  let load = () => {};
  const handle = server.handle.bind(server);
  server.handle = async (request) => {
    if (request.method === "GET" && /\/(transactions|transfers)\/\d+$/.test(request.url)) {
      if (server.received.length > 0) await new Promise<void>((resolve) => (load = resolve));
    }
    return handle(request);
  };
  for (const path of ["/transactions/5", "/transfers/3"]) {
    server.received = [];
    const { router } = open(path, server);
    await user.type(await screen.findByLabelText("Note"), "paint");
    await user.click(save());
    await isClosed();
    await act(() => router.navigate(path));
    // The values from before the change are never shown.
    expect(screen.queryByLabelText("Note")).toBeNull();
    load();
    expect((await screen.findByLabelText<HTMLInputElement>("Note")).value).toBe("paint");
    cleanup();
  }
});
