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
  CurrencyYear,
  Dashboard,
  Entry,
  Import,
  DeductionsYear,
  Move,
  PayDetails,
  PlanRow,
  Plans,
  Payer,
  PayIncome,
  RepaymentYear,
  Repaid,
  Series,
  Source,
  Tag,
  Transfer,
  Trends,
  ValueUpdateItem,
  AccountPeriod,
  Wealth,
  WealthPeriod,
} from "./api";
import { App } from "./App";
import { createQueryClient } from "./data";

/** A small stand-in for the service. Tests change its data and look at what it received. */
export class FakeServer {
  user: { id: number; name: string } | null = { id: 1, name: "Anna" };
  accounts: Account[] = [account(1, "Main", "EUR", "onBudget")];
  categories: Category[] = [
    category(1, "expense", "Food"),
    category(2, "expense", "Household"),
    category(3, "income", "Salary"),
  ];
  groups: CategoryGroup[] = [];
  /** The budget of a month. */
  budget: (month: string) => Budget = () => ({ firstMonth: null, currencies: [] });
  /** The dashboard of a year, seen in a current month. */
  dashboard: (year: number, month: string) => Dashboard = (year) => ({
    year,
    firstYear: year,
    lastYear: year,
    now: [],
    currencies: [],
    wealth: [],
  });
  tags: Tag[] = [{ id: 1, name: "Renovation", archived: false, used: false, version: 1 }];
  entries: Entry[] = [];
  imports: Import[] = [];
  /** The CSV file that Save configuration gets. */
  configurationFile = "Type,Name\n";
  transfers: Transfer[] = [];
  /** Answers to changes at these paths, by method and path, such as `POST /imports`. */
  answers: Record<string, (body: any) => [number, unknown] | Promise<[number, unknown]>> = {};
  /** Addresses of what was read, in order. */
  read: string[] = [];
  /** Changes that arrived, in order. */
  received: { method: string; path: string; body: any }[] = [];
  /** Value updates by the id of their account, newest first. */
  valueUpdates: Record<number, ValueUpdateItem[]> = {};
  /** Repayments by the id of their account, newest year first. */
  repayments: Record<number, RepaymentYear[]> = {};
  /** The Deductions page of a year. */
  deductions: (year: number) => DeductionsYear = (year) => ({
    year,
    firstYear: year,
    lastYear: year,
    open: [],
    sources: [],
  });
  /** All years, seen in a current month. */
  trends: (month: string) => Trends = (month) => {
    const year = Number(month.slice(0, 4));
    return {
      firstYear: year,
      lastYear: year,
      totals: [],
      wealth: [],
      pay: [],
      income: [],
      costs: [],
      repayments: [],
    };
  };
  payers: Payer[] = [];
  payDetails: PayDetails[] = [];
  /** Income near the date, before the service compares it with the net amount. */
  arrived: PayIncome[] = [];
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
      if (path === "/dashboard") {
        const year = Number(url.searchParams.get("year"));
        return json(200, this.dashboard(year, url.searchParams.get("month")!));
      }
      if (path === "/summary") return json(200, []);
      if (path === "/imports") return json(200, this.imports);
      if (path === "/configuration/csv") return json(200, { content: this.configurationFile });
      const updates = path.match(/^\/accounts\/(\d+)\/value-updates$/);
      if (updates) return json(200, this.valueUpdates[Number(updates[1])] ?? []);
      const repaid = path.match(/^\/accounts\/(\d+)\/repayments$/);
      if (repaid) return json(200, this.repayments[Number(repaid[1])] ?? []);
      if (path === "/transactions") return json(200, { entries: this.entries, nextCursor: null });
      if (path === "/deductions") return json(200, this.deductions(Number(url.searchParams.get("year"))));
      if (path === "/trends") return json(200, this.trends(url.searchParams.get("month")!));
      if (path === "/pay-details/payers") return json(200, this.payers);
      if (path === "/pay-details/candidates") {
        const net = url.searchParams.get("net");
        return json(
          200,
          this.arrived.map((income) => ({ ...income, fits: income.amount === net })),
        );
      }
      const details = this.payDetails.find(({ id }) => path === `/pay-details/${id}`);
      if (details) return json(200, details);
      const entry = this.entries.find((entry) => path === `/transactions/${entry.id}`);
      if (entry) return json(200, entry);
      const transfer = this.transfers.find((transfer) => path === `/transfers/${transfer.id}`);
      if (transfer) return json(200, transfer);
      return json(404, { code: "not_found", message: "This record does not exist." });
    }
    const text = await request.text();
    const body = text ? JSON.parse(text) : null;
    this.received.push({ method, path: path + url.search, body });
    const refusal = this.refusals.shift();
    if (refusal) {
      return json(refusal.status, refusal);
    }
    const answer = this.answers[`${method} ${path}`];
    if (answer) {
      const [status, reply] = await answer(body);
      return status === 204 ? new Response(null, { status }) : json(status, reply);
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
  balance = "0.00",
  archived = false,
): Account {
  const amounts = { openingBalance: "0.00", openingDate: "2026-01-01", balance };
  const rest = { repayments: false, interest: [], used: true, keywords: [], version: 1 };
  return { id, name, currency, type, ...amounts, archived, ...rest };
}

