import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ValueUpdateItem } from "../api";
import { account, FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

const update = (id: number, date: string, amount: string, reason: ValueUpdateItem["reason"]) => ({
  id,
  date,
  amount,
  reason,
  payee: null as string | null,
  note: null as string | null,
  version: 1,
});

beforeEach(() => {
  server = new FakeServer();
  server.accounts = [
    account(1, "Main", "EUR", "onBudget", "100.00"),
    account(7, "Brokerage", "USD", "tracking", "10000.00"),
  ];
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const posted = () => server.received.filter((r) => r.method === "POST");
const form = async () => within(await screen.findByRole("form", { name: "Update value" }));

describe("the value form", () => {
  test("a stated value is a market change", async () => {
    open("/accounts/7", server);
    const value = await form();
    await user.type(value.getByLabelText("Worth now"), "10800");
    expect(value.getByLabelText<HTMLSelectElement>("Reason").value).toBe("market");
    await user.click(value.getByRole("button", { name: "Update value" }));
    await waitFor(() => expect(posted()).toHaveLength(1));
    expect(posted()[0]!.path).toBe("/accounts/7/value-updates");
    expect(posted()[0]!.body).toEqual({
      date: expect.any(String),
      value: "10800.00",
      reason: "market",
    });
  });

  test("interest with a payee, entered as the change", async () => {
    open("/accounts/7", server);
    const value = await form();
    await user.click(value.getByRole("button", { name: "Change" }));
    await user.type(value.getByLabelText("Change"), "12.34");
    expect(value.getByLabelText<HTMLSelectElement>("Reason").value).toBe("interest");
    await user.type(value.getByLabelText("Payee"), "ABN AMRO");
    await user.type(value.getByLabelText("Note"), "December");
    await user.click(value.getByRole("button", { name: "Record change" }));
    await waitFor(() => expect(posted()).toHaveLength(1));
    expect(posted()[0]!.body).toMatchObject({
      change: "12.34",
      reason: "interest",
      payee: "ABN AMRO",
      note: "December",
    });
    expect(posted()[0]!.body.value).toBeUndefined();
  });

  test("money out starts as costs", async () => {
    open("/accounts/7", server);
    const value = await form();
    await user.click(value.getByRole("button", { name: "Change" }));
    await user.type(value.getByLabelText("Change"), "-2,50");
    expect(value.getByLabelText<HTMLSelectElement>("Reason").value).toBe("costs");
    await user.click(value.getByRole("button", { name: "Record change" }));
    await waitFor(() => expect(posted()).toHaveLength(1));
    expect(posted()[0]!.body).toMatchObject({ change: "-2.50", reason: "costs" });
  });

  test("a dividend below zero shows the error", async () => {
    const message = "A dividend is above zero.";
    server.answers["POST /accounts/7/value-updates"] = () => [
      422,
      { code: "invalid", message, field: "reason" },
    ];
    open("/accounts/7", server);
    const value = await form();
    await user.click(value.getByRole("button", { name: "Change" }));
    await user.type(value.getByLabelText("Change"), "-5");
    await user.selectOptions(value.getByLabelText("Reason"), "dividend");
    await user.click(value.getByRole("button", { name: "Record change" }));
    expect((await value.findByRole("alert")).textContent).toBe(message);
    expect(posted()[0]!.body).toMatchObject({ change: "-5.00", reason: "dividend" });
  });

  test("a value equal to the balance records nothing", async () => {
    server.answers["POST /accounts/7/value-updates"] = () => [200, server.accounts[1]];
    open("/accounts/7", server);
    const value = await form();
    await user.type(value.getByLabelText("Worth now"), "10000");
    await user.click(value.getByRole("button", { name: "Update value" }));
    expect((await value.findByRole("status")).textContent).toContain("nothing was recorded");
  });
});

describe("value updates of an account", () => {
  beforeEach(() => {
    server.valueUpdates[7] = [
      { ...update(6, "2026-03-02", "-2.50", "costs"), note: "Fee of March" },
      { ...update(5, "2026-03-01", "40.00", "interest"), payee: "Broker" },
      update(4, "2025-12-31", "800.00", "market"),
    ];
  });

  const list = async () => within(await screen.findByRole("region", { name: "Value updates" }));
  const items = async () =>
    (await list()).getAllByRole("listitem").map((item) => item.textContent);

  test("newest first, with date, amount, reason, payee and note", async () => {
    open("/accounts/7", server);
    await waitFor(async () => expect(await items()).toHaveLength(3));
    const [first, second, third] = await items();
    expect(first).toContain("2026-03-02");
    expect(first).toContain("Costs");
    expect(first).toContain("Fee of March");
    expect(first).toContain("-$2.50");
    expect(second).toContain("Interest · Broker");
    expect(second).toContain("+$40.00");
    expect(third).toContain("Market change");
  });

  test("correct a reason", async () => {
    server.answers["PATCH /accounts/7/value-updates/5"] = (body) => {
      const found = server.valueUpdates[7]!.find((u) => u.id === 5)!;
      Object.assign(found, body, { version: 2 });
      return [204, null];
    };
    open("/accounts/7", server);
    const shown = await list();
    const payout = await shown.findByRole("listitem", { name: "Interest on 2026-03-01" });
    await user.click(within(payout).getByRole("button", { name: "Edit" }));
    const editor = within(
      await screen.findByRole("form", { name: "Change the value update of 2026-03-01" }),
    );
    expect(editor.getByLabelText<HTMLInputElement>("Payee").value).toBe("Broker");
    await user.selectOptions(editor.getByLabelText("Reason"), "dividend");
    await user.click(editor.getByRole("button", { name: "Save" }));
    await shown.findByRole("listitem", { name: "Dividend on 2026-03-01" });
    const patch = server.received.find((r) => r.method === "PATCH")!;
    expect(patch.path).toBe("/accounts/7/value-updates/5?version=1");
    expect(patch.body).toEqual({ reason: "dividend", payee: "Broker", note: "" });
  });

  test("an edit after the other person's change is rejected", async () => {
    server.refusals.push({
      status: 409,
      code: "version_conflict",
      message: "Someone else changed this meanwhile. Reload to see the newest version.",
    });
    open("/accounts/7", server);
    const shown = await list();
    const payout = await shown.findByRole("listitem", { name: "Interest on 2026-03-01" });
    await user.click(within(payout).getByRole("button", { name: "Edit" }));
    const editor = within(await screen.findByRole("form", { name: /2026-03-01/ }));
    await user.selectOptions(editor.getByLabelText("Reason"), "dividend");
    await user.click(editor.getByRole("button", { name: "Save" }));
    expect((await editor.findByRole("alert")).textContent).toContain("Reload");
    await user.click(editor.getByRole("button", { name: "Reload" }));
    // The editor closes, and the list shows what is stored.
    await shown.findByRole("listitem", { name: "Interest on 2026-03-01" });
    expect(screen.queryByRole("form", { name: /2026-03-01/ })).toBeNull();
  });

  test("delete one", async () => {
    open("/accounts/7", server);
    const shown = await list();
    const costs = await shown.findByRole("listitem", { name: "Costs on 2026-03-02" });
    await user.click(within(costs).getByRole("button", { name: "Delete" }));
    await user.click(within(costs).getByRole("button", { name: "Delete" }));
    await waitFor(() =>
      expect(server.received.find((r) => r.method === "DELETE")?.path).toBe(
        "/accounts/7/value-updates/6?version=1",
      ),
    );
  });

  test("an on-budget account has no value updates", async () => {
    open("/accounts/1", server);
    await screen.findByRole("heading", { name: "Main" });
    expect(screen.queryByRole("region", { name: "Value updates" })).toBeNull();
    expect(screen.queryByRole("form", { name: "Update value" })).toBeNull();
  });
});
