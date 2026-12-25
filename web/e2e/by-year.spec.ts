import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

// The later test uses the data of the first one.
test.describe.configure({ mode: "serial" });
test.beforeAll(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** A made-up household since 2022. The amounts in the tests are calculated by hand from these. */
async function setUp(page: Page) {
  const account = async (name: string, currency: string, type: string, openingDate: string) =>
    (await post(page, "/accounts", { name, currency, type, openingBalance: "90000.00", openingDate }))
      .id as number;
  const bank = await account("Bank", "EUR", "onBudget", "2022-01-01");
  const mortgage = (
    await post(page, "/accounts", {
      name: "Mortgage",
      currency: "EUR",
      type: "tracking",
      repayments: true,
      openingBalance: "-90000.00",
      openingDate: "2022-01-01",
    })
  ).id as number;
  const rubles = await account("Rubles", "RUB", "onBudget", "2025-01-01");
  const group = (await post(page, "/category-groups", { name: "Food" })).id as number;
  const category = async (name: string, groupId?: number) =>
    (await post(page, "/categories", { type: "expense", name, groupId })).id as number;
  const childcare = await category("Childcare");
  const groceries = await category("Groceries", group);
  const goingOut = await category("Going out", group);
  const housing = await category("Housing");
  const salary = (await post(page, "/categories", { type: "income", name: "Salary" })).id as number;
  const dacha = await category("Dacha");
  const add = (accountId: number, date: string, categoryId: number, amount: string, type = "expense") =>
    post(page, "/transactions", {
      accountId,
      date,
      amount: type === "expense" ? `-${amount}` : amount,
      payee: "Shop",
      lines: [{ type, amount, categoryId }],
    });
  await add(bank, "2022-01-10", groceries, "2400.00");
  await add(bank, "2023-03-10", groceries, "3000.00");
  await add(bank, "2024-03-10", groceries, "3600.00");
  await add(bank, "2025-03-10", groceries, "4900.00");
  await add(bank, "2025-04-10", groceries, "100.00", "refund");
  await add(bank, "2026-03-10", groceries, "6000.00");
  await add(bank, "2024-06-10", goingOut, "1200.00");
  await add(bank, "2025-06-10", goingOut, "600.00");
  await add(bank, "2026-06-10", goingOut, "1800.00");
  await add(bank, "2022-02-10", childcare, "6000.00");
  await add(bank, "2023-02-10", childcare, "3600.00");
  await add(bank, "2025-06-25", salary, "36000.00", "income");
  await add(bank, "2026-06-25", salary, "48000.00", "income");
  await add(rubles, "2025-07-10", dacha, "120000.00");
  await add(rubles, "2026-07-10", dacha, "240000.00");
  // Paying off a debt is not a cost, although it has a category.
  await post(page, "/transfers", {
    from: { accountId: bank, amount: "9360.00", date: "2025-05-05" },
    to: { accountId: mortgage, amount: "9360.00", date: "2025-05-05" },
    categoryId: housing,
  });
  const { version } = (await send(page, "GET", "/categories", undefined)).find(
    (c: any) => c.id === childcare,
  );
  await send(page, "PATCH", `/categories/${childcare}?version=${version}`, { archived: true });
}

const rows = (page: Page, currency: string, what = "Costs") =>
  page
    .getByRole("table", { name: `${what} in ${currency}` })
    .locator("tbody tr")
    .evaluateAll((all) => all.map((row) => [...row.children].map((c) => c.textContent).join(" | ")));

test.beforeEach(async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
});

const TOTALS = [
  "Food | €2,400.00 | €3,000.00 | €4,800.00 | €5,400.00 | €7,800.00 | €23,400.00",
  "Groceries | €2,400.00 | €3,000.00 | €3,600.00 | €4,800.00 | €6,000.00 | €19,800.00",
  "Going out | · | · | €1,200.00 | €600.00 | €1,800.00 | €3,600.00",
  "Without a group | €6,000.00 | €3,600.00 | · | · | · | €9,600.00",
  "Childcare | €6,000.00 | €3,600.00 | · | · | · | €9,600.00",
  "All costs | €8,400.00 | €6,600.00 | €4,800.00 | €5,400.00 | €7,800.00 | €33,000.00",
];
const PER_MONTH = [
  "Food | €200.00 | €250.00 | €400.00 | €450.00 | €650.00 | +€200.00",
  "Groceries | €200.00 | €250.00 | €300.00 | €400.00 | €500.00 | +€100.00",
  "Going out | · | · | €100.00 | €50.00 | €150.00 | +€100.00",
  "Without a group | €500.00 | €300.00 | · | · | · | ·",
  "Childcare | €500.00 | €300.00 | · | · | · | ·",
  "All costs | €700.00 | €550.00 | €400.00 | €450.00 | €650.00 | +€200.00",
];

