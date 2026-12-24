import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { CurrencyYear, Dashboard } from "../api";
import {
  account,
  currencyYear,
  FakeServer,
  open,
  repaid,
  source,
  wealthYear,
  wideScreen,
} from "../testing";
import { ticksOf } from "./YearGraphs";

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
      {
        currency: "EUR",
        funds: "12050.00",
        debts: "-120000.00",
        assets: "215000.00",
        wealth: "107050.00",
        monthChange: "-80.00",
        yearChange: "1920.00",
      },
      {
        currency: "RUB",
        funds: "107000.00",
        debts: "0.00",
        assets: "4500000.00",
        wealth: "4607000.00",
        monthChange: "0.00",
        yearChange: "59799.00",
      },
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
    wealth: [
      wealthYear("EUR", {
        year,
        started,
        start: "96000.00",
        months: {
          1: { incomeLessCosts: "2250.00" },
          2: { incomeLessCosts: "-300.00", gains: "148.20", debtInterest: "-310.25" },
          3: { fees: "-12.00", market: "200.00" },
        },
        accounts: [
          {
            id: null,
            start: "1000.00",
            months: { 1: { moved: "2250.00" }, 2: { moved: "200.00" }, 3: { moved: "-780.00" } },
          },
          {
            id: 7,
            start: "215000.00",
            months: { 3: { market: "200.00", fees: "-12.00" } },
          },
          {
            id: 5,
            start: "-120000.00",
            months: { 2: { moved: "-500.00", interest: "-310.25" }, 3: { moved: "780.00" } },
          },
          { id: 10, months: { 2: { interest: "148.20" } } },
        ],
      }),
      wealthYear("RUB", {
        year,
        started,
        start: "4500000.00",
        months: { 1: { exchanged: "60000.00" }, 3: { market: "-120000.40" } },
        accounts: [
          { id: null, months: { 1: { moved: "60000.00" } } },
          { id: 8, start: "4500000.00", months: { 3: { market: "-120000.40" } } },
        ],
      }),
    ],
  };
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
    account(8, "Dacha", "RUB", "tracking", "4500000.00", true),
    account(10, "Savings", "EUR", "tracking", "148.20"),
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
/** Name, amount and average of each row of a list of the year or of the month. */
const listed = (
  kind: "income" | "costs" | "repayments",
  currency: string,
  period: "year" | "month" = "year",
) => {
  const lists = `.breakdown[data-period="${period}"] .sources[data-kind="${kind}"]`;
  const found = [...document.querySelectorAll(lists)].find(
    (t) => t.querySelector("thead th")?.textContent === currency,
  )!;
  return [...found.querySelectorAll("tbody tr")].map((row) => {
    const [name, bar, amount, average] = [...row.children];
    const width = (bar!.querySelector("span") as HTMLElement | null)?.style.width ?? "none";
    return [name!.textContent, width, amount!.textContent, average!.textContent].join(" | ");
  });
};
const monthHeading = () => document.querySelector(".part h2")!.textContent;
/** The change with its start and end, and each reason, of a currency in a section. */
const why = (section: string, currency: string) => {
  const region = screen.getByRole("region", { name: section });
  const found = region.querySelector(`.why[data-currency="${currency}"]`);
  if (!found) return null;
  const reasons = [...found.querySelectorAll(".reasons tr")].map(
    (row) => `${row.querySelector("th")!.textContent}: ${row.querySelector(".money")!.textContent}`,
  );
  const sum = [...found.querySelectorAll(".sum .money")].map((money) => money.textContent);
  return [sum.join(" "), ...reasons];
};
/** The cells of a row of the table by account in a section. */
const accountRow = (section: string, name: string) => {
  const rows = screen.getByRole("region", { name: section }).querySelectorAll(".investments tr");
  const found = [...rows].find((row) => row.querySelector("th")?.textContent === name);
  return found && [...found.querySelectorAll("td")].map((cell) => cell.textContent).join(" | ");
};
/** The lines of the cash flow of the month. */
const flow = (currency: string) =>
  [...document.querySelectorAll(`.flow[data-currency="${currency}"] > div`)].map(
    (line) => `${line.querySelector("dt")!.textContent}: ${line.querySelector("dd")!.textContent}`,
  );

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
    await user.click(part("Available now").getByRole("link", { name: /Main/ }));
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
  const titled = [...document.querySelectorAll(".now h2")].map((h) => h.textContent);
  expect(titled).toEqual(["Available now", "Assets now", "Debts now", "Wealth now"]);
  const funds = part("Available now");
  expect(document.querySelector(".now .sums")!.textContent).toBe("€12,050.00₽107,000");
  const names = (region: ReturnType<typeof part>) =>
    region.getAllByRole("link").map((link) => link.firstChild!.textContent);
  // An archived account counts while it has money.
  expect(names(funds)).toEqual(["Main", "Old bank", "Карта"]);
  // A debt that is paid off is in neither part.
  expect(names(part("Debts now"))).toEqual(["Mortgage"]);
  expect(part("Debts now").getByText("-€120,000.00", { selector: ".sums .money" })).toBeTruthy();
  expect(names(part("Assets now"))).toEqual(["House", "Savings", "Dacha"]);
  const sums = part("Assets now").getAllByText(/./, { selector: ".sums .money" });
  expect(sums.map((sum) => sum.textContent)).toEqual(["€215,000.00", "₽4,500,000"]);
  expect(funds.getByRole("link", { name: /Карта/ }).getAttribute("href")).toBe("/accounts/2");
  const wealth = screen.getByRole("region", { name: "Wealth now" });
  expect([...wealth.querySelectorAll(".money")].map((money) => money.textContent)).toEqual([
    "€107,050.00",
    "₽4,607,000",
    "-€80.00",
    "₽0",
    "+€1,920.00",
    "+₽59,799",
  ]);
});