/** A category that nothing uses, without keywords. */
export function category(id: number, type: Category["type"], name: string): Category {
  return { id, type, name, archived: false, used: false, keywords: [], version: 1 };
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
    leftToAssign: readyToAssign,
    waiting: "0.00",
    assignedLater: "0.00",
    overspent: "0.00",
    copyable: { assigned: "0.00", income: "0.00", savings: "0.00" },
    income: plans([]),
    savings: plans([]),
    averages: [],
    groups: [],
    categories: Object.entries(categories).map(([id, found]) => ({
      ...found,
      categoryId: Number(id),
    })),
  };
}

/** Planned amounts with the sums of their rows. Amounts that are not given are zero. */
export function plans(rows: (Partial<PlanRow> & { id: number })[]): Plans {
  const all = rows.map((row) => ({ planned: "0.00", actual: "0.00", open: "0.00", ...row }));
  const sum = (name: "planned" | "actual" | "open") =>
    text(all.reduce((sum, row) => sum + cents(row[name]), 0));
  return { planned: sum("planned"), actual: sum("actual"), open: sum("open"), rows: all };
}

const cents = (amount: string) => Math.round(Number(amount) * 100);
const text = (cents: number) => (cents / 100).toFixed(2);

/** Income or costs of a category, by month from 1 to 12. */
export function source(
  categoryId: number,
  months: Record<number, string>,
  average = "0.00",
): Source {
  return { categoryId, ...series(months, average) };
}

/** Repayments to an account, by month from 1 to 12. */
export function repaid(
  accountId: number,
  months: Record<number, string>,
  average = "0.00",
): Repaid {
  return { accountId, ...series(months, average) };
}

function series(months: Record<number, string>, average: string): Series {
  const all = Array.from({ length: 12 }, (_, index) => months[index + 1] ?? "0.00");
  const total = text(all.reduce((sum, amount) => sum + cents(amount), 0));
  return { months: all, total, average };
}

const FLOWS = ["income", "costs", "repayments", "transfers", "opened"] as const;
type Flows = Partial<Record<(typeof FLOWS)[number], string>> & {
  moves?: Move[];
  repaidInterest?: string;
};

/**
 * A currency in a year. The service calculates balance, change and funds, and the sums of the
 * lists. Here they are calculated from the given amounts by month from 1 to 12.
 */
export function currencyYear(
  currency: Currency,
  given: {
    year?: number;
    start?: string;
    /** Months that have started. All by default. */
    started?: number;
    months?: Record<number, Flows>;
    income?: Source[];
    costs?: Source[];
    repayments?: Repaid[];
  },
): CurrencyYear {
  const year = given.year ?? 2026;
  const started = given.started ?? 12;
  let funds = cents(given.start ?? "0.00");
  const total = {
    income: 0,
    costs: 0,
    repayments: 0,
    balance: 0,
    transfers: 0,
    opened: 0,
    change: 0,
  };
  const months = Array.from({ length: 12 }, (_, index) => {
    const flows = given.months?.[index + 1] ?? {};
    const [income, costs, repayments, transfers, opened] = FLOWS.map((name) =>
      cents(flows[name] ?? "0.00"),
    ) as [number, number, number, number, number];
    const balance = income - costs - repayments;
    const change = balance + transfers + opened;
    funds += change;
    const amounts = { income, costs, repayments, balance, transfers, opened, change };
    for (const [name, value] of Object.entries(amounts)) {
      total[name as keyof typeof total] += value;
    }
    return {
      month: `${year}-${String(index + 1).padStart(2, "0")}`,
      started: index < started,
      inUse: index < started && (Object.keys(flows).length > 0 || funds !== 0),
      moves: flows.moves ?? [],
      repaidInterest: flows.repaidInterest ?? null,
      repaidOff: flows.repaidInterest ? text(repayments - cents(flows.repaidInterest)) : null,
      ...Object.fromEntries(Object.entries(amounts).map(([name, value]) => [name, text(value)])),
      funds: text(funds),
    } as CurrencyYear["months"][number];
  });
  const sum = (sources: Series[]) => {
    const months = Array.from({ length: 12 }, (_, index) =>
      text(sources.reduce((sum, source) => sum + cents(source.months[index]!), 0)),
    );
    const all = text(sources.reduce((sum, source) => sum + cents(source.total), 0));
    const average = text(sources.reduce((sum, source) => sum + cents(source.average), 0));
    return { months, total: all, average };
  };
  return {
    currency,
    start: given.start ?? "0.00",
    months,
    total: {
      ...(Object.fromEntries(
        Object.entries(total).map(([name, value]) => [name, text(value)]),
      ) as Omit<CurrencyYear["total"], "funds">),
      funds: text(funds),
    },
    income: given.income ?? [],
    costs: given.costs ?? [],
    incomeSum: sum(given.income ?? []),
    costsSum: sum(given.costs ?? []),
    repayments: given.repayments ?? [],
    repaymentsSum: sum(given.repayments ?? []),
  };
}

