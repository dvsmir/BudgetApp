import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FakeServer, open, openForm, side } from "./testing";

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

/** The names in the menu, and which one is marked. */
const menu = () => {
  const places = [...screen.getByRole("navigation").querySelectorAll(".place")];
  return {
    names: places.map((place) => place.textContent),
    current: places.filter((place) => place.hasAttribute("aria-current")).map((p) => p.textContent),
  };
};

test("the menu has the daily pages and the settings, and marks the current one", async () => {
  open("/", server);
  await waitFor(() => expect(menu().current).toEqual(["Dashboard"]));
  expect(menu().names).toEqual([
    "Dashboard",
    "Budget",
    "Transactions",
    "Deductions",
    "Trends",
    "Settings",
  ]);
  await user.click(screen.getByRole("link", { name: "Transactions" }));
  await screen.findByRole("heading", { name: "Transactions" });
  expect(menu().current).toEqual(["Transactions"]);

  await user.click(screen.getByRole("link", { name: "Settings" }));
  await screen.findByRole("heading", { name: "Settings" });
  expect(menu().current).toEqual(["Settings"]);
  // The page of an account belongs to the settings.
  await user.click(await screen.findByRole("link", { name: /Main/ }));
  await screen.findByRole("heading", { name: "Main" });
  expect(menu().current).toEqual(["Settings"]);
});

test("addresses of earlier versions keep their month and their filter", async () => {
  for (const [old, now] of [
    // The app opened on the budget before it had a dashboard.
    ["/?month=2026-11", "/budget?month=2026-11"],
    ["/?month=2026-11&currency=RUB", "/budget?month=2026-11&currency=RUB"],
    ["/entries", "/transactions"],
    [
      "/entries?account=1&from=2026-12-01&to=2026-12-31",
      "/transactions?account=1&from=2026-12-01&to=2026-12-31",
    ],
    ["/accounts", "/settings#accounts"],
    ["/categories", "/settings#categories"],
    ["/tags", "/settings#tags"],
    ["/more", "/"],
  ] as const) {
    const { address } = open(old, server);
    await waitFor(() => expect(address()).toBe(now));
    cleanup();
  }
});

test("an ended session leads to the login screen", async () => {
  await openForm("/transactions/new", server);
  await user.type(side().getByLabelText("Amount"), "5");
  await user.selectOptions(side().getByLabelText("Category"), "Food");
  server.user = null;
  await user.click(screen.getByRole("button", { name: "Save and close" }));
  expect(await screen.findByRole("button", { name: "Log in" })).toBeTruthy();
});

test("logging out leads to the login screen", async () => {
  const { address } = open("/settings", server);
  await screen.findByRole("link", { name: /Main/ });
  await user.click(screen.getByRole("link", { name: "Log out" }));
  expect(await screen.findByRole("button", { name: "Log in" })).toBeTruthy();
  expect(server.received.map(({ path }) => path)).toEqual(["/logout"]);
  // Logging in again does not log out again.
  expect(address()).not.toBe("/logout");
});

test("errors of the service are shown as they are", async () => {
  server.refusals = [{ status: 409, code: "name_taken", message: "This name is already taken." }];
  open("/settings", server);
  await user.type(await screen.findByLabelText("New tag"), "Renovation{Enter}");
  expect((await screen.findByRole("alert")).textContent).toBe("This name is already taken.");
});

test("a lost connection is explained", async () => {
  open("/settings", server);
  await screen.findByLabelText("New tag");
  vi.stubGlobal("fetch", () => Promise.reject(new TypeError("failed")));
  await user.type(screen.getByLabelText("New tag"), "Trip{Enter}");
  expect((await screen.findByRole("alert")).textContent).toContain("cannot be reached");
});

test("deleting asks first", async () => {
  open("/settings", server);
  await user.click(await screen.findByRole("button", { name: "Delete Renovation" }));
  expect(server.received).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  await user.click(screen.getByRole("button", { name: "Delete Renovation" }));
  await user.click(screen.getByRole("button", { name: "Delete Renovation" }));
  await waitFor(() => expect(server.received[0]?.path).toBe("/tags/1?version=1"));
});