describe("month by month", () => {
  test("one line per currency, costs as money that went out, and whole rubles", async () => {
    open("/", server);
    await heading();
    expect(titles()).toEqual(["Month", "Income", "Costs", "Left", "Transfers", "Available"]);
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
      "Left",
      "Transfers",
      "Available",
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
    expect(part("Repayments in 2026").getByRole("row", { name: /^Total/ }).textContent).toBe(
      "Total€980.00€122.50",
    );
    // The chosen month, largest first.
    await user.click(screen.getByRole("button", { name: "Feb" }));
    expect(listed("repayments", "EUR", "month")).toEqual([
      "Car credit | 100% | €200.00 | €25.00",
      "Mortgage | none | · | €97.50",
    ]);

    // A year without repayments has neither.
    await user.click(screen.getByRole("link", { name: "Previous year" }));
    await waitFor(() => expect(titles()).not.toContain("Repayments"));
    expect(screen.queryByRole("region", { name: /^Repayments/ })).toBeNull();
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
      "Left",
      "Transfers",
      "Opened",
      "Available",
    ]);
    expect(row("December")).toEqual(["·", "·", "·", "·", "€12,000.00", "€12,000.00"]);
  });
});

describe("graphs of the year", () => {
  const strip = (kind: string, currency: string) =>
    document.querySelector(`.strip[data-kind="${kind}"][data-currency="${currency}"]`)!;
  const points = (kind: string, currency: string) =>
    strip(kind, currency)
      .querySelector("polyline")!
      .getAttribute("points")!
      .split(" ")
      .filter(Boolean);
  const read = (kind: string, currency: string) =>
    [...strip(kind, currency).querySelectorAll(".readout .money")].map((m) => m.textContent);
  const scale = (kind: string, currency: string) =>
    [...strip(kind, currency).querySelectorAll(".scale span")].map((s) => s.textContent);

  test("three graphs per currency end with the current month and share the marker", async () => {
    open("/", server);
    await heading();
    const graphs = [...document.querySelectorAll(".graph h2")].map((h) => h.textContent);
    expect(graphs).toEqual(["Wealth", "Balance", "Available"]);
    for (const kind of ["wealth", "balance", "funds"]) {
      expect(points(kind, "EUR")).toHaveLength(8);
      expect(points(kind, "RUB")).toHaveLength(8);
    }
    // At first the marker is on the month that is shown.
    const marked = () => [...document.querySelectorAll(".marked")].map((m) => m.textContent);
    expect(marked()).toEqual(["August", "August", "August"]);
    expect(read("funds", "EUR")).toEqual(["€2,670.00", "€0.00 in the month"]);
    // The keyboard moves the marker in all graphs.
    const slider = screen.getByRole("slider", { name: "Month in the graphs" });
    fireEvent.change(slider, { target: { value: "0" } });
    expect(marked()).toEqual(["January", "January", "January"]);
    expect(slider.getAttribute("aria-valuetext")).toBe(
      "January: wealth €98,250.00, wealth ₽4,560,000, income €3,000.00, costs -€750.00, " +
        "left €2,250.00, available €3,250.00, income ₽0, costs ₽0, left ₽0, available ₽60,000",
    );
    expect(read("wealth", "RUB")).toEqual(["₽4,560,000", "+₽60,000 in the month"]);
    expect(read("balance", "EUR")).toEqual([
      "Income €3,000.00",
      "Costs -€750.00",
      "Left €2,250.00",
    ]);
    // A month that has not started cannot be marked.
    fireEvent.change(slider, { target: { value: "11" } });
    expect(marked()[0]).toBe("August");
    fireEvent.blur(slider);
    await user.click(screen.getByRole("button", { name: "Feb" }));
    await waitFor(() => expect(marked()[0]).toBe("February"));
  });

  test("repayments are below the costs, and what is left can be below zero", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [
        currencyYear("EUR", {
          year,
          started: 8,
          months: { 1: { income: "100.00", costs: "200.00", repayments: "100.00" } },
        }),
      ],
    });
    open("/", server);
    await heading();
    expect(scale("balance", "EUR")).toEqual(["200", "0", "-200", "-400"]);
    const bars = [...strip("balance", "EUR").querySelectorAll<HTMLElement>(".column")].map(
      (bar) =>
        `${bar.dataset.kind} ${parseFloat(bar.style.top).toFixed(1)} ${parseFloat(bar.style.height).toFixed(1)}`,
    );
    expect(bars).toEqual(["income 16.7 16.7", "costs 33.3 33.3", "repayments 66.7 16.7"]);
    expect(strip("balance", "EUR").querySelector(".zero")).toBeTruthy();
    expect(read("balance", "EUR")).toContain("Repaid €0.00");
  });

  test("available money is drawn from zero, wealth need not be", async () => {
    open("/", server);
    await heading();
    expect(scale("funds", "EUR").at(-1)).toBe("0");
    expect(scale("wealth", "EUR").at(-1)).not.toBe("0");
    expect(strip("wealth", "EUR").querySelector("polygon")).toBeNull();
    expect(strip("funds", "EUR").querySelector("polygon")).toBeTruthy();
  });

  test("shows a year with one month as a point", async () => {
    vi.setSystemTime(new Date(2026, 0, 10));
    const opened = { 1: { opened: "500.00" } };
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [currencyYear("EUR", { year, started: 1, months: opened })],
      wealth: [
        wealthYear("EUR", { year, started: 1, months: opened, accounts: [{ id: null, months: opened }] }),
      ],
    });
    open("/", server);
    await heading();
    expect(points("wealth", "EUR")).toHaveLength(1);
    expect(strip("wealth", "EUR").querySelector(".dot")).toBeTruthy();
    expect(monthHeading()).toBe("January, so far");
    // Opened accounts have a column of their own when there are some.
    expect(accountRow("Why wealth changed in 2026", "Available money")).toBe(
      "€0.00 | · | · | · | · | · | €500.00 | €500.00",
    );
  });

  test("scales with round numbers around all values", () => {
    expect(ticksOf([0, 11657, 12914])).toEqual([15000, 10000, 5000, 0]);
    expect(ticksOf([101200, 104900])).toEqual([106000, 104000, 102000, 100000]);
    expect(ticksOf([100, -200])).toEqual([100, 0, -100, -200]);
    for (const values of [[0, 0], [500], [-50], [0, 0.03]]) {
      const ticks = ticksOf(values);
      expect(ticks.length).toBeGreaterThan(1);
      expect(ticks[0]!).toBeGreaterThanOrEqual(Math.max(...values));
      expect(ticks.at(-1)!).toBeLessThanOrEqual(Math.min(...values));
    }
  });
});

