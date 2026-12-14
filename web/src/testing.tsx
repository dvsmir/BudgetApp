import { QueryClientProvider } from "@tanstack/react-query";
import { render, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { vi } from "vitest";
import type {
  Account,
  Amounts,
  Budget,
  Category,
  CategoryGroup,
  Currency,
  CurrencyBudget,
  Entry,
  Tag,
} from "./api";
import { App } from "./App";
import { createQueryClient } from "./data";

/** A small stand-in for the service. Tests change its data and look at what it received. */
export class FakeServer {
  user: { id: number; name: string } | null = { id: 1, name: "Anna" };
  accounts: Account[] = [account(1, "Main", "EUR", "onBudget")];
  categories: Category[] = [
    { id: 1, type: "expense", name: "Food", archived: false, used: false, version: 1 },
    { id: 2, type: "expense", name: "Household", archived: false, used: false, version: 1 },
    { id: 3, type: "income", name: "Salary", archived: false, used: false, version: 1 },
  ];
  groups: CategoryGroup[] = [];
  /** The budget of a month. */
  budget: (month: string) => Budget = () => ({ firstMonth: null, currencies: [] });
  tags: Tag[] = [{ id: 1, name: "Renovation", archived: false, used: false, version: 1 }];
  entries: Entry[] = [];
  /** Addresses of what was read, in order. */
  read: string[] = [];
  /** Changes that arrived, in order. */
  received: { method: string; path: string; body: any }[] = [];
  /** Answers to the next changes, instead of saving them. */
  refusals: { status: number; code: string; message: string }[] = [];

  async handle(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname.replace("/api/v1", "");
    const { method } = request;
    if (!this.user) {
      return json(401, { code: "unauthenticated", message: "Please log in." });
    }
    if (method === "GET") {
      this.read.push(path + url.search);
      if (path === "/me") return json(200, this.user);
      if (path === "/accounts") return json(200, this.accounts);
      if (path === "/categories") return json(200, this.categories);
      if (path === "/category-groups") return json(200, this.groups);
      if (path === "/budget") return json(200, this.budget(url.searchParams.get("month")!));
      if (path === "/tags") return json(200, this.tags);
      if (path === "/summary") return json(200, []);
      if (path === "/transactions") return json(200, { entries: this.entries, nextCursor: null });
      const entry = this.entries.find((entry) => path === `/transactions/${entry.id}`);
      if (entry) return json(200, entry);
      return json(404, { code: "not_found", message: "This record does not exist." });
    }
    const text = await request.text();
    const body = text ? JSON.parse(text) : null;
    this.received.push({ method, path: path + url.search, body });
    const refusal = this.refusals.shift();
    if (refusal) {
      return json(refusal.status, refusal);
    }
    if (path === "/categories") {
      const category = { id: 9, archived: false, used: false, version: 1, ...body };
      this.categories = [...this.categories, category];
      return json(201, category);
    }
    return json(200, { id: 99, ...body });
  }
}

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

export function account(
  id: number,
  name: string,
  currency: Account["currency"],
  type: Account["type"],
): Account {
  const amounts = { openingBalance: "0.00", openingDate: "2026-01-01", balance: "0.00" };
  return { id, name, currency, type, ...amounts, archived: false, used: true, version: 1 };
}

/** Amounts of a category. Those that are not given are zero. */
export function amounts(given: Partial<Amounts>): Amounts {
  const zero = { before: "0.00", assigned: "0.00", spending: "0.00", moved: "0.00" };
  return { ...zero, activity: given.spending ?? "0.00", available: "0.00", ...given };
}

/** The budget of a currency with the amounts of its categories by id. */
export function inCurrency(
  currency: Currency,
  readyToAssign: string,
  categories: Record<number, Amounts>,
): CurrencyBudget {
  return {
    currency,
    readyToAssign,
    assignedLater: "0.00",
    overspent: "0.00",
    copyable: "0.00",
    groups: [],
    categories: Object.entries(categories).map(([id, found]) => ({
      ...found,
      categoryId: Number(id),
    })),
  };
}

/** Opens the app at a path, connected to the server. The router tells the current address. */
export function open(path: string, server: FakeServer) {
  const router = createMemoryRouter([{ path: "*", element: <App /> }], { initialEntries: [path] });
  // Missing in jsdom. The tests in a real browser check both.
  vi.stubGlobal("scrollTo", () => {});
  HTMLElement.prototype.hidePopover ??= () => {};
  vi.stubGlobal("fetch", (request: Request) => server.handle(request));
  const page = render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  const address = () => router.state.location.pathname + router.state.location.search;
  return { ...page, router, address };
}

/** The form beside the list, or the category beside the budget. */
export const side = () => within(document.querySelector<HTMLElement>(".side")!);

/** Opens the app at the address of a form and waits for it. */
export async function openForm(path: string, server: FakeServer) {
  const page = open(path, server);
  await waitFor(() => side().getByRole("radio", { name: "Expense" }));
  return page;
}

/** Makes the screen as wide as the one of a computer. */
export function wideScreen() {
  const query = { matches: true, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("matchMedia", () => query);
}
