import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { CurrencyYear, Dashboard } from "../api";
import { account, currencyYear, FakeServer, open, repaid, source } from "../testing";
import { scaleOf } from "./FundsGraph";

let server: FakeServer;
const user = userEvent.setup();

/** EUR and RUB in a year, seen in August 2026. */
function board(year: number, extra: CurrencyYear[] = []): Dashboard {
  const started = year < 2026 ? 12 : 8;
  return {
    year,
    firstYear: 2025,
    lastYear: 2026,
    now: [
      { currency: "EUR", funds: "12050.00", debts: "-120000.00", assets: "215000.00" },
      { currency: "RUB", funds: "107000.00", debts: "0.00", assets: "4500000.00" },
    ],
    currencies: [
      currencyYear("EUR", {
        year,
        started,
        start: "1000.00",
        months: {
          1: { income: "3000.00", costs: "750.00" },
          2: { costs: "300.00", transfers: "500.00" },
          3: { transfers: "-780.00" },
        },
        income: [
          source(3, { 1: "3000.00" }, "375.00"),
        ],
        costs: [
          source(1, { 1: "800.00", 2: "300.00" }, "137.50"),
          source(2, { 1: "-50.00" }, "-6.25"),
        ],
      }),
      ...extra,
      currencyYear("RUB", {
        year,
        started,
        months: { 1: { transfers: "60000.00" }, 2: { costs: "100.50" }, 3: { costs: "100.50" } },
        costs: [source(1, { 2: "100.50", 3: "100.50" }, "25.13")],
      }),
    ],
    investments: [],
  };
}

type Row = Dashboard["investments"][number]["rows"][number];

/** A row of investments from `start transfers interest dividend costs market`. */
function investment(accountId: number, name: string, amounts: string, archived = false): Row {
  const [start, transfers, interest, dividend, costs, market] = amounts.split(" ").map(Number);
  const result = interest! + dividend! + costs! + market!;
  const end = start! + transfers! + result;
  const text = (n: number) => n.toFixed(2);
  return {
    accountId,
    name,
    archived,
    start: text(start!),
    transfers: text(transfers!),
    interest: text(interest!),
    dividend: text(dividend!),
    costs: text(costs!),
    market: text(market!),
    end: text(end),
    result: text(result),
  };
}

function section(currency: "EUR" | "USD" | "RUB", rows: Row[]) {
  const keys = ["start", "transfers", "interest", "dividend", "costs", "market", "end", "result"];
  const total = Object.fromEntries(
    keys.map((key) => [
      key,
      rows.reduce((sum, row) => sum + Number(row[key as keyof Row]), 0).toFixed(2),
    ]),
  ) as Dashboard["investments"][number]["total"];
  return { currency, rows, total };
}

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 7, 15, 12) });
  server = new FakeServer();
  server.accounts = [
    account(1, "Main", "EUR", "onBudget", "12000.00"),
    account(2, "Карта", "RUB", "onBudget", "107000.00"),
    account(3, "Old bank", "EUR", "onBudget", "50.00", true),
    account(4, "Closed", "EUR", "onBudget", "0.00", true),
    account(5, "Mortgage", "EUR", "tracking", "-120000.00"),
    account(6, "Paid loan", "EUR", "tracking", "0.00"),
    account(7, "House", "EUR", "tracking", "215000.00"),
    account(8, "Dacha", "RUB", "tracking", "4500000.00"),
  ];
  server.dashboard = (year) => board(year);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const heading = () => screen.findByRole("heading", { level: 1 });
const part = (name: string) => within(screen.getByRole("region", { name }));
const table = () => document.querySelector<HTMLElement>(".year-table")!;
/** The texts of the cells of a row of the table, by the name in its first cell. */
const row = (name: string) => {
  const found = [...table().querySelectorAll("tr")].find(
    (row) => row.querySelector("th")?.textContent === name,
  )!;
  return [...found.querySelectorAll("td")].map((cell) =>
    [...cell.querySelectorAll(".money")].map((money) => money.textContent).join(" "),
  );
};
const titles = () => [...table().querySelectorAll("thead th")].map((th) => th.textContent);
/** Name, amount and average of each row of a list. */
const listed = (kind: "income" | "costs" | "repayments", currency: string) => {
  const found = [...document.querySelectorAll(`.sources[data-kind="${kind}"]`)].find(
    (t) => t.querySelector("thead th")?.textContent === currency,
  )!;
  return [...found.querySelectorAll("tbody tr")].map((row) => {
    const [name, bar, amount, average] = [...row.children];
    const width = (bar!.querySelector("span") as HTMLElement | null)?.style.width ?? "none";
    return [name!.textContent, width, amount!.textContent, average!.textContent].join(" | ");
  });
};

