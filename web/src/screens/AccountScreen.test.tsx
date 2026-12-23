import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { formatDay } from "../dates";
import { account, FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const sent = (method: string) => server.received.filter((r) => r.method === method);

test("a new account gets the bank account number as typed", async () => {
  open("/accounts/new", server);
  await user.type(await screen.findByLabelText("Name"), "Joint EUR");
  await user.type(screen.getByLabelText("Opening balance"), "0");
  await user.type(screen.getByLabelText("Bank account number"), "nl91 abna 0417 1643 00");
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await vi.waitFor(() => expect(sent("POST")).toHaveLength(1));
  expect(sent("POST")[0]!.body).toMatchObject({
    name: "Joint EUR",
    bankNumber: "nl91 abna 0417 1643 00",
  });
});

test("the number of an account can be changed and cleared", async () => {
  server.accounts = [{ ...account(1, "Joint EUR", "EUR", "onBudget"), bankNumber: "417164300" }];
  open("/accounts/1", server);
  const field = await screen.findByLabelText("Bank account number");
  expect(field).toHaveProperty("value", "417164300");

  await user.clear(field);
  await user.type(field, "NL91ABNA0417164300");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.bankNumber).toBe("NL91ABNA0417164300");
});

test("clearing the number sends an empty text", async () => {
  server.accounts = [{ ...account(1, "Joint EUR", "EUR", "onBudget"), bankNumber: "417164300" }];
  open("/accounts/1", server);
  await user.clear(await screen.findByLabelText("Bank account number"));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.bankNumber).toBe("");
});

test("a taken number is explained beside the field", async () => {
  server.accounts = [account(1, "Other", "EUR", "onBudget")];
  const message = 'The account "Joint EUR" has this number.';
  server.answers["PATCH /accounts/1"] = () => [
    422,
    { code: "invalid", message, field: "bankNumber" },
  ];
  open("/accounts/1", server);
  const field = await screen.findByLabelText("Bank account number");
  await user.type(field, "417164300");
  await user.click(screen.getByRole("button", { name: "Save" }));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe(message);
  expect(field.getAttribute("aria-invalid")).toBe("true");
  // Only once, beside the field.
  expect(screen.getAllByText(message)).toHaveLength(1);
});

test("the list shows the numbers of accounts", async () => {
  server.accounts = [
    { ...account(1, "Joint EUR", "EUR", "onBudget"), bankNumber: "NL91ABNA0417164300" },
    account(2, "Cash", "EUR", "onBudget"),
  ];
  open("/settings", server);
  const list = within(await screen.findByRole("region", { name: "On-budget" }));
  expect(list.getByText("NL91ABNA0417164300")).toBeTruthy();
  expect(list.getByText("Cash").textContent).toBe("Cash");
});

test("a tracking account can have regular repayments", async () => {
  server.accounts = [account(1, "Mortgage", "EUR", "tracking", "-120000.00")];
  open("/accounts/1", server);
  const box = await screen.findByRole("checkbox", { name: "Regular repayments" });
  expect(box).toHaveProperty("checked", false);
  await user.click(box);
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.repayments).toBe(true);
});

test("regular repayments are shown and can be turned off", async () => {
  server.accounts = [{ ...account(1, "Mortgage", "EUR", "tracking"), repayments: true }];
  open("/accounts/1", server);
  const box = await screen.findByRole("checkbox", { name: "Regular repayments" });
  expect(box).toHaveProperty("checked", true);
  await user.click(box);
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.repayments).toBe(false);
});

