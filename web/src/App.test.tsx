import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FakeServer, open } from "./testing";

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

test("shows navigation and the user", async () => {
  open("/", server);
  expect(await screen.findByText("Anna")).toBeTruthy();
  for (const name of ["Budget", "Entries", "Accounts", "Add", "Categories", "Tags", "More"]) {
    expect(screen.getByRole("link", { name })).toBeTruthy();
  }
});

test("an ended session leads to the login screen", async () => {
  open("/transactions/new", server);
  await user.type(await screen.findByLabelText("Amount"), "5");
  await user.selectOptions(screen.getByLabelText("Category"), "Food");
  server.user = null;
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByRole("button", { name: "Log in" })).toBeTruthy();
});

test("logging out leads to the login screen", async () => {
  open("/accounts", server);
  await screen.findByRole("link", { name: /Main/ });
  await user.click(screen.getByRole("button", { name: "Log out" }));
  expect(await screen.findByRole("button", { name: "Log in" })).toBeTruthy();
  expect(server.received[0]!.path).toBe("/logout");
});

test("errors of the service are shown as they are", async () => {
  server.refusals = [{ status: 409, code: "name_taken", message: "This name is already taken." }];
  open("/tags", server);
  await user.type(await screen.findByLabelText("New tag"), "Renovation{Enter}");
  expect((await screen.findByRole("alert")).textContent).toBe("This name is already taken.");
});

test("a lost connection is explained", async () => {
  open("/tags", server);
  await screen.findByLabelText("New tag");
  vi.stubGlobal("fetch", () => Promise.reject(new TypeError("failed")));
  await user.type(screen.getByLabelText("New tag"), "Trip{Enter}");
  expect((await screen.findByRole("alert")).textContent).toContain("cannot be reached");
});

test("deleting asks first", async () => {
  open("/tags", server);
  await user.click(await screen.findByRole("button", { name: "Delete" }));
  expect(server.received).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  await user.click(screen.getByRole("button", { name: "Delete" }));
  await user.click(screen.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(server.received[0]?.path).toBe("/tags/1?version=1"));
});
