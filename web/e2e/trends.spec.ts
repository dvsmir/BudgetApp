import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

// The later tests use the data of the first one.
test.describe.configure({ mode: "serial" });
test.beforeAll(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

const YEARS = [2022, 2023, 2024, 2025, 2026];
/** Taxes of each month in cents: 18609.46 in twelve months of 2024, 8896.95 in six of 2023. */
const TAXES = {
  2024: [...Array(10).fill(155075), 155096, 155100],
  2023: [...Array(5).fill(148280), 148295],
};
const text = (cents: number) => (cents / 100).toFixed(2);

/** A made-up household since 2022. All amounts in the tests are calculated by hand from these. */
async function setUp(page: Page) {
  const account = async (name: string, currency: string, type: string, opening: string, date: string) =>
    (
      await post(page, "/accounts", {
        name,
        currency,
        type,
        openingBalance: opening,
        openingDate: date,
      })
    ).id as number;
  const bank = await account("Bank", "EUR", "onBudget", "10000.00", "2022-01-01");
  const house = await account("House", "EUR", "tracking", "200000.00", "2022-01-01");
  const mortgage = await account("Mortgage", "EUR", "tracking", "-150000.00", "2022-01-01");
  const rubles = await account("Rubles", "RUB", "onBudget", "50000.00", "2024-01-01");
  const category = async (type: string, name: string) =>
    (await post(page, "/categories", { type, name })).id as number;
  const salary = await category("income", "Salary");
  const food = await category("expense", "Food");
  const add = async (account: number, date: string, type: string, amount: string) =>
    (
      await post(page, "/transactions", {
        accountId: account,
        date,
        amount: type === "expense" ? `-${amount}` : amount,
        payee: type === "expense" ? "Shop" : date < "2023" ? null : "Example Works",
        lines: [{ type, amount, categoryId: type === "income" ? salary : food }],
      })
    ).id as number;
  type Line = [description: string, group: string, amount: string];
  const paid = async (date: string, net: string, lines: Line[]) => {
    const transaction = await add(bank, date, "income", net);
    await post(page, "/pay-details", {
      payer: "Example Works",
      date,
      currency: "EUR",
      lines: lines.map(([description, group, amount]) => ({ description, group, amount })),
      transactionIds: [transaction],
    });
  };
  const value = (account: number, date: string, change: string, reason: string) =>
    post(page, `/accounts/${account}/value-updates`, { date, change, reason });

  // 2022 has no payslip, and no payer, like history from a spreadsheet. 2023 and 2024 have the 30% ruling, in six and in twelve months.
  await add(bank, "2022-06-25", "income", "40000.00");
  for (const [year, exempt] of [
    [2023, "2275.00"],
    [2024, "2400.00"],
  ] as const) {
    for (const [index, tax] of TAXES[year].entries()) {
      await paid(`${year}-${String(index + 1).padStart(2, "0")}-25`, text(800000 - tax), [
        ["Salary", "pay", "8000.00"],
        ["Correction 30%", "pay", `-${exempt}`],
        ["Exempt all.", "pay", exempt],
        ["Wage tax", "tax", text(tax)],
      ]);
    }
  }
  await paid("2025-06-25", "36000.00", [
    ["Salary", "pay", "60000.00"],
    ["Wage tax", "tax", "20000.00"],
    ["Pension fund", "pension", "4000.00"],
  ]);
  await paid("2026-06-25", "35000.00", [
    ["Salary", "pay", "50000.00"],
    ["Wage tax", "tax", "15000.00"],
  ]);
  for (const [date, amount] of [
    ["2022-07-10", "30000.00"],
    ["2023-07-10", "35000.00"],
    ["2024-07-10", "50000.00"],
    ["2025-07-10", "45000.00"],
    ["2026-07-10", "20000.00"],
  ] as const) {
    await add(bank, date, "expense", amount);
  }
  await add(bank, "2026-08-10", "refund", "500.00");
  await value(mortgage, "2024-12-31", "-3900.00", "interest");
  await value(mortgage, "2025-12-31", "-3600.00", "interest");
  await value(mortgage, "2026-12-01", "-3200.00", "interest");
  await value(house, "2025-12-31", "5000.00", "market");
  await post(page, "/transfers", {
    from: { accountId: bank, amount: "950.00", date: "2025-05-05" },
    to: { accountId: rubles, amount: "90000.00", date: "2025-05-05" },
  });
  await add(rubles, "2025-08-10", "expense", "40000.50");
}

const region = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const rows = (page: Page, table: string) =>
  page
    .getByRole("table", { name: table })
    .locator("tbody tr")
    .evaluateAll((all) => all.map((row) => [...row.children].map((c) => c.textContent).join(" | ")));
const numbers = (page: Page, name: string) =>
  region(page, name)
    .locator("dl > div")
    .evaluateAll((all) => all.map((div) => [...div.children].map((c) => c.textContent).join(" | ")));
const readouts = (page: Page, name: string) => region(page, name).locator(".readout");

test.beforeEach(async ({ page }) => {
  // The month that is the last one depends on the date of the device.
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
});

const GROWTH = [
  "Wealth at the start | €0.00 | €70,000.00 | €74,103.05 | €97,593.59 | €89,043.59",
  "Income less costs | +€10,000.00 | +€4,103.05 | +€27,390.54 | -€9,000.00 | +€15,500.00",
  "Interest on debts | · | · | -€3,900.00 | -€3,600.00 | -€3,200.00",
  "Market changes | · | · | · | +€5,000.00 | ·",
  "Exchanged | · | · | · | -€950.00 | ·",
  "Growth | +€10,000.00 | +€4,103.05 | +€23,490.54 | -€8,550.00 | +€12,300.00",
  "Opened accounts | +€60,000.00 | · | · | · | ·",
  "Wealth at the end | €70,000.00 | €74,103.05 | €97,593.59 | €89,043.59 | €101,343.59",
];

test("five years, with every amount", async ({ page }) => {
  await setUp(page);
  await page.goto(URL);
  await page.getByRole("navigation").getByRole("link", { name: "Trends" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Trends");
  await expect(page.getByRole("navigation").locator("[aria-current]")).toHaveText("Trends");

  await test.step("totals", async () => {
    // Gross pay of 48000, 96000, 60000 and 50000, and 40000 without a payslip. 15413.75 were
    // saved in 2024 and 7225.37 in 2023.
    expect(await numbers(page, "Totals in EUR")).toEqual([
      "Earned | €294,000.00 | Before taxes and other deductions",
      "Taxed | €62,506.41 | And €4,000.00 of other deductions",
      "Spent | €179,500.00 | €47,993.59 left",
      "Saved by the 30% ruling | ≈ €22,600 | Estimated",
    ]);
    await expect(region(page, "Totals in EUR")).toContainText("Some payslips are missing");
    expect(await numbers(page, "Totals in RUB")).toEqual([
      "Earned | ₽0 | As it arrived",
      "Spent | ₽40,001 | -₽40,001 left",
    ]);
  });

  await test.step("growth and pay", async () => {
    expect(await rows(page, "Growth in EUR")).toEqual(GROWTH);
    expect(await rows(page, "Growth in RUB")).toEqual([
      "Wealth at the start | ₽0 | ₽50,000 | ₽100,000",
      "Income less costs | · | -₽40,001 | ·",
      "Exchanged | · | +₽90,000 | ·",
      "Growth | ₽0 | +₽50,000 | ₽0",
      "Opened accounts | +₽50,000 | · | ·",
      "Wealth at the end | ₽50,000 | ₽100,000 | ₽100,000",
    ]);
    expect(await rows(page, "Pay: Salary, EUR")).toEqual([
      "Gross | · | €48,000.00 | €96,000.00 | €60,000.00 | €50,000.00",
      "Taxes | · | -€8,896.95 | -€18,609.46 | -€20,000.00 | -€15,000.00",
      "Pension | · | · | · | -€4,000.00 | ·",
      "Net | €40,000.00 | €39,103.05 | €77,390.54 | €36,000.00 | €35,000.00",
      "Of net, without payslip | €40,000.00 | · | · | · | ·",
      "Taxes, share of gross | · | 18.5% | 19.4% | 33.3% | 30.0%",
      "Deducted, share of gross | · | 18.5% | 19.4% | 40.0% | 30.0%",
    ]);
    await expect(region(page, "Pay: Salary, EUR")).toContainText(
      "Gross pay is not complete in 2022, because payslips are missing.",
    );
  });

  await test.step("the same as the pages of each year", async () => {
    const trends = await send(page, "GET", "/trends?month=2026-12", undefined);
    for (const year of YEARS) {
      const board = await send(page, "GET", `/dashboard?year=${year}&month=2026-12`, undefined);
      for (const { currency, months, total } of board.wealth) {
        const found = trends.wealth.find((w: any) => w.currency === currency);
        const row = found.years.find((y: any) => y.year === year);
        const reasons = ["incomeLessCosts", "gains", "debtInterest", "fees", "market"];
        for (const key of [...reasons, "exchanged", "onItsWay", "opened", "start", "end"]) {
          expect(row[key], `${currency} ${year} ${key}`).toBe(total[key]);
        }
        for (const { month, end } of months) {
          const same = found.months.find((m: any) => m.month === month);
          expect(same.wealth, `${currency} ${month}`).toBe(end);
        }
      }
      const pay = await send(page, "GET", `/deductions?year=${year}&month=2026-12`, undefined);
      const row = trends.pay[0].years.find((y: any) => y.year === year);
      expect(row).toMatchObject(pay.sources[0].total);
    }
  });

  await test.step("open a year and go back", async () => {
    await page.getByRole("table", { name: "Growth in EUR" }).getByRole("link", { name: "2025" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Dashboard of 2025");
    const why = region(page, "Why wealth changed in 2025").locator('[data-currency="EUR"]');
    // The change on the dashboard has the opened accounts too, of which 2025 has none.
    await expect(why.locator(".sum .money")).toHaveText(["-€8,550.00", "€97,593.59", "€89,043.59"]);
    await page.goBack();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Trends");
    await page.getByRole("table", { name: "Pay: Salary, EUR" }).getByRole("link", { name: "2024" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Deductions 2024");
    await page.goBack();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Trends");
  });
});

test("the graphs follow the pointer and the keyboard", async ({ page }) => {
  await page.goto(`${URL}/trends`);
  const wealth = "Wealth over time";
  const last = [
    "Wealth €101,343.59Available €57,043.59Assets €205,000.00Debts -€160,700.00",
    "Wealth ₽100,000Available ₽100,000",
  ];
  await expect(readouts(page, wealth)).toHaveText(last);
  const month = page.getByRole("slider", { name: "Month in the graph" });
  await month.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(region(page, wealth).locator(".marked")).toHaveText("November 2026");
  await expect(month).toHaveAttribute("aria-valuetext", /^November 2026: wealth €104,543\.59/);
  // Three years back is November 2023, before the rubles.
  for (let i = 0; i < 36; i++) await page.keyboard.press("ArrowLeft");
  await expect(region(page, wealth).locator(".marked")).toHaveText("November 2023");
  await expect(readouts(page, wealth)).toHaveText([
    "Wealth €74,103.05Available €24,103.05Assets €200,000.00Debts -€150,000.00",
    "RUB starts in January 2024.",
  ]);
  await month.blur();
  await expect(readouts(page, wealth)).toHaveText(last);

  // The middle of 2024 in the graph of interest on debts, which marks it everywhere.
  const growth = "Growth in EUR";
  const box = (await region(page, growth).locator(".plot").nth(2).boundingBox())!;
  const at = (index: number) => box.x + (box.width * (index + 0.5)) / YEARS.length;
  await region(page, growth).scrollIntoViewIfNeeded();
  const now = (await region(page, growth).locator(".plot").nth(2).boundingBox())!;
  await page.mouse.move(at(2), now.y + now.height / 2);
  await expect(readouts(page, growth)).toHaveText([
    "+€23,490.54",
    "+€27,390.54",
    "-€3,900.00",
    "€0.00",
    "€0.00",
  ]);
  await expect(readouts(page, "Growth in RUB").first()).toHaveText("₽0");
  await page.mouse.move(1, 1);
  await expect(readouts(page, growth).first()).toHaveText("+€12,300.00");

  const year = page.getByRole("slider", { name: "Year in the graph of Salary, EUR" });
  await year.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(year).toHaveAttribute(
    "aria-valuetext",
    "2025: Gross €60,000.00, 40.0% deducted, Net €36,000.00, Taxes €20,000.00, Pension €4,000.00",
  );
});

/** Only tables are wider than the screen, inside their frames. */
async function fits(page: Page, width: number, what: string) {
  await page.setViewportSize({ width, height: 900 });
  await page.goto(`${URL}/trends`);
  await page.getByRole("table", { name: "Growth in EUR" }).waitFor();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  const found = await page.evaluate(() => {
    const screen = document.documentElement.clientWidth;
    const out = [...document.querySelectorAll("body *")]
      .filter((element) => !element.closest(".scroll"))
      .filter((element) => {
        const { left, right, width } = element.getBoundingClientRect();
        return width > 0 && (right > screen + 1 || left < -1);
      })
      .map((element) => element.outerHTML.slice(0, 80));
    // Each frame shows its last column and the names of the rows.
    const frames = [...document.querySelectorAll(".scroll")].map((frame) => {
      const box = frame.getBoundingClientRect();
      const cell = frame.querySelector("tbody td:last-child")!.getBoundingClientRect();
      const name = frame.querySelector("tbody th")!.getBoundingClientRect();
      return cell.right <= box.right + 1 && cell.left >= name.right - 1 && name.left >= box.left - 1;
    });
    // Names below a graph do not touch each other.
    const touching = [...document.querySelectorAll(".ticks.years")].filter((ticks) => {
      const names = [...ticks.children]
        .map((name) => name.getBoundingClientRect())
        .filter((box) => box.width > 0);
      return names.some((box, index) => index > 0 && box.left < names[index - 1]!.right + 1);
    }).length;
    const lastNames = [...document.querySelectorAll(".ticks.years > :last-child")].every(
      (name) => name.getBoundingClientRect().width > 0,
    );
    const main = document.querySelector("main .panel")!.getBoundingClientRect();
    return {
      page: document.documentElement.scrollWidth - screen,
      out,
      frames: frames.every(Boolean),
      touching,
      lastNames,
      margin: Math.round(screen - main.width),
    };
  });
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/${what}-${width}.png`, fullPage: true });
  }
  const { margin, ...rest } = found;
  expect(rest, `${what} at ${width}`).toEqual({
    page: 0,
    out: [],
    frames: true,
    touching: 0,
    lastNames: true,
  });
  // The page fills the screen except for its margins.
  expect(margin, `${what} at ${width}`).toBeLessThanOrEqual(80);
}

test("the page fits on every screen, also with ten years", async ({ page }) => {
  for (const width of [360, 1024, 1920]) {
    await fits(page, width, "trends");
  }
  await post(page, "/accounts", {
    name: "Old savings",
    currency: "EUR",
    type: "tracking",
    openingBalance: "100.00",
    openingDate: "2017-06-01",
  });
  for (const width of [360, 1024, 1920]) {
    await fits(page, width, "ten-years");
  }
  await expect(page.getByRole("table", { name: "Growth in EUR" }).locator("thead th")).toHaveCount(11);
});