test("an on-budget account has no regular repayments", async () => {
  open("/accounts/1", server);
  await screen.findByLabelText("Name");
  expect(screen.queryByRole("checkbox", { name: "Regular repayments" })).toBeNull();
  cleanup();

  // A new account loses a choice that its type does not have.
  open("/accounts/new", server);
  await user.type(await screen.findByLabelText("Name"), "Joint EUR");
  await user.type(screen.getByLabelText("Opening balance"), "0");
  await user.selectOptions(screen.getByLabelText("Type"), "tracking");
  await user.click(screen.getByRole("checkbox", { name: "Regular repayments" }));
  await user.selectOptions(screen.getByLabelText("Type"), "onBudget");
  expect(screen.queryByRole("checkbox", { name: "Regular repayments" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await vi.waitFor(() => expect(sent("POST")).toHaveLength(1));
  expect(sent("POST")[0]!.body).toMatchObject({ type: "onBudget", repayments: false });
});

/** A mortgage with regular repayments, and a year of interest that was entered by hand. */
function mortgage(interest: { from: string; percent: string }[] = []) {
  server.accounts = [
    { ...account(1, "Mortgage", "EUR", "tracking", "-120000.00"), repayments: true, interest },
  ];
  server.valueUpdates[1] = Array.from({ length: 12 }, (_, index) => ({
    id: index + 1,
    date: `2026-${String(12 - index).padStart(2, "0")}-02`,
    amount: "-300.00",
    reason: "interest" as const,
    version: 1,
  }));
}

const percentages = () => within(screen.getByRole("group", { name: "Interest in each repayment" }));

test("interest percentages are entered with their dates", async () => {
  mortgage([{ from: "2026-01-01", percent: "30" }]);
  open("/accounts/1", server);
  await screen.findByRole("checkbox", { name: "Regular repayments" });
  const fields = percentages();
  expect(fields.getByLabelText("Percentage")).toHaveProperty("value", "30");
  await user.click(fields.getByRole("button", { name: "Add a percentage" }));
  // Nothing can be saved until the new one is filled in.
  expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
  await user.type(fields.getAllByLabelText("Percentage")[1]!, "29,5%");
  const from = fields.getAllByLabelText("From")[1]!;
  await user.clear(from);
  await user.type(from, "2027-01-01");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.interest).toEqual([
    { from: "2026-01-01", percent: "30" },
    { from: "2027-01-01", percent: "29.5" },
  ]);
});

test("the first percentage starts with the account, and can be removed", async () => {
  mortgage();
  open("/accounts/1", server);
  await screen.findByRole("checkbox", { name: "Regular repayments" });
  await user.click(percentages().getByRole("button", { name: "Add a percentage" }));
  expect(percentages().getByLabelText("From")).toHaveProperty("value", "2026-01-01");
  await user.click(percentages().getByRole("button", { name: "Remove percentage 1" }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body.interest).toEqual([]);
});

test("a wrong percentage is explained and cannot be saved", async () => {
  mortgage();
  open("/accounts/1", server);
  await screen.findByRole("checkbox", { name: "Regular repayments" });
  await user.click(percentages().getByRole("button", { name: "Add a percentage" }));
  const field = percentages().getByLabelText("Percentage");
  for (const wrong of ["100.01", "-1", "33.333"]) {
    await user.clear(field);
    await user.type(field, wrong);
    expect(percentages().getByText(/^A percentage is from 0 to 100/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
  }
});

test("a refusal of the service is shown beside the percentages", async () => {
  mortgage([{ from: "2026-01-01", percent: "30" }]);
  const message = "Two percentages start on 2026-01-01.";
  server.answers["PATCH /accounts/1"] = () => [
    422,
    { code: "invalid", message, field: "interest" },
  ];
  open("/accounts/1", server);
  await user.click(await screen.findByRole("button", { name: "Save" }));
  expect((await percentages().findByRole("alert")).textContent).toBe(message);
  expect(screen.getAllByText(message)).toHaveLength(1);
});

test("interest entered by hand counts in addition, which the page says while editing", async () => {
  mortgage();
  open("/accounts/1", server);
  await screen.findAllByText("Interest");
  expect(screen.queryByText(/in addition to/)).toBeNull();
  await user.click(percentages().getByRole("button", { name: "Add a percentage" }));
  const notice = await percentages().findByRole("status");
  expect(notice.textContent).toMatch(/^12 value updates since .* together -€3,600\.00\. They count/);
  await user.type(percentages().getByLabelText("Percentage"), "30");
  expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", false);

  // Only from the date of the first percentage on.
  const from = percentages().getByLabelText("From");
  await user.clear(from);
  await user.type(from, "2026-12-01");
  expect(percentages().getByRole("status").textContent).toMatch(/^1 value update .* It counts/);
  await user.clear(from);
  await user.type(from, "2027-01-01");
  expect(percentages().queryByRole("status")).toBeNull();
});

test("saved percentages say nothing about a correction by hand", async () => {
  mortgage([{ from: "2026-01-01", percent: "30" }]);
  open("/accounts/1", server);
  await screen.findAllByText("Interest");
  expect(screen.queryByText(/in addition to/)).toBeNull();
});

test("without regular repayments there are no percentages, and saving leaves them alone", async () => {
  mortgage([{ from: "2026-01-01", percent: "30" }]);
  open("/accounts/1", server);
  await user.click(await screen.findByRole("checkbox", { name: "Regular repayments" }));
  expect(screen.queryByRole("group", { name: "Interest in each repayment" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(sent("PATCH")).toHaveLength(1));
  expect(sent("PATCH")[0]!.body).not.toHaveProperty("interest");
});

test("the repayments with their interest, and the totals of each year", async () => {
  mortgage([{ from: "2026-01-01", percent: "30" }]);
  const one = { paid: "1000.00", interest: "300.00", repaid: "700.00" };
  server.repayments[1] = [
    {
      ...{ year: 2026, paid: "2000.00", interest: "600.00", repaid: "1400.00" },
      repayments: [
        { id: 5, date: "2026-02-02", ...one },
        { id: 4, date: "2026-01-02", ...one },
      ],
    },
    { year: 2025, ...one, repayments: [{ id: 3, date: "2025-12-02", ...one }] },
  ];
  open("/accounts/1", server);
  const year = within(await screen.findByRole("table", { name: "Repayments of 2026" }));
  expect(year.getAllByRole("row").map((row) => row.textContent)).toEqual([
    "DatePaidInterestRepaid",
    `${formatDay("2026-02-02")}€1,000.00€300.00€700.00`,
    `${formatDay("2026-01-02")}€1,000.00€300.00€700.00`,
    "Total€2,000.00€600.00€1,400.00",
  ]);
  expect(screen.getByText("2025").closest("details")).toHaveProperty("open", false);
  cleanup();

  server.accounts = [account(1, "Savings", "EUR", "tracking")];
  open("/accounts/1", server);
  await screen.findByRole("region", { name: "Value updates" });
  expect(screen.queryByRole("region", { name: "Repayments" })).toBeNull();
});