describe("why wealth changed", () => {
  const YEAR = "Why wealth changed in 2026";

  test("in the year, with only the reasons that have an amount", async () => {
    open("/", server);
    await heading();
    expect(why(YEAR, "EUR")).toEqual([
      "+€1,975.95 €96,000.00 €97,975.95",
      "Income less costs: +€1,950.00",
      "Interest and dividends: +€148.20",
      "Interest on debts: -€310.25",
      "Fees: -€12.00",
      "Market changes: +€200.00",
    ]);
    expect(why(YEAR, "RUB")).toEqual([
      "-₽60,000 ₽4,500,000 ₽4,440,000",
      "Market changes: -₽120,000",
      "Exchanged: +₽60,000",
    ]);
    // The largest amount has the longest bar, and losses go to the other side.
    const bars = document.querySelectorAll<HTMLElement>('.why[data-currency="RUB"] .both span');
    expect([...bars].slice(0, 2).map((bar) => bar.style.width)).toEqual(["50%", "25%"]);
    expect("below" in bars[0]!.dataset).toBe(true);
    expect("below" in bars[1]!.dataset).toBe(false);
  });

  test("by account, with links, and an archived account marked", async () => {
    open("/", server);
    await heading();
    const region = screen.getByRole("region", { name: YEAR });
    expect([...region.querySelectorAll("thead th")].map((th) => th.textContent)).toEqual([
      "Account",
      "Start",
      "In/out",
      "Interest",
      "Dividends",
      "Fees",
      "Market change",
      "End",
    ]);
    expect(accountRow(YEAR, "Available money")).toBe(
      "€1,000.00 | €1,670.00 | · | · | · | · | €2,670.00",
    );
    expect(accountRow(YEAR, "Mortgage")).toBe(
      "-€120,000.00 | €280.00 | -€310.25 | · | · | · | -€120,030.25",
    );
    expect(accountRow(YEAR, "Total EUR")).toBe(
      "€96,000.00 | €1,950.00 | -€162.05 | · | -€12.00 | €200.00 | €97,975.95",
    );
    expect(accountRow(YEAR, "Dacha (archived)")).toBe(
      "₽4,500,000 | · | · | · | · | -₽120,000 | ₽4,380,000",
    );
    const link = region.querySelector('a[href="/accounts/7"]');
    expect(link!.textContent).toBe("House");
  });

  test("by account is open at first only on a wide screen", async () => {
    const tables = () => [...document.querySelectorAll<HTMLDetailsElement>(".by-account")];
    const page = open("/", server);
    await heading();
    expect(tables().map((table) => table.open)).toEqual([false, false]);
    page.unmount();
    wideScreen();
    open("/", server);
    await heading();
    expect(tables().map((table) => table.open)).toEqual([true, false]);
  });

  test("a year with only tracking accounts has no cash flow", async () => {
    server.dashboard = (year) => ({ ...board(year), currencies: [] });
    open("/", server);
    await heading();
    expect(why(YEAR, "EUR")![0]).toBe("+€1,975.95 €96,000.00 €97,975.95");
    expect([...document.querySelectorAll(".graph h2")].map((h) => h.textContent)).toEqual([
      "Wealth",
    ]);
    expect(document.querySelector(".year-table")).toBeNull();
    expect(document.querySelector(".breakdown")).toBeNull();
    expect(screen.queryByRole("region", { name: /^Cash flow/ })).toBeNull();
  });

  test("a year without tracking accounts has one row", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      wealth: [wealthYear("EUR", {
          year,
          started: 8,
          start: "50.00",
          accounts: [{ id: null, start: "50.00" }],
        })],
    });
    open("/", server);
    await heading();
    const region = screen.getByRole("region", { name: YEAR });
    const names = [...region.querySelectorAll(".investments tbody th")].map((th) => th.textContent);
    expect(names).toEqual(["Available money", "Total EUR"]);
  });

  test("a year without anything", async () => {
    server.dashboard = (year) => ({ ...board(year), currencies: [], wealth: [] });
    open("/", server);
    await heading();
    expect(screen.getByText("Nothing was recorded in 2026.")).toBeTruthy();
    expect(document.querySelector(".graph")).toBeNull();
    expect(screen.queryByRole("group", { name: "Month" })).toBeNull();
  });
});

