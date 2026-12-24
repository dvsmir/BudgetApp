import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { Currency, PayHistory, Trends, TrendsTotals, WealthHistory } from "../api";
import { category, FakeServer, open } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 7, 15, 12) });
  server = new FakeServer();
  server.categories = [category(3, "income", "Salary"), category(4, "income", "Lessons")];
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const cents = (amount: string) => Math.round(Number(amount) * 100);
const text = (cents: number) => (cents / 100).toFixed(2);

const REASONS = [
  "incomeLessCosts",
  "gains",
  "debtInterest",
  "fees",
  "market",
  "exchanged",
  "onItsWay",
] as const;
type Year = Partial<Record<(typeof REASONS)[number] | "opened", string>>;

/** The wealth of a currency until August 2026. Growth, start and end follow from the reasons. */
function wealthOf(
  currency: Currency,
  first: number,
  years: Year[],
  month: (month: string) => { funds: string; assets?: string; debts?: string },
): WealthHistory {
  let end = 0;
  const count = (2026 - first) * 12 + 8;
  return {
    currency,
    months: Array.from({ length: count }, (_, index) => {
      const at = `${first + Math.floor(index / 12)}-${String((index % 12) + 1).padStart(2, "0")}`;
      const { funds, assets = "0.00", debts = "0.00" } = month(at);
      const wealth = text(cents(funds) + cents(assets) + cents(debts));
      return { month: at, funds, assets, debts, wealth };
    }),
    years: years.map((given, index) => {
      const reasons = Object.fromEntries(REASONS.map((r) => [r, given[r] ?? "0.00"]));
      const growth = REASONS.reduce((sum, r) => sum + cents(given[r] ?? "0.00"), 0);
      const start = end;
      end = start + growth + cents(given.opened ?? "0.00");
      return {
        year: first + index,
        start: text(start),
        growth: text(growth),
        opened: given.opened ?? "0.00",
        end: text(end),
        ...(reasons as Record<(typeof REASONS)[number], string>),
      };
    }),
  };
}

const NOTHING = {
  hasDetails: false,
  pay: "0.00",
  allowance: "0.00",
  gross: "0.00",
  tax: "0.00",
  pension: "0.00",
  commission: "0.00",
  other: "0.00",
  net: "0.00",
  withoutDetails: "0.00",
  deducted: "0.00",
  arrived: "0.00",
  taxShare: null,
  deductedShare: null,
};

/** A year without any payslip, one with all, and one with half of them. */
const SALARY: PayHistory = {
  categoryId: 3,
  currency: "EUR",
  years: [
    { ...NOTHING, year: 2023, withoutDetails: "38000.00", arrived: "38000.00" },
    {
      ...NOTHING,
      year: 2024,
      hasDetails: true,
      pay: "60000.00",
      gross: "60000.00",
      tax: "18000.00",
      pension: "3000.00",
      net: "39000.00",
      deducted: "21000.00",
      arrived: "39000.00",
      taxShare: "30.0",
      deductedShare: "35.0",
    },
    {
      ...NOTHING,
      year: 2025,
      hasDetails: true,
      pay: "30000.00",
      gross: "30000.00",
      tax: "9000.00",
      pension: "1500.00",
      net: "19500.00",
      withoutDetails: "19500.00",
      deducted: "10500.00",
      arrived: "39000.00",
      taxShare: "30.0",
      deductedShare: "35.0",
    },
    { ...NOTHING, year: 2026 },
  ],
};

const EUR: TrendsTotals = {
  currency: "EUR",
  earned: "495000.00",
  taxed: "68000.00",
  otherDeducted: "16000.00",
  spent: "330000.00",
  left: "81000.00",
  incomplete: false,
  saved: "15400.00",
  withoutRates: [],
};
const RUB: TrendsTotals = {
  currency: "RUB",
  earned: "420000.00",
  spent: "466000.00",
  left: "-46000.00",
  incomplete: false,
  withoutRates: [],
};