describe("the first page", () => {
  test("opens on the dashboard of the current year", async () => {
    open("/", server);
    expect((await heading()).textContent).toBe("Dashboard of 2026");
    expect(server.read).toContain("/dashboard?year=2026&month=2026-08");
    expect(screen.getByRole("link", { name: "Previous year" }).getAttribute("href")).toBe(
      "/?year=2025",
    );
    expect(screen.queryByRole("link", { name: "Next year" })).toBeNull();
  });

  test("returns to the year and month that were shown", async () => {
    const page = open("/?year=2025&detail=02", server);
    expect((await heading()).textContent).toBe("Dashboard of 2025");
    const february = () => screen.getByRole("button", { name: "Feb", pressed: true });
    await waitFor(february);
    await user.click(part("Funds now").getByRole("link", { name: /Main/ }));
    await waitFor(() => expect(page.address()).toBe("/accounts/1"));
    await page.router.navigate(-1);
    await waitFor(() => expect(page.address()).toBe("/?year=2025&detail=02"));
    await waitFor(february);
    expect(screen.queryByRole("link", { name: "Next year" })).toBeTruthy();
  });

  test("leads to the first account", async () => {
    server.accounts = [];
    open("/", server);
    await waitFor(() => screen.getByRole("link", { name: "adding an account" }));
  });
});

test("what there is now, in two currencies and without converting", async () => {
  open("/", server);
  await heading();
  const funds = part("Funds now");
  expect(document.querySelector(".now .sums")!.textContent).toBe("€12,050.00₽107,000");
  const names = (region: ReturnType<typeof part>) =>
    region.getAllByRole("link").map((link) => link.firstChild!.textContent);
  // An archived account counts while it has money.
  expect(names(funds)).toEqual(["Main", "Old bank", "Карта"]);
  // A debt that is paid off is in neither part.
  expect(names(part("Debts now"))).toEqual(["Mortgage"]);
  expect(part("Debts now").getByText("-€120,000.00", { selector: ".sums .money" })).toBeTruthy();
  expect(names(part("Assets now"))).toEqual(["House", "Dacha"]);
  const sums = part("Assets now").getAllByText(/./, { selector: ".sums .money" });
  expect(sums.map((sum) => sum.textContent)).toEqual(["€215,000.00", "₽4,500,000"]);
  expect(funds.getByRole("link", { name: /Карта/ }).getAttribute("href")).toBe("/accounts/2");
});