describe("one month", () => {
  test("the current month at first, and the last one of an earlier year", async () => {
    const page = open("/", server);
    await heading();
    expect(monthHeading()).toBe("August, so far");
    expect(page.address()).toBe("/");
    await user.click(screen.getByRole("link", { name: "Previous year" }));
    await waitFor(() => expect(monthHeading()).toBe("December"));
    expect(page.address()).toBe("/?year=2025");
  });

  test("a value stated ahead does not move the first month", async () => {
    server.dashboard = (year) => ({
      ...board(year),
      wealth: [
        wealthYear("EUR", {
          year,
          started: 10,
          months: { 10: { market: "5.00" } },
          accounts: [{ id: 7, start: "10.00", months: { 10: { market: "5.00" } } }],
        }),
      ],
      currencies: [],
    });
    open("/", server);
    await heading();
    expect(monthHeading()).toBe("August, so far");
    await user.click(screen.getByRole("button", { name: "Oct" }));
    await waitFor(() => expect(monthHeading()).toBe("October"));
  });

  test("a month in the address that has not started shows the first choice", async () => {
    open("/?year=2026&detail=11", server);
    await heading();
    expect(monthHeading()).toBe("August, so far");
  });

  test("wealth, accounts and cash flow of a month with savings", async () => {
    open("/?year=2026&detail=02", server);
    await heading();
    const section = "Why wealth changed in February";
    expect(why(section, "EUR")).toEqual([
      "-€462.05 €98,250.00 €97,787.95",
      "Income less costs: -€300.00",
      "Interest and dividends: +€148.20",
      "Interest on debts: -€310.25",
    ]);
    expect(accountRow(section, "Savings")).toBe(
      "€0.00 | · | €148.20 | · | · | · | €148.20",
    );
    // The year stays the same whatever month is chosen.
    expect(why("Why wealth changed in 2026", "EUR")![0]).toContain("+€1,975.95");
  });

  test("borrowed money, an exchange and interest within repayments", async () => {
    server.accounts.push(account(11, "Family loan", "RUB", "tracking", "-100000.00"));
    server.dashboard = (year) => ({
      ...board(year),
      currencies: [
        currencyYear("EUR", {
          year,
          started: 8,
          months: {
            2: {
              income: "3000.00",
              costs: "1900.00",
              repayments: "1000.00",
              repaidInterest: "300.00",
              transfers: "8500.00",
              opened: "50.00",
              moves: [
                { kind: "borrowed", accountId: 11, amount: "10000.00" },
                { kind: "to", accountId: 10, amount: "-550.00" },
                { kind: "exchanged", accountId: null, amount: "-950.00" },
              ],
            },
          },
        }),
        currencyYear("RUB", {
          year,
          started: 8,
          months: {
            2: {
              transfers: "100000.00",
              moves: [{ kind: "borrowed", accountId: 11, amount: "100000.00" }],
            },
            3: {
              transfers: "-49000.00",
              moves: [
                { kind: "paidBack", accountId: 11, amount: "-50000.00" },
                { kind: "from", accountId: 8, amount: "2000.00" },
                { kind: "onItsWay", accountId: null, amount: "-1000.00" },
              ],
            },
          },
        }),
      ],
    });
    open("/?year=2026&detail=02", server);
    await heading();
    expect(flow("EUR")).toEqual([
      "Income: €3,000.00",
      "Costs: -€1,900.00",
      "Repayments€300.00 interest, €700.00 paid off: -€1,000.00",
      "Left: €100.00",
      "Borrowed: Family loan: €10,000.00",
      "To Savings: -€550.00",
      "Exchanged: -€950.00",
      "Opened accounts: €50.00",
      "Available changed by: +€8,650.00",
    ]);
    expect(flow("RUB")).toEqual([
      "Income: ₽0",
      "Costs: ₽0",
      "Left: ₽0",
      "Borrowed: Family loan: ₽100,000",
      "Available changed by: +₽100,000",
    ]);
    // Only a loan in the same currency leaves the wealth as it is.
    const notes = screen.getAllByText(/is not in this change/);
    expect(notes.map((note) => note.textContent)).toEqual([
      "₽100,000 borrowed from Family loan is not in this change: available money and debts both " +
        "grew by it.",
    ]);
    expect(notes[0]!.closest(".why")!.getAttribute("data-currency")).toBe("RUB");

    await user.click(screen.getByRole("button", { name: "Mar" }));
    await waitFor(() =>
      expect(flow("RUB").slice(3)).toEqual([
        "Paid back: Family loan: -₽50,000",
        "From Dacha: ₽2,000",
        "On its way between accounts: -₽1,000",
        "Available changed by: -₽49,000",
      ]),
    );
    expect(screen.queryByText(/is not in this change/)).toBeNull();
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

  test("a month chosen in the table", async () => {
    const page = open("/", server);
    await heading();
    await user.click(within(table()).getByRole("button", { name: "February" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=02"));
    // The month is below, so the page goes to its heading. The year stays.
    expect(document.activeElement!.textContent).toBe("February");
    expect(listed("costs", "EUR")[0]).toBe("Food | 100% | €1,100.00 | €137.50");
    expect(listed("costs", "EUR", "month")).toEqual([
      "Food | 100% | €300.00 | €137.50",
      // Those with amounts only in other months stay at the end.
      "Household | none | · | -€6.25",
    ]);
    expect(listed("income", "EUR", "month")[0]).toBe("Salary | none | · | €375.00");
    const head = document.querySelector('[data-period="month"] .sources[data-kind="costs"] thead');
    expect(head!.textContent).toContain("February");
    // Marked in the table and in the graphs.
    expect(document.querySelector(".year-table tr[aria-current]")!.textContent).toContain(
      "February",
    );
    expect(screen.getAllByText("February", { selector: ".marked" })).toHaveLength(3);
  });

  test("a month chosen in the list of months", async () => {
    const page = open("/?year=2026", server);
    await heading();
    await user.click(screen.getByRole("button", { name: "Mar" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=03"));
    // The buttons are above the month, so nothing scrolls away from them.
    expect(document.activeElement!.textContent).toBe("Mar");
    expect(listed("costs", "EUR", "month")[0]).toBe("Food | none | · | €137.50");
    expect(listed("costs", "RUB", "month")).toEqual(["Food | 100% | ₽101 | ₽25"]);
    // January is a month like the others.
    await user.click(screen.getByRole("button", { name: "Jan" }));
    await waitFor(() => expect(page.address()).toBe("/?year=2026&detail=01"));
    expect(listed("costs", "EUR", "month")[0]).toBe("Food | 100% | €800.00 | €137.50");
    expect(screen.getByRole("button", { name: "Jan", pressed: true })).toBeTruthy();
  });
});