/** EUR since 2023 and RUB since 2025, seen in August 2026. */
function household(given: { eur?: Partial<TrendsTotals>; pay?: PayHistory[] } = {}): Trends {
  return {
    firstYear: 2023,
    lastYear: 2026,
    totals: [{ ...EUR, ...given.eur }, RUB],
    wealth: [
      wealthOf(
        "EUR",
        2023,
        [
          { opened: "95000.00", incomeLessCosts: "4000.00" },
          { incomeLessCosts: "9000.00", debtInterest: "-3900.00", market: "5200.00" },
          { incomeLessCosts: "-1000.00", debtInterest: "-3600.00", exchanged: "-950.00" },
          { incomeLessCosts: "6000.00", debtInterest: "-3200.00", gains: "400.00" },
        ],
        (month) =>
          month === "2024-03"
            ? { funds: "12000.00", assets: "215000.00", debts: "-120000.00" }
            : month === "2024-04"
              ? { funds: "-200.00", assets: "215000.00", debts: "-119500.00" }
              : { funds: "14000.00", assets: "216000.00", debts: "-119000.00" },
      ),
      wealthOf(
        "RUB",
        2025,
        [{ exchanged: "90000.00" }, { incomeLessCosts: "-46000.40" }],
        () => ({ funds: "43999.60" }),
      ),
    ],
    pay: given.pay ?? [SALARY],
  };
}

async function show(trends: Trends) {
  server.trends = () => trends;
  const page = open("/trends", server);
  await screen.findByRole("heading", { level: 1, name: "Trends" });
  return page;
}

const region = (name: string) => screen.getByRole("region", { name });
const slider = (name: string) => screen.getByRole("slider", { name });
/** What is written above the graph of a currency, of a kind or below a title. */
const readouts = (of: Element) =>
  [...of.querySelectorAll(".readout")].map((readout) =>
    [...readout.children].map((child) => child.textContent!.trim()).join(" | "),
  );
/** Rows of a table such as `Growth: +€4,000.00 +€10,300.00`. */
const rows = (name: string) =>
  within(screen.getByRole("table", { name }))
    .getAllByRole("row")
    .slice(1)
    .map((row) => {
      const cells = within(row).getAllByRole("cell").map((cell) => cell.textContent);
      return `${within(row).getByRole("rowheader").textContent}: ${cells.join(" ")}`;
    });
const percent = (element: Element, side: "left" | "top" | "height") =>
  Number.parseFloat((element as HTMLElement).style[side]);

describe("the page", () => {
  test("has its sections in order, for all years without a choice", async () => {
    await show(household());
    const titles = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(titles).toEqual(["Totals", "Wealth over time", "Growth by year", "Pay by year"]);
    expect(server.read).toContain("/trends?month=2026-08");
    expect(document.querySelector("main")!.textContent).not.toContain("USD");
    expect(screen.queryByText(/More years will appear/)).toBeNull();
  });

  test("leads to the first account while there is none", async () => {
    server.accounts = [];
    await show({ firstYear: 2026, lastYear: 2026, totals: [], wealth: [], pay: [] });
    const link = screen.getByRole("link", { name: "adding an account" });
    expect(link.getAttribute("href")).toBe("/accounts/new");
    expect(screen.queryAllByRole("region")).toEqual([]);
  });

  test("says that more years will come while there is only one", async () => {
    const wealth = [
      wealthOf("EUR", 2026, [{ opened: "1000.00" }], () => ({ funds: "1000.00" })),
    ];
    const totals = [{ ...RUB, currency: "EUR" as const }];
    await show({ firstYear: 2026, lastYear: 2026, totals, wealth, pay: [] });
    expect(screen.getByText(/More years will appear beside it/)).toBeTruthy();
    // No reason has an amount, so only growth has a graph.
    const growth = region("Growth in EUR");
    expect([...growth.querySelectorAll("h4")].map((h) => h.textContent)).toEqual(["Growth"]);
    expect(rows("Growth in EUR")).toEqual([
      "Wealth at the start: €0.00",
      "Growth: €0.00",
      "Opened accounts: +€1,000.00",
      "Wealth at the end: €1,000.00",
    ]);
  });
});

describe("totals", () => {
  const numbers = (name: string) =>
    [...region(name).querySelectorAll("dl > div")].map((div) =>
      [...div.children].map((child) => child.textContent).join(" | "),
    );

  test("a household with the 30% ruling", async () => {
    await show(household());
    expect(numbers("Totals in EUR")).toEqual([
      "Earned | €495,000.00 | Before taxes and other deductions",
      "Taxed | €68,000.00 | And €16,000.00 of other deductions",
      "Spent | €330,000.00 | €81,000.00 left",
      "Saved by the 30% ruling | ≈ €15,400 | Estimated",
    ]);
    expect(within(region("Totals in EUR")).queryByText(/missing/)).toBeNull();
    // It is a single number, and nowhere else.
    expect(document.body.textContent!.match(/30%/g)).toHaveLength(1);
  });

  test("without payslips nothing is taxed", async () => {
    await show(household());
    expect(numbers("Totals in RUB")).toEqual([
      "Earned | ₽420,000 | As it arrived",
      "Spent | ₽466,000 | -₽46,000 left",
    ]);
  });

  test("without the ruling, the page does not mention it", async () => {
    await show(household({ eur: { saved: null, incomplete: true } }));
    expect(document.body.textContent).not.toContain("30%");
    expect(region("Totals in EUR").textContent).toContain(
      "Some payslips are missing, so earned and taxed are too low.",
    );
  });

  test("missing payslips and years without tax rates", async () => {
    await show(household({ eur: { incomplete: true, withoutRates: [2028] } }));
    const text = region("Totals in EUR").textContent;
    expect(text).toContain(
      "Some payslips are missing, so earned, taxed, and the saving are too low.",
    );
    expect(text).toContain("does not have 2028, because the app does not know the tax rates");
  });

  test("only years without tax rates", async () => {
    await show(household({ eur: { saved: null, withoutRates: [2028, 2029] } }));
    const text = region("Totals in EUR").textContent;
    expect(text).toContain("does not have 2028 and 2029");
    expect(text).not.toContain("≈");
  });
});

