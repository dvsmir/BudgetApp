import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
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
