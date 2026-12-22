import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConfigurationLoad } from "./api";
import { category, FakeServer, open } from "./testing";

let server: FakeServer;
const user = userEvent.setup();
const PATH = "/configuration/csv";
const FILE = "Type,Name,Keywords\nexpense,Groceries,Lidl\nincome,Salary,ACME\n";

beforeEach(() => {
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const sent = () => server.received.filter((r) => r.method === "POST" && r.path === PATH);
const answer = (
  created: Partial<ConfigurationLoad["created"]>,
  changed: number,
  rest: Partial<ConfigurationLoad> = {},
): ConfigurationLoad => ({
  errors: [],
  created: { groups: 0, categories: 0, accounts: 0, ...created },
  changed,
  applied: false,
  ...rest,
});
const question = () => screen.findByRole("group", { name: "Load the configuration" });
const noQuestion = () =>
  expect(screen.queryByRole("group", { name: "Load the configuration" })).toBeNull();

async function choose(content: BlobPart = FILE) {
  open("/categories", server);
  const file = new File([content], "configuration.csv", { type: "text/csv" });
  await user.upload(await screen.findByLabelText("Load configuration"), file);
}

test("the configuration is saved as a CSV file", async () => {
  server.configurationFile = FILE;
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
  await user.click(await screen.findByRole("button", { name: "Save configuration" }));
  await vi.waitFor(() => expect(saved).toHaveLength(1));
  expect(await saved[0]!.text()).toBe(FILE);
  expect((click.mock.contexts[0] as HTMLAnchorElement).download).toBe("configuration.csv");
});

test("a file is loaded after a question, and the page shows what is new", async () => {
  server.answers[`POST ${PATH}`] = (body) => {
    if (body.apply) server.categories = [...server.categories, category(9, "expense", "Pets")];
    return [200, answer({ groups: 2, categories: 19 }, 1, { applied: body.apply })];
  };
  await choose();
  const asked = within(await question());
  expect(asked.getByText(/^Loading/).textContent).toBe(
    "Loading configuration.csv creates 2 groups and 19 categories, and changes 1 category or account.",
  );
  expect(sent().map((r) => r.body)).toEqual([{ content: FILE, apply: false }]);
  expect(screen.queryByText("Pets")).toBeNull();

  await user.click(asked.getByRole("button", { name: "Load" }));
  expect((await screen.findByRole("status")).textContent).toBe("The configuration is loaded.");
  expect(sent()[1]!.body).toEqual({ content: FILE, apply: true });
  noQuestion();
  await screen.findByText("Pets", { selector: ".name" });
});

test.each([
  [
    answer({ groups: 4, categories: 19, accounts: 1 }, 0),
    "creates 4 groups, 19 categories and 1 account",
  ],
  [answer({ groups: 1 }, 2), "creates 1 group, and changes 2 categories or accounts"],
  [answer({ accounts: 2 }, 0), "creates 2 accounts"],
  [answer({ categories: 1 }, 0), "creates 1 category"],
  [answer({}, 3), "changes 3 categories or accounts"],
])("the question says what is created and changed: %#", async (load, effect) => {
  server.answers[`POST ${PATH}`] = () => [200, load];
  await choose();
  expect(within(await question()).getByText(/^Loading/).textContent).toBe(
    `Loading configuration.csv ${effect}.`,
  );
});

test("a question can be cancelled", async () => {
  server.answers[`POST ${PATH}`] = () => [200, answer({}, 1)];
  await choose();
  await user.click(within(await question()).getByRole("button", { name: "Cancel" }));
  noQuestion();
  expect(sent()).toHaveLength(1);
});

test("a file that changes nothing says so and has nothing to confirm", async () => {
  server.answers[`POST ${PATH}`] = () => [200, answer({}, 0)];
  await choose();
  const asked = within(await question());
  expect(asked.getByText("configuration.csv changes nothing.")).toBeTruthy();
  expect(asked.queryByRole("button", { name: "Load" })).toBeNull();
  await user.click(asked.getByRole("button", { name: "Close" }));
  noQuestion();
});

const ERRORS: ConfigurationLoad["errors"] = [
  { line: 1, column: null, message: "The file needs the column Name." },
  { line: 9, column: "Currency", message: "Write the currency as EUR, USD or RUB." },
];

async function listed() {
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Nothing was loaded.");
  expect(
    within(alert)
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual([
    "Line 1: The file needs the column Name.",
    "Line 9, Currency: Write the currency as EUR, USD or RUB.",
  ]);
  noQuestion();
}

test("the errors of a file are listed by line and column, and nothing is loaded", async () => {
  server.answers[`POST ${PATH}`] = () => [200, answer({}, 0, { errors: ERRORS })];
  await choose();
  await listed();
  expect(sent()).toHaveLength(1);
});

test("errors that appear between the question and the load are listed", async () => {
  server.answers[`POST ${PATH}`] = (body) => [
    200,
    body.apply ? answer({}, 0, { errors: ERRORS }) : answer({}, 1),
  ];
  await choose();
  await user.click(within(await question()).getByRole("button", { name: "Load" }));
  await listed();
  expect(screen.queryByRole("status")).toBeNull();
});

test("a file that is not UTF-8 is not sent", async () => {
  await choose(new Uint8Array([0xff, 0xfe, 0x41]));
  expect((await screen.findByRole("alert")).textContent).toContain("not UTF-8");
  expect(sent()).toHaveLength(0);
});