describe("month by month", () => {
  test("one line per currency, costs as money that went out, and whole rubles", async () => {
    open("/", server);
    await heading();
    expect(titles()).toEqual(["Month", "Income", "Costs", "Balance", "Transfers", "Funds"]);
    expect(row("Start")).toEqual(["", "", "", "", "€1,000.00 ₽0"]);
    expect(row("January")).toEqual([
      "€3,000.00 ·",
      "-€750.00 ·",
      "€2,250.00 ·",
      "· ₽60,000",
      "€3,250.00 ₽60,000",
    ]);
    expect(row("February")).toEqual([
      "· ·",
      "-€300.00 -₽101",
      "-€300.00 -₽101",
      "€500.00 ·",
      "€3,450.00 ₽59,900",
    ]);
    // A payment to an account without regular repayments is a transfer, not a cost.
    expect(row("March")).toEqual([
      "· ·",
      "· -₽101",
      "· -₽101",
      "-€780.00 ·",
      "€2,670.00 ₽59,799",
    ]);
    // Each month and the year are rounded from the exact amounts.
    expect(row("Total")[1]).toBe("-€1,050.00 -₽201");
    expect(screen.getByText(/Transfers are neither income nor costs/)).toBeTruthy();
  });

  test("a month that has not started has no amounts", async () => {
    open("/", server);
    await heading();
    expect(row("August")).toEqual(["· ·", "· ·", "· ·", "· ·", "€2,670.00 ₽59,799"]);
    expect(row("September")).toEqual(["", "", "", "", ""]);
    expect(within(table()).queryByRole("button", { name: "September" })).toBeNull();
    expect(screen.getByRole("button", { name: /^Sep/ }).hasAttribute("disabled")).toBe(true);
  });

  test("dollars only in the months and years that have them", async () => {
    const dollars = currencyYear("USD", {
      started: 8,
      months: { 3: { transfers: "1000.00" }, 6: { costs: "820.00" }, 7: { transfers: "-180.00" } },
    });
    server.dashboard = (year) => board(year, year === 2026 ? [dollars] : []);
    open("/", server);
    await heading();
    expect(row("Total")[4]).toBe("€2,670.00 $0.00 ₽59,799");
    expect(row("February")[4]).toBe("€3,450.00 ₽59,900");
    expect(row("March")[4]).toBe("€2,670.00 $1,000.00 ₽59,799");
    expect(row("July")[3]).toBe("· -$180.00 ·");
    expect(row("August")[4]).toBe("€2,670.00 ₽59,799");

    await user.click(screen.getByRole("link", { name: "Previous year" }));
    await waitFor(() => expect(row("Total")[4]).toBe("€2,670.00 ₽59,799"));
    expect(document.querySelector(".year-table")!.textContent).not.toContain("$");
  });

  test("a column and a list for regular repayments", async () => {
    server.accounts.push(account(9, "Car credit", "EUR", "tracking", "-4000.00"));
    server.dashboard = (year) =>
      year === 2025
        ? board(year)
        : {
            ...board(year),
            currencies: [
              currencyYear("EUR", {
                started: 8,
                start: "1000.00",
                months: {
                  2: { repayments: "200.00" },
                  3: {
                    income: "3000.00",
                    costs: "1900.00",
                    repayments: "780.00",
                    transfers: "-500.00",
                  },
                },
                repayments: [
                  repaid(5, { 3: "780.00" }, "97.50"),
                  repaid(9, { 2: "200.00" }, "25.00"),
                ],
              }),
            ],
          };
    open("/", server);
    await heading();
    expect(titles()).toEqual([
      "Month",
      "Income",
      "Costs",
      "Repayments",
      "Balance",
      "Transfers",
      "Funds",
    ]);
    expect(row("March")).toEqual([
      "€3,000.00",
      "-€1,900.00",
      "-€780.00",
      "€320.00",
      "-€500.00",
      "€620.00",
    ]);
    expect(row("Total")[2]).toBe("-€980.00");
    expect(screen.getByText(/income without costs and repayments/)).toBeTruthy();
    expect(listed("repayments", "EUR")).toEqual([
      "Mortgage | 100% | €780.00 | €97.50",
      "Car credit | 25.6% | €200.00 | €25.00",
    ]);
    expect(part("Repayments").getByRole("row", { name: /^Total/ }).textContent).toBe(
      "Total€980.00€122.50",
    );
    // The chosen month, largest first.
    await user.click(screen.getByRole("button", { name: "Feb" }));
    expect(listed("repayments", "EUR")).toEqual([
      "Car credit | 100% | €200.00 | €25.00",
      "Mortgage | none | · | €97.50",
    ]);

    // A year without repayments has neither.
    await user.click(screen.getByRole("link", { name: "Previous year" }));
    await waitFor(() => expect(titles()).not.toContain("Repayments"));
    expect(screen.queryByRole("region", { name: "Repayments" })).toBeNull();
    expect(screen.queryByText(/repayments/)).toBeNull();
  });

  test("a column for accounts opened during the year", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [currencyYear("EUR", { year, months: { 12: { opened: "12000.00" } } })],
    });
    open("/", server);
    await heading();
    expect(titles()).toEqual([
      "Month",
      "Income",
      "Costs",
      "Balance",
      "Transfers",
      "Opened",
      "Funds",
    ]);
    expect(row("December")).toEqual(["·", "·", "·", "·", "€12,000.00", "€12,000.00"]);
  });
});