test("income, costs and repayments of five years", async ({ page }) => {
  await setUp(page);
  await page.goto(`${URL}/trends`);
  await expect(page.getByRole("region", { name: "Totals in EUR" })).toContainText("€33,000.00");
  expect(await rows(page, "EUR")).toEqual(TOTALS);
  expect(await rows(page, "RUB")).toEqual([
    "Dacha | ₽120,000 | ₽240,000 | ₽360,000",
    "All costs | ₽120,000 | ₽240,000 | ₽360,000",
  ]);
  expect(await rows(page, "EUR", "Income")).toEqual([
    "Salary | · | · | · | €36,000.00 | €48,000.00 | €84,000.00",
    "All income | · | · | · | €36,000.00 | €48,000.00 | €84,000.00",
  ]);
  expect(await rows(page, "EUR", "Repayments")).toEqual([
    "Mortgage | · | · | · | €9,360.00 | · | €9,360.00",
    "All repayments | · | · | · | €9,360.00 | · | €9,360.00",
  ]);
  await expect(page.getByRole("table", { name: "Income in RUB" })).toHaveCount(0);
  await expect(page.locator("h2").filter({ hasText: "by year" })).toHaveText([
    "Growth by year",
    "Pay by year",
    "Income by year",
    "Costs by year",
    "Repayments by year",
  ]);
  // A line is above growth and pay, and the rest belongs to pay.
  const lines = await page
    .locator(".trends .part")
    .evaluateAll((all) => all.map((part) => getComputedStyle(part).borderTopWidth));
  expect(lines).toEqual(["1px", "1px", "0px", "0px", "0px"]);
  await page.getByRole("button", { name: "Months average" }).last().click();
  expect((await rows(page, "EUR", "Income"))[0]).toBe(
    "Salary | · | · | · | €3,000.00 | €4,000.00 | +€1,000.00",
  );
  expect((await rows(page, "EUR", "Repayments"))[0]).toBe(
    "Mortgage | · | · | · | €780.00 | · | -€780.00",
  );
  expect(await rows(page, "EUR")).toEqual(PER_MONTH);

  await test.step("the same as the dashboard of each year", async () => {
    const trends = await send(page, "GET", "/trends?month=2026-12", undefined);
    const kinds = [
      ["income", "categoryId", 1],
      ["costs", "categoryId", 2],
      ["repayments", "accountId", 1],
    ] as const;
    const all = kinds.flatMap(([kind, key, count]) => {
      expect(trends[kind]).toHaveLength(count);
      return trends[kind].map((one: any) => ({ ...one, kind, key }));
    });
    for (const { kind, key, currency, years, groups, sum } of all) {
      const rows = groups.flatMap((group: any) => group.rows);
      for (const [index, year] of years.entries()) {
        const board = await send(page, "GET", `/dashboard?year=${year}&month=2026-12`, undefined);
        const same = board.currencies.find((c: any) => c.currency === currency);
        expect(sum.amounts[index].total).toBe(same[`${kind}Sum`].total);
        for (const { [key]: id, total, average } of same[kind]) {
          const row = rows.find((r: any) => r.id === id);
          expect(row.amounts[index]).toMatchObject({ total, average });
        }
      }
    }
  });
});

test("only the tables are wider than the screen", async ({ page }) => {
  for (const width of [360, 1024, 1920]) {
    for (const what of ["Totals", "Months average"]) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`${URL}/trends`);
      await page.getByRole("button", { name: what }).first().click();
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
        const frames = [...document.querySelectorAll(".scroll")].slice(-4).map((frame) => {
          const box = frame.getBoundingClientRect();
          const cell = frame.querySelector("tbody td:last-child")!.getBoundingClientRect();
          const name = frame.querySelector("tbody th")!.getBoundingClientRect();
          return cell.right <= box.right + 1 && cell.left >= name.right - 1;
        });
        return { page: document.documentElement.scrollWidth - screen, out, frames };
      });
      if (process.env.SHOTS) {
        await page.screenshot({ path: `${process.env.SHOTS}/by-year-${what}-${width}.png`, fullPage: true });
      }
      if (width > 360) {
        // The same year is at the same place in all three tables.
        const places = await page
          .locator(".trends-table.aligned")
          .evaluateAll((all) =>
            all
              .filter((table) => table.getAttribute("aria-label")!.endsWith("EUR"))
              .map((table) =>
                [...table.querySelectorAll("thead th")]
                  .map((head) => Math.round(head.getBoundingClientRect().right))
                  .join(" "),
              ),
          );
        expect(places).toHaveLength(3);
        expect(new Set(places).size, places.join("; ")).toBe(1);
      }
      expect(found, `${what} at ${width}`).toEqual({ page: 0, out: [], frames: [true, true, true, true] });
    }
  }
});
