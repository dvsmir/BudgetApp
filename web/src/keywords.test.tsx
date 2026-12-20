import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { KeywordsLoad } from "./api";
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

test("all keywords are saved as a CSV file", async () => {
  server.keywordsFile = "Type,Name,Keywords\nexpense,Groceries,Albert Heijn;Jumbo\n";
  const saved: Blob[] = [];
  Object.assign(URL, {
    createObjectURL: (blob: Blob) => {
      saved.push(blob);
      return "blob:saved";
    },
    revokeObjectURL: () => {},
  });
  const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
  open("/categories", server);
  await user.click(await screen.findByRole("button", { name: "Save keywords" }));
  await vi.waitFor(() => expect(saved).toHaveLength(1));
  expect(await saved[0]!.text()).toBe(server.keywordsFile);
  expect((click.mock.contexts[0] as HTMLAnchorElement).download).toBe("keywords.csv");
});

const FILE = "Type,Name,Keywords\nexpense,Groceries,Lidl\nincome,Salary,ACME\n";
const load = (given: Partial<KeywordsLoad>): KeywordsLoad => ({
  errors: [],
  changed: 0,
  cleared: 0,
  applied: false,
  ...given,
});

async function choose(text: string) {
  open("/categories", server);
  const file = new File([text], "keywords.csv", { type: "text/csv" });
  await user.upload(await screen.findByLabelText("Load keywords"), file);
}

test("a file of keywords is loaded after a question", async () => {
  server.answers["POST /keywords/csv"] = (body) => [
    200,
    load({ changed: 2, cleared: 1, applied: body.apply }),
  ];
  await choose(FILE);
  const question = within(await screen.findByRole("group", { name: "Load the keywords" }));
  expect(question.getByText(/^Loading/).textContent).toBe(
    "Loading keywords.csv changes the keywords of 2 categories and accounts, and removes them from 1 category or account that the file does not name.",
  );
  expect(sent("POST", "/keywords/csv")[0]!.body).toEqual({ content: FILE, apply: false });

  await user.click(question.getByRole("button", { name: "Load" }));
  expect((await screen.findByRole("status")).textContent).toBe("The keywords are loaded.");
  expect(sent("POST", "/keywords/csv")[1]!.body).toEqual({ content: FILE, apply: true });
  expect(screen.queryByRole("group", { name: "Load the keywords" })).toBeNull();
});

test("a question can be cancelled", async () => {
  server.answers["POST /keywords/csv"] = () => [200, load({ changed: 1 })];
  await choose(FILE);
  const question = within(await screen.findByRole("group", { name: "Load the keywords" }));
  await user.click(question.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("group", { name: "Load the keywords" })).toBeNull();
  expect(sent("POST", "/keywords/csv")).toHaveLength(1);
});

test("a file with the keywords of the app changes nothing", async () => {
  server.answers["POST /keywords/csv"] = () => [200, load({})];
  await choose(FILE);
  const question = within(await screen.findByRole("group", { name: "Load the keywords" }));
  expect(question.getByText(/^keywords.csv/).textContent).toBe(
    "keywords.csv has the same keywords as the app.",
  );
  expect(question.queryByRole("button", { name: "Load" })).toBeNull();
});

test("the errors of a file are listed by line, and nothing is loaded", async () => {
  server.answers["POST /keywords/csv"] = () => [
    200,
    load({
      errors: [
        { line: 2, column: "Name", message: "There is no expense category “Food”." },
        { line: 3, column: "Type", message: "Write the type as expense, income or account." },
      ],
    }),
  ];
  await choose(FILE);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Nothing was loaded.");
  expect(
    within(alert)
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual([
    "Line 2, Name: There is no expense category “Food”.",
    "Line 3, Type: Write the type as expense, income or account.",
  ]);
  expect(screen.queryByRole("group", { name: "Load the keywords" })).toBeNull();
  expect(sent("POST", "/keywords/csv")).toHaveLength(1);
});