describe("graph of the funds", () => {
  const strip = (currency: string) =>
    document.querySelector(`.strip[data-currency="${currency}"]`)!;
  const points = (currency: string) =>
    strip(currency).querySelector("polyline")!.getAttribute("points")!.split(" ").filter(Boolean);

  test("has a graph per currency that ends with the current month", async () => {
    open("/", server);
    await heading();
    expect(points("EUR")).toHaveLength(8);
    expect(points("RUB")).toHaveLength(8);
    expect(screen.getByText("August, so far")).toBeTruthy();
    expect(strip("EUR").querySelector(".readout")!.textContent).toBe("€2,670.00 +€0.00");
    // The keyboard moves the marker in all graphs.
    const slider = screen.getByRole("slider", { name: "Month in the graphs" });
    fireEvent.change(slider, { target: { value: "0" } });
    expect(slider.getAttribute("aria-valuetext")).toBe("January: €3,250.00, ₽60,000");
    expect(strip("RUB").querySelector(".readout")!.textContent).toBe("₽60,000 +₽60,000");
    fireEvent.change(slider, { target: { value: "11" } });
    expect(slider.getAttribute("aria-valuetext")).toBe("August: €2,670.00, ₽59,799");
  });

  test("goes below a visible zero line", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [
        currencyYear("EUR", {
          year,
          started: 8,
          start: "100.00",
          months: { 2: { costs: "300.00" } },
        }),
      ],
    });
    open("/", server);
    await heading();
    expect(strip("EUR").querySelector(".zero")).toBeTruthy();
    const labels = [...strip("EUR").querySelectorAll(".scale span")].map((s) => s.textContent);
    expect(labels).toEqual(["100", "0", "-200"]);
  });

  test("shows a year with one month as a point", async () => {
    vi.setSystemTime(new Date(2026, 0, 10));
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [currencyYear("EUR", { year, started: 1, months: { 1: { opened: "500.00" } } })],
    });
    open("/", server);
    await heading();
    expect(points("EUR")).toHaveLength(1);
    expect(strip("EUR").querySelector(".dot")).toBeTruthy();
    expect(screen.getByText("January, so far")).toBeTruthy();
  });

  test("scales from zero to a round number", () => {
    expect(scaleOf([11657, 12914])).toEqual({ top: 15000, bottom: 0 });
    expect(scaleOf([46893, 107000])).toEqual({ top: 120000, bottom: 0 });
    expect(scaleOf([100, -200])).toEqual({ top: 100, bottom: -200 });
    expect(scaleOf([-50])).toEqual({ top: 0, bottom: -50 });
    expect(scaleOf([0, 0])).toEqual({ top: 1, bottom: 0 });
  });
});