describe("wealth over time", () => {
  const graph = () => region("Wealth over time");
  const strip = (currency: string) => graph().querySelector(`[data-currency="${currency}"]`)!;
  const mark = (index: number) =>
    fireEvent.change(slider("Month in the graph"), { target: { value: String(index) } });

  test("shows the last month, and another one that is chosen", async () => {
    await show(household());
    expect(graph().querySelector(".marked")!.textContent).toBe("August 2026");
    expect(readouts(graph())).toEqual([
      "Wealth €111,000.00 | Available €14,000.00 | Assets €216,000.00 | Debts -€119,000.00",
      "Wealth ₽44,000 | Available ₽44,000",
    ]);
    // March 2024, before the first entry in rubles.
    mark(14);
    expect(graph().querySelector(".marked")!.textContent).toBe("March 2024");
    expect(readouts(graph())).toEqual([
      "Wealth €107,000.00 | Available €12,000.00 | Assets €215,000.00 | Debts -€120,000.00",
      "RUB starts in January 2025.",
    ]);
    expect(strip("RUB").querySelector(".dot")).toBeNull();
    expect(slider("Month in the graph").getAttribute("aria-valuetext")).toBe(
      "March 2024: wealth €107,000.00, available €12,000.00, assets €215,000.00, debts -€120,000.00",
    );
    fireEvent.blur(slider("Month in the graph"));
    expect(graph().querySelector(".marked")!.textContent).toBe("August 2026");
    // Months that have not started cannot be marked.
    mark(47);
    expect(graph().querySelector(".marked")!.textContent).toBe("August 2026");
  });

  test("areas are above and below zero, and the line is their sum", async () => {
    await show(household());
    const eur = strip("EUR");
    const points = (selector: string) =>
      eur
        .querySelector(selector)!
        .getAttribute("points")!
        .split(" ")
        .map((point) => point.split(",").map(Number) as [number, number]);
    const zero = percent(eur.querySelector(".zero")!, "top");
    const line = points("polyline");
    expect(line).toHaveLength(44);
    const [funds, assets, debts] = ["funds", "assets", "debts"].map((kind) =>
      points(`polygon[data-kind="${kind}"]`),
    ) as [[number, number][], [number, number][], [number, number][]];
    // Available money in April 2024 is below zero, next to the debts.
    const [march, april] = [14, 15];
    expect(funds[march]![1]).toBeLessThan(zero);
    expect(funds.at(-1 - april)![1]).toBeGreaterThan(zero);
    expect(debts[april]![1]).toBeCloseTo(funds.at(-1 - april)![1]);
    expect(assets.at(-1 - march)![1]).toBeCloseTo(funds[march]![1]);
    // The scale is even, so wealth is the assets lifted by the debts.
    const height = (y: number) => zero - y;
    expect(height(line[march]![1])).toBeCloseTo(
      height(assets[march]![1]) + height(debts.at(-1 - march)![1]),
    );
  });

  test("the same year is at the same place for every currency", async () => {
    await show(household());
    const years = (currency: string) =>
      [...strip(currency).querySelectorAll(".years span")].map(
        (span) => `${span.textContent} ${(span as HTMLElement).style.left}`,
      );
    expect(years("EUR")).toEqual(["2023 12.5%", "2024 37.5%", "2025 62.5%", "2026so far 87.5%"]);
    expect(years("RUB")).toEqual(years("EUR"));
    const first = strip("RUB").querySelector("polyline")!.getAttribute("points")!.split(",")[0];
    expect(Number(first)).toBeCloseTo((24.5 / 48) * 100);
  });
});

