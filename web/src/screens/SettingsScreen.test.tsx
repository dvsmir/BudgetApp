import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { account, category, FakeServer, open } from "../testing";
import { places } from "./SettingsScreen";

let server: FakeServer;
let scrolled: string[];
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
  scrolled = [];
  places.clear();
  HTMLElement.prototype.scrollIntoView = function () {
    scrolled.push(this.id);
  };
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const region = (name: string) => within(screen.getByRole("region", { name }));
const opened = () => screen.findByRole("region", { name: "Accounts" });

test("everything is on one page, in order", async () => {
  open("/settings", server);
  await opened();
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([
    "Accounts",
    "Categories",
    "Tags",
    "Configuration file",
  ]);
  expect(screen.getByText("Logged in as Anna")).toBeTruthy();
  expect(scrolled).toEqual([]);
});

test("changes in several sections stay on the page", async () => {
  const { address } = open("/settings", server);
  await opened();
  const expenses = region("Expenses");
  await user.type(expenses.getByLabelText("New expense category"), "Pets{Enter}");
  await user.click(region("Tags").getByRole("button", { name: "Edit Renovation" }));
  const field = region("Tags").getByLabelText("Name of the tag");
  await user.clear(field);
  await user.type(field, "Trip{Enter}");
  await user.click(expenses.getByRole("button", { name: "Archive Food" }));
  await waitFor(() =>
    expect(server.received.map(({ method, path }) => `${method} ${path}`)).toEqual([
      "POST /categories",
      "PATCH /tags/1?version=1",
      "PATCH /categories/1?version=1",
    ]),
  );
  expect(address()).toBe("/settings");
});

test("a loaded configuration file shows in the sections above it", async () => {
  server.answers["POST /configuration/csv"] = (body) => {
    if (body.apply) {
      server.accounts = [...server.accounts, account(9, "Savings", "EUR", "tracking")];
      server.categories = [...server.categories, category(9, "expense", "Pets")];
    }
    const created = { groups: 0, categories: 1, accounts: 1 };
    return [200, { errors: [], created, changed: 0, applied: body.apply }];
  };
  open("/settings", server);
  await opened();
  await user.upload(screen.getByLabelText("Load configuration"), new File(["x"], "a.csv"));
  await user.click(await screen.findByRole("button", { name: "Load" }));
  expect(await region("Accounts").findByRole("link", { name: /Savings/ })).toBeTruthy();
  expect(await region("Categories").findByText("Pets")).toBeTruthy();
});

test("archived accounts are folded", async () => {
  server.accounts = [
    account(1, "Main", "EUR", "onBudget"),
    { ...account(2, "Old bank", "EUR", "onBudget"), archived: true },
  ];
  open("/settings", server);
  await opened();
  const accounts = region("Accounts");
  const fold = accounts.getByText("Archived (1)").closest("details")!;
  expect(fold.open).toBe(false);
  await user.click(accounts.getByText("Archived (1)"));
  expect(fold.open).toBe(true);
  const link = within(fold).getByRole("link", { name: /Old bank/ });
  expect(link.getAttribute("href")).toBe("/accounts/2");
  expect(region("On-budget").queryByText("Old bank")).toBeNull();
});

test("without accounts, the page offers both ways to start", async () => {
  server.accounts = [];
  open("/settings", server);
  await opened();
  const accounts = region("Accounts");
  const add = accounts.getByRole("link", { name: /^Add your first/ });
  expect(add.getAttribute("href")).toBe("/accounts/new");
  await user.click(accounts.getByRole("link", { name: "load a configuration file" }));
  expect(scrolled).toEqual(["configuration"]);
});

test("the links go to a section and its heading gets the focus, also a second time", async () => {
  const { address } = open("/settings", server);
  await opened();
  const link = within(screen.getByRole("list", { name: "Sections" })).getByRole("link", {
    name: "Tags",
  });
  for (const times of [1, 2]) {
    await user.click(link);
    expect(address()).toBe("/settings#tags");
    expect(scrolled).toEqual(Array(times).fill("tags"));
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Tags" }));
  }
});

test.each(["/settings#categories", "/categories"])("%s opens at the categories", async (path) => {
  open(path, server);
  await opened();
  expect(scrolled).toEqual(["categories"]);
  expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Categories" }));
});

test("an old address is replaced, so that going back works", async () => {
  const { router, address } = open("/budget", server);
  await screen.findByRole("heading", { name: /Budget/ });
  await router.navigate("/tags");
  await opened();
  expect(address()).toBe("/settings#tags");
  await router.navigate(-1);
  await waitFor(() => expect(address()).toBe("/budget"));
});

test("a saved account leads back to the accounts", async () => {
  server.answers["PATCH /accounts/1"] = (body) => {
    server.accounts = [{ ...server.accounts[0]!, name: body.name }];
    return [200, server.accounts[0]];
  };
  const { address } = open("/settings", server);
  await opened();
  await user.click(screen.getByRole("link", { name: /Main/ }));
  const name = await screen.findByLabelText("Name");
  await user.clear(name);
  await user.type(name, "Reserve");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByRole("link", { name: /Reserve/ })).toBeTruthy();
  expect(address()).toBe("/settings#accounts");
  expect(scrolled).toEqual(["accounts"]);
});
