import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { account, category, FakeServer, open } from "./testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
  server.categories = [
    { ...category(1, "expense", "Groceries"), keywords: ["Albert Heijn", "Jumbo"] },
    category(2, "expense", "Pets"),
    category(3, "income", "Salary"),
  ];
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const sent = (method: string, path: string) =>
  server.received.filter((r) => r.method === method && r.path === path);
const row = (name: string) =>
  within(screen.getByText(name, { selector: ".name" }).closest(".row") as HTMLElement);

test("a category shows its keywords under its name", async () => {
  open("/categories", server);
  await screen.findByText("Groceries");
  expect(screen.getByLabelText("Keywords: Albert Heijn, Jumbo")).toBeTruthy();
  expect(row("Pets").queryByLabelText(/^Keywords/)).toBeNull();
});

test("the keywords of a category are edited one per line", async () => {
  open("/categories", server);
  await screen.findByText("Groceries");
  await user.click(screen.getByRole("button", { name: "Edit Groceries" }));
  const field = screen.getByLabelText("Keywords of Groceries");
  expect(field).toHaveProperty("value", "Albert Heijn\nJumbo");
  await user.clear(field);
  await user.type(field, "  Albert Heijn {enter}{enter}Lidl");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH", "/categories/1?version=1")).toHaveLength(1));
  expect(sent("PATCH", "/categories/1?version=1")[0]!.body).toEqual({
    name: "Groceries",
    keywords: ["Albert Heijn", "Lidl"],
  });
});

test("keywords that did not change are not sent", async () => {
  open("/categories", server);
  await screen.findByText("Groceries");
  await user.click(screen.getByRole("button", { name: "Edit Groceries" }));
  await user.type(screen.getByLabelText("Keywords of Groceries"), "{enter}");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH", "/categories/1?version=1")).toHaveLength(1));
  expect(sent("PATCH", "/categories/1?version=1")[0]!.body).toEqual({ name: "Groceries" });
});

test("a refused keyword marks the field", async () => {
  const message = "The category has the keyword “Jumbo” already.";
  server.answers["PATCH /categories/1"] = () => [
    422,
    { code: "invalid", message, field: "keywords" },
  ];
  open("/categories", server);
  await screen.findByText("Groceries");
  await user.click(screen.getByRole("button", { name: "Edit Groceries" }));
  const field = screen.getByLabelText("Keywords of Groceries");
  await user.type(field, "{enter}jumbo");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect((await screen.findByRole("alert")).textContent).toContain(message);
  expect(field.getAttribute("aria-invalid")).toBe("true");
});

test("an account has keywords for transfers", async () => {
  server.accounts = [
    account(1, "Joint EUR", "EUR", "onBudget"),
    { ...account(2, "Credit card", "EUR", "onBudget"), keywords: ["ICS"] },
  ];
  open("/accounts/2", server);
  const field = await screen.findByLabelText("Keywords");
  expect(field).toHaveProperty("value", "ICS");
  await user.type(field, "{enter}Card company");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH", "/accounts/2?version=1")).toHaveLength(1));
  expect(sent("PATCH", "/accounts/2?version=1")[0]!.body.keywords).toEqual(["ICS", "Card company"]);
});

test("a new account has no keywords yet", async () => {
  open("/accounts/new", server);
  await screen.findByLabelText("Name");
  expect(screen.queryByLabelText("Keywords")).toBeNull();
});