const CHANGES = ["moved", "interest", "dividend", "fees", "market", "opened"] as const;
const REASONS = [
  "incomeLessCosts",
  "gains",
  "debtInterest",
  "fees",
  "market",
  "exchanged",
  "opened",
  "onItsWay",
] as const;
type Changes = Partial<Record<(typeof CHANGES)[number], string>>;
type Reasons = Partial<Record<(typeof REASONS)[number], string>>;

/**
 * The wealth of a currency in a year. The reasons are given by month from 1 to 12, and the
 * accounts with their start and changes. Everything else is calculated, as the service does.
 */
export function wealthYear(
  currency: Currency,
  given: {
    year?: number;
    start?: string;
    started?: number;
    months?: Record<number, Reasons>;
    accounts?: { id: number | null; start?: string; months?: Record<number, Changes> }[];
  },
): Wealth {
  const all = Array.from({ length: 12 }, (_, index) => index + 1);
  const periods = <K extends string>(
    keys: readonly K[],
    start: string | undefined,
    months: Record<number, Partial<Record<K, string>>> | undefined,
  ) => {
    const row = (of: number[], start: number) => {
      const sums = keys.map((key) =>
        of.reduce((sum, month) => sum + cents(months?.[month]?.[key] ?? "0.00"), 0),
      );
      const change = sums.reduce((a, b) => a + b, 0);
      return {
        inUse: start !== 0 || of.some((month) => months?.[month] !== undefined),
        start: text(start),
        change: text(change),
        end: text(start + change),
        ...(Object.fromEntries(keys.map((key, at) => [key, text(sums[at]!)])) as Record<K, string>),
      };
    };
    let balance = cents(start ?? "0.00");
    const total = row(all, balance);
    const rows = all.map((month) => {
      const found = row([month], balance);
      balance = cents(found.end);
      return found;
    });
    return { months: rows, total };
  };
  const zero = Object.fromEntries(CHANGES.map((key) => [key, "0.00"])) as Record<string, string>;
  const own = periods(REASONS, given.start, given.months);
  const accounts = (given.accounts ?? []).map(({ id, start, months }) => ({
    accountId: id,
    ...(periods(CHANGES, start, months) as { months: AccountPeriod[]; total: AccountPeriod }),
  }));
  const withSums = (row: object, pick: (a: (typeof accounts)[number]) => AccountPeriod) => {
    const sums = CHANGES.map((key) => [
      key,
      text(accounts.reduce((sum, account) => sum + cents(pick(account)[key]), 0)),
    ]);
    return {
      ...zero,
      ...Object.fromEntries(sums),
      ...row,
    } as unknown as WealthPeriod;
  };
  return {
    currency,
    months: own.months.map((row, index) => ({
      month: `${given.year ?? 2026}-${String(index + 1).padStart(2, "0")}`,
      started: index < (given.started ?? 12),
      ...withSums(row, (account) => account.months[index]!),
    })),
    total: withSums(own.total, (account) => account.total),
    accounts,
  };
}

/** Opens the app at a path, connected to the server. The router tells the current address. */
export function open(path: string, server: FakeServer) {
  const router = createMemoryRouter([{ path: "*", element: <App /> }], { initialEntries: [path] });
  // Missing in jsdom. The tests in a real browser check both.
  vi.stubGlobal("scrollTo", () => {});
  HTMLElement.prototype.scrollIntoView ??= () => {};
  vi.stubGlobal("fetch", (request: Request) => server.handle(request));
  const page = render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  const address = () => {
    const { pathname, search, hash } = router.state.location;
    return pathname + search + hash;
  };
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