describe("investments and interest", () => {
  const investments = () => document.querySelector<HTMLElement>(".investments")!;
  /** The texts of the cells of a row of the section, by the name in its first cell. */
  const line = (name: string) => {
    const found = [...investments().querySelectorAll("tr")].find(
      (row) => row.querySelector("th")?.textContent === name,
    )!;
    return [...found.querySelectorAll("td")].map((cell) => cell.textContent).join(" | ");
  };

  beforeEach(() => {
    server.dashboard = (year) => ({
      ...board(year),
      investments: [
        section("EUR", [
          investment(9, "Brokerage", "8000 2000 0 40 -3.50 410.25"),
          investment(5, "Mortgage", "-180000 9360 -3720 0 0 0"),
          investment(10, "Savings", "5000 1000 148.20 0 -12 0"),
        ]),
        section("RUB", [investment(8, "Dacha", "4500000 0 0 0 0 -120000.40", true)]),
      ],
    });
  });

  test("a year with savings, a brokerage and a mortgage", async () => {
    open("/?year=2026", server);
    await heading();
    const region = screen.getByRole("region", { name: "Investments and interest" });
    expect([...region.querySelectorAll("thead th")].map((th) => th.textContent)).toEqual([
      "Account",
      "Start",
      "In/out",
      "Interest",
      "Dividends",
      "Costs",
      "Market change",
      "End",
      "Result",
    ]);
    expect(line("Savings")).toBe(
      "€5,000.00 | €1,000.00 | €148.20 | · | -€12.00 | · | €6,136.20 | €136.20",
    );
    expect(line("Mortgage")).toBe(
      "-€180,000.00 | €9,360.00 | -€3,720.00 | · | · | · | -€174,360.00 | -€3,720.00",
    );
    expect(line("Total EUR")).toBe(
      "-€167,000.00 | €12,360.00 | -€3,571.80 | €40.00 | -€15.50 | €410.25 | " +
        "-€157,777.05 | -€3,137.05",
    );
    expect(within(region).getByRole("link", { name: "Savings" }).getAttribute("href")).toBe(
      "/accounts/10",
    );
    // Below the months and above the lists by category.
    const sections = [...document.querySelectorAll("h2")].map((h) => h.textContent);
    const at = (title: string) => sections.indexOf(title);
    expect(at("Month by month")).toBeLessThan(at("Investments and interest"));
    expect(at("Investments and interest")).toBeLessThan(at("By category"));
  });

  test("rubles in whole rubles, and an archived account marked", async () => {
    open("/?year=2026", server);
    await heading();
    expect(line("Dacha (archived)")).toBe(
      "₽4,500,000 | · | · | · | · | -₽120,000 | ₽4,380,000 | -₽120,000",
    );
    expect(line("Total RUB")).toContain("₽4,380,000");
  });

  test("a year without tracking accounts has no section", async () => {
    server.dashboard = (year) => board(year);
    open("/?year=2026", server);
    await heading();
    await screen.findByRole("heading", { name: "Month by month" });
    expect(screen.queryByRole("region", { name: "Investments and interest" })).toBeNull();
  });

  test("a year with only tracking accounts shows the section", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [],
      investments: [section("EUR", [investment(10, "Savings", "5000 0 12.34 0 0 0")])],
    });
    open("/?year=2026", server);
    await heading();
    expect(line("Savings")).toContain("€5,012.34");
    expect(screen.queryByText("Nothing was recorded in 2026.")).toBeNull();
  });

  test("choosing a month does not change it", async () => {
    const page = open("/?year=2026", server);
    await heading();
    const before = investments().textContent;
    await user.click(screen.getByRole("button", { name: "Feb" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=02"));
    expect(investments().textContent).toBe(before);
    expect(line("Savings")).toContain("€148.20");
  });
});

describe("by category", () => {
  test("the year, largest first, with a bar for comparison", async () => {
    open("/", server);
    await heading();
    expect(listed("costs", "EUR")).toEqual([
      "Food | 100% | €1,100.00 | €137.50",
      // More refunds than expenses: no bar.
      "Household | none | -€50.00 | -€6.25",
    ]);
    expect(listed("costs", "RUB")).toEqual(["Food | 100% | ₽201 | ₽25"]);
    expect(listed("income", "EUR")).toEqual(["Salary | 100% | €3,000.00 | €375.00"]);
    const total = document.querySelector('.sources[data-kind="costs"] tfoot')!.textContent;
    expect(total).toBe("Total€1,050.00€131.25");
  });

  test("a month chosen in the table, and back to the year", async () => {
    const page = open("/", server);
    await heading();
    await user.click(within(table()).getByRole("button", { name: "February" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=02"));
    expect(listed("costs", "EUR")).toEqual([
      "Food | 100% | €300.00 | €137.50",
      // Those with amounts only in other months stay at the end.
      "Household | none | · | -€6.25",
    ]);
    expect(listed("income", "EUR")[0]).toBe("Salary | none | · | €375.00");
    expect(document.querySelector('.sources[data-kind="costs"] thead')!.textContent).toContain(
      "February",
    );
    // Marked in the table and in the graphs.
    expect(document.querySelector(".year-table tr[aria-current]")!.textContent).toContain(
      "February",
    );
    expect(screen.getByText("February", { selector: ".marked" })).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Year" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026"));
    expect(listed("costs", "EUR")[0]).toBe("Food | 100% | €1,100.00 | €137.50");
    expect(document.querySelector(".year-table tr[aria-current]")).toBeNull();
  });

  test("a month chosen in the list of months", async () => {
    const page = open("/?year=2026", server);
    await heading();
    await user.click(screen.getByRole("button", { name: "Mar" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=03"));
    expect(listed("costs", "EUR")[0]).toBe("Food | none | · | €137.50");
    expect(listed("costs", "RUB")).toEqual(["Food | 100% | ₽101 | ₽25"]);
    // January is a month like the others.
    await user.click(screen.getByRole("button", { name: "Jan" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=01"));
    expect(listed("costs", "EUR")[0]).toBe("Food | 100% | €800.00 | €137.50");
    expect(screen.getByRole("button", { name: "Jan", pressed: true })).toBeTruthy();
  });
});