describe("growth by year", () => {
  const strips = () => [...region("Growth in EUR").querySelectorAll(".strip")];

  test("growth and each reason have a graph, with the last year marked", async () => {
    await show(household());
    const titles = [...region("Growth in EUR").querySelectorAll("h4")].map((h) => h.textContent);
    // There were no fees, and nothing was on its way.
    expect(titles).toEqual([
      "Growth",
      "Income less costs",
      "Interest and dividends",
      "Interest on debts",
      "Market changes",
      "Exchanged",
    ]);
    expect(readouts(region("Growth in EUR"))).toEqual([
      "+€3,200.00",
      "+€6,000.00",
      "+€400.00",
      "-€3,200.00",
      "€0.00",
      "€0.00",
    ]);
  });

  test("bars go up and down from zero, each graph with its own scale", async () => {
    await show(household());
    const bars = (index: number) =>
      [...strips()[index]!.querySelectorAll(".column")].map((bar) => ({
        kind: bar.getAttribute("data-kind"),
        height: percent(bar, "height"),
        top: percent(bar, "top"),
      }));
    const growth = bars(0);
    expect(growth.map(({ kind }) => kind)).toEqual(["above", "above", "below", "above"]);
    const zero = percent(strips()[0]!.querySelector(".zero")!, "top");
    expect(growth[2]!.top).toBeCloseTo(zero);
    expect(growth[1]!.top + growth[1]!.height).toBeCloseTo(zero);
    // Interest on the mortgage becomes less.
    const [one, two, three] = bars(3).map(({ height }) => height) as [number, number, number];
    expect(bars(3).map(({ kind }) => kind)).toEqual(["below", "below", "below"]);
    expect(one).toBeGreaterThan(two);
    expect(two).toBeGreaterThan(three);
  });

  test("a year is marked in all graphs of the section", async () => {
    await show(household());
    // Pointing at the second of four years in the graph of interest on debts.
    const plot = strips()[3]!.querySelector(".plot")!;
    const box = { left: 100, top: 0, width: 400, height: 90, right: 500, bottom: 90 };
    for (const element of [plot, plot.parentElement!]) {
      element.getBoundingClientRect = () => box as DOMRect;
    }
    fireEvent.pointerMove(plot, { clientX: 250, clientY: 40 });
    expect(readouts(region("Growth in EUR"))).toEqual([
      "+€10,300.00",
      "+€9,000.00",
      "€0.00",
      "-€3,900.00",
      "+€5,200.00",
      "€0.00",
    ]);
    expect(region("Growth in EUR").querySelectorAll(".year")).toHaveLength(6);
    // Rubles started later.
    expect(readouts(region("Growth in RUB"))[0]).toBe("Not in 2024");
    fireEvent.pointerLeave(plot.closest(".plots")!);
    expect(readouts(region("Growth in EUR"))[0]).toBe("+€3,200.00");

    const range = slider("Year in the graphs of growth in EUR");
    fireEvent.change(range, { target: { value: "2025" } });
    expect(range.getAttribute("aria-valuetext")).toBe(
      "2025: growth -€5,550.00, income less costs -€1,000.00, interest and dividends €0.00, " +
        "interest on debts -€3,600.00, market changes €0.00, exchanged -€950.00",
    );
    expect(readouts(region("Growth in RUB"))[0]).toBe("+₽90,000");
    fireEvent.blur(range);
    expect(range.getAttribute("aria-valuetext")).toMatch(/^2026, so far: growth/);
  });

  test("the table adds up, and its years lead to the dashboard", async () => {
    const { address } = await show(household());
    expect(rows("Growth in EUR")).toEqual([
      "Wealth at the start: €0.00 €99,000.00 €109,300.00 €103,750.00",
      "Income less costs: +€4,000.00 +€9,000.00 -€1,000.00 +€6,000.00",
      "Interest and dividends: · · · +€400.00",
      "Interest on debts: · -€3,900.00 -€3,600.00 -€3,200.00",
      "Market changes: · +€5,200.00 · ·",
      "Exchanged: · · -€950.00 ·",
      "Growth: +€4,000.00 +€10,300.00 -€5,550.00 +€3,200.00",
      "Opened accounts: +€95,000.00 · · ·",
      "Wealth at the end: €99,000.00 €109,300.00 €103,750.00 €106,950.00",
    ]);
    // Rubles have no opened account, so neither a row nor a text about it.
    expect(rows("Growth in RUB")).toEqual([
      "Wealth at the start: ₽0 ₽90,000",
      "Income less costs: · -₽46,000",
      "Exchanged: +₽90,000 ·",
      "Growth: +₽90,000 -₽46,000",
      "Wealth at the end: ₽90,000 ₽44,000",
    ]);
    expect(region("Growth in RUB").textContent).not.toContain("Opened");
    const head = within(screen.getByRole("table", { name: "Growth in EUR" }));
    const years = head.getAllByRole("columnheader").map((th) => th.textContent);
    expect(years).toEqual(["What", "2023", "2024", "2025", "2026so far"]);
    await user.click(head.getByRole("link", { name: "2025" }));
    await waitFor(() => expect(address()).toBe("/?year=2025"));
  });
});

