import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { amounts, FakeServer, inCurrency, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();
const button = (name: string | RegExp) => screen.getByRole("button", { name });

beforeEach(() => {
  localStorage.clear();
  server = new FakeServer();
  server.budget = () => ({
    firstMonth: "2026-11",
    currencies: [
      inCurrency("EUR", "600.00", {
        1: amounts({ assigned: "400.00", spending: "-60.00", available: "340.00" }),
        2: amounts({ spending: "-20.00", available: "-20.00" }),
      }),
      inCurrency("RUB", "-5000.00", {}),
    ],
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("budgeting starts with the choice of a month", async () => {
  server.budget = () => ({ firstMonth: null, currencies: [] });
  open("/", server);
  await user.selectOptions(await screen.findByLabelText("First month"), "2026-11");
  await user.click(button("Start"));
  await waitFor(() =>
    expect(server.received).toEqual([
      {
        method: "PUT",
        path: "/budget/first-month",
        body: { month: "2026-11", expected: null },
      },
    ]),
  );
});

test("a month before the first one leads to the first one", async () => {
  open("/?month=2026-03", server);
  await screen.findByRole("heading", { name: "Budget of November 2026" });
  expect(screen.queryByRole("link", { name: "Previous month" })).toBeNull();
  await user.click(screen.getByRole("link", { name: "Next month" }));
  await screen.findByRole("heading", { name: "Budget of December 2026" });
  expect(screen.getByRole("link", { name: "Previous month" })).toBeTruthy();
});

test("too much assigned in another currency is visible", async () => {
  open("/?month=2026-12", server);
  const currencies = within(await screen.findByRole("group", { name: "Currency" }));
  expect(currencies.getByRole("link", { name: /^EUR/ }).getAttribute("aria-current")).toBe("true");
  const rubles = currencies.getByRole("link", { name: /^RUB/ });
  expect(rubles.textContent).toContain("-₽5,000.00");
  expect(rubles.textContent).toContain("Too much assigned");
  expect(screen.queryByText(/too much is assigned\./)).toBeNull();

  await user.click(rubles);
  expect((await screen.findByText(/too much is assigned\./)).textContent).toContain("₽5,000.00");
});

test("an overspent category says so and can be covered", async () => {
  open("/?month=2026-12", server);
  expect(await screen.findByText("Overspent", { selector: ".alarm" })).toBeTruthy();
  await user.click(button("Cover Household"));
  expect(screen.getByLabelText<HTMLInputElement>("Amount to move").value).toBe("20.00");
  expect(screen.getByLabelText<HTMLSelectElement>("Move to").value).toBe("2");
  expect(button("Move")).toHaveProperty("disabled", true);
  await user.selectOptions(screen.getByLabelText("Move from"), "Food: €340.00");
  await user.click(button("Move"));
  await waitFor(() =>
    expect(server.received).toEqual([
      {
        method: "POST",
        path: "/budget/moves",
        body: { month: "2026-12", currency: "EUR", from: 1, to: 2, amount: "20.00" },
      },
    ]),
  );
  await waitFor(() => expect(screen.queryByLabelText("Amount to move")).toBeNull());
});

test("money can go back to Ready to Assign", async () => {
  open("/?month=2026-12", server);
  await user.click(await screen.findByRole("button", { name: /^Available in Food/ }));
  expect(screen.getByLabelText<HTMLSelectElement>("Move from").value).toBe("1");
  await user.selectOptions(screen.getByLabelText("Move to"), "Ready to Assign: €600.00");
  await user.type(screen.getByLabelText("Amount to move"), "50");
  await user.click(button("Move"));
  await waitFor(() =>
    expect(server.received[0]?.body).toMatchObject({ from: 1, to: null, amount: "50.00" }),
  );
});

test("assigned amounts can be typed with a comma, negative, or cleared", async () => {
  open("/?month=2026-12", server);
  for (const [typed, sent] of [
    ["12,50", "12.50"],
    ["-30", "-30.00"],
    ["", "0.00"],
  ] as const) {
    await user.click(await screen.findByRole("button", { name: /^Assigned to Food/ }));
    const field = screen.getByLabelText<HTMLInputElement>("Assign to Food in December 2026");
    expect(field.value).toBe("400.00");
    expect(document.activeElement).toBe(field);
    await user.clear(field);
    if (typed) {
      await user.type(field, typed);
    }
    await user.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByLabelText(/^Assign to/)).toBeNull());
    expect(server.received.at(-1)).toEqual({
      method: "PUT",
      path: "/budget/assignments",
      body: { categoryId: 1, currency: "EUR", month: "2026-12", amount: sent, expected: "400.00" },
    });
    // The keyboard continues where it was.
    expect(document.activeElement).toBe(button(/^Assigned to Food/));
  }
  await user.click(button(/^Assigned to Food/));
  await user.type(screen.getByLabelText(/^Assign to/), "x");
  expect(button("Save")).toHaveProperty("disabled", true);
});

test("a newer assignment is loaded instead of overwritten", async () => {
  server.refusals = [{ status: 409, code: "version_conflict", message: "This was changed." }];
  open("/?month=2026-12", server);
  await user.click(await screen.findByRole("button", { name: /^Assigned to Food/ }));
  await user.clear(screen.getByLabelText(/^Assign to/));
  await user.type(screen.getByLabelText(/^Assign to/), "380{Enter}");
  expect((await screen.findByRole("alert")).textContent).toContain("This was changed.");
  server.budget = () => ({
    firstMonth: "2026-11",
    currencies: [
      inCurrency("EUR", "550.00", { 1: amounts({ assigned: "450.00", available: "390.00" }) }),
    ],
  });
  await user.click(button("Reload"));
  await user.click(await screen.findByRole("button", { name: "Assigned to Food: €450.00" }));
  expect(screen.getByLabelText<HTMLInputElement>(/^Assign to/).value).toBe("450.00");
});

test("groups have totals, and unused categories can be hidden", async () => {
  server.groups = [{ id: 7, name: "Daily", version: 1 }];
  server.categories = [
    { ...server.categories[1]!, groupId: 7 },
    { ...server.categories[0]!, groupId: 7 },
    { ...server.categories[0]!, id: 4, name: "Trips" },
    { ...server.categories[0]!, id: 5, name: "Old", archived: true },
  ];
  server.budget = () => {
    const euros = inCurrency("EUR", "0.00", { 1: amounts({ available: "340.00" }) });
    const groups = [{ ...amounts({ available: "320.00" }), groupId: 7 }];
    return { firstMonth: "2026-11", currencies: [{ ...euros, groups }] };
  };
  open("/?month=2026-12", server);
  const daily = within(await screen.findByRole("region", { name: "Daily" }));
  expect(daily.getByText("€320.00")).toBeTruthy();
  const names = () => [...document.querySelectorAll(".budget .name")].map((n) => n.textContent);
  expect(names()).toEqual(["Household", "Food", "Trips"]);
  // With one currency there is nothing to choose.
  expect(screen.queryByRole("group", { name: "Currency" })).toBeNull();

  await user.click(screen.getByLabelText("Hide unused categories"));
  expect(names()).toEqual(["Food"]);
  cleanup();
  open("/?month=2026-12", server);
  await screen.findByRole("region", { name: "Daily" });
  expect(names()).toEqual(["Food"]);
});

test("copying says how much it assigns", async () => {
  server.budget = () => ({
    firstMonth: "2026-11",
    currencies: [{ ...inCurrency("EUR", "900.00", {}), copyable: "200.00" }],
  });
  open("/?month=2026-12", server);
  await user.click(await screen.findByRole("button", { name: "Copy November" }));
  expect(screen.getByRole("group", { name: /Assign €200\.00 as in November\?/ })).toBeTruthy();
  expect(server.received).toEqual([]);
  await user.click(button("Copy November"));
  await waitFor(() =>
    expect(server.received[0]).toEqual({
      method: "POST",
      path: "/budget/copies",
      body: { month: "2026-12", currency: "EUR", expected: "200.00" },
    }),
  );
});

test("the activity leads to its entries", async () => {
  open("/?month=2026-12", server);
  const link = await screen.findByRole("link", { name: "Activity of Food: -€60.00" });
  expect(link.getAttribute("href")).toBe(
    "/entries?category=1&currency=EUR&from=2026-12-01&to=2026-12-31",
  );
});