describe("pay by year", () => {
  const NAME = "Salary, EUR";
  const source = () => region(`Pay: ${NAME}`);
  const mark = (year: number) =>
    fireEvent.change(slider(`Year in the graph of ${NAME}`), { target: { value: String(year) } });

  test("a whole year, half of the payslips, none, and nothing yet", async () => {
    await show(household());
    expect(readouts(source())).toEqual(["Nothing in 2026"]);
    mark(2024);
    expect(readouts(source())).toEqual([
      "Gross €60,000.00 | 35.0% deducted | Net €39,000.00 | Taxes €18,000.00 | Pension €3,000.00",
    ]);
    mark(2025);
    expect(readouts(source())).toEqual([
      "Gross €30,000.00 | 35.0% deducted | Net €19,500.00 | Taxes €9,000.00 | Pension €1,500.00 | Without payslip €19,500.00",
    ]);
    mark(2023);
    expect(readouts(source())).toEqual(["Without payslip €38,000.00"]);
    expect(source().textContent).toContain(
      "Gross pay is not complete in 2023 and 2025, because payslips are missing.",
    );
  });

  test("the parts of a bar are on each other", async () => {
    await show(household());
    const bars = [...source().querySelectorAll(".column")].map((bar) => ({
      kind: bar.getAttribute("data-kind"),
      left: percent(bar, "left"),
      top: percent(bar, "top"),
      height: percent(bar, "height"),
    }));
    expect(bars.map(({ kind }) => kind)).toEqual([
      "without",
      "net",
      "tax",
      "pension",
      "net",
      "tax",
      "pension",
      "without",
    ]);
    const of2024 = bars.slice(1, 4);
    expect(of2024.map(({ left }) => left)).toEqual([37.5, 37.5, 37.5]);
    const height = of2024.reduce((sum, { height }) => sum + height, 0);
    // 60000.00 on a scale to 60000.00, with net at the bottom.
    expect(height).toBeCloseTo(100);
    expect(of2024[0]!.top + of2024[0]!.height).toBeCloseTo(100);
    expect(of2024[1]!.top + of2024[1]!.height).toBeCloseTo(of2024[0]!.top);
  });

  test("the table has the same amounts and leads to the Deductions page", async () => {
    const { address } = await show(household());
    expect(rows(`Pay: ${NAME}`)).toEqual([
      "Gross: · €60,000.00 €30,000.00 ·",
      "Taxes: · -€18,000.00 -€9,000.00 ·",
      "Pension: · -€3,000.00 -€1,500.00 ·",
      "Net: · €39,000.00 €19,500.00 ·",
      "Without payslip: €38,000.00 · €19,500.00 ·",
      "Arrived: €38,000.00 €39,000.00 €39,000.00 ·",
      "Taxes, share of gross: · 30.0% 30.0% ·",
      "Deducted, share of gross: · 35.0% 35.0% ·",
    ]);
    const table = within(screen.getByRole("table", { name: `Pay: ${NAME}` }));
    await user.click(table.getByRole("link", { name: "2024" }));
    await waitFor(() => expect(address()).toBe("/deductions?year=2024"));
  });

  test("taxes that were given back are only in the table", async () => {
    const back = {
      ...NOTHING,
      year: 2026,
      hasDetails: true,
      gross: "1000.00",
      tax: "-300.00",
      net: "1300.00",
      deducted: "-300.00",
      arrived: "1300.00",
      taxShare: "-30.0",
      deductedShare: "-30.0",
    };
    await show(household({ pay: [{ ...SALARY, years: [back] }] }));
    const kinds = [...source().querySelectorAll(".column")].map((b) => b.getAttribute("data-kind"));
    expect(kinds).toEqual(["net"]);
    expect(rows(`Pay: ${NAME}`)).toContain("Taxes: €300.00");
  });

  test("no pay details lead to the Deductions page", async () => {
    await show(household({ pay: [] }));
    const section = within(region("Pay by year"));
    expect(section.getByText(/No payment is known to have deductions/)).toBeTruthy();
    expect(section.getByRole("link", { name: "Deductions" }).getAttribute("href")).toBe(
      "/deductions",
    );
  });
});
