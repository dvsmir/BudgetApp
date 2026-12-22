import { expect, type Page, test } from "@playwright/test";
import { clean, login, openAdd, post, save, send, side, startEmpty, URL } from "./container";

// The later tests use the data of the first one.
test.describe.configure({ mode: "serial" });
test.beforeAll(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** The texts of the cells of a row of the table of months, by the name of the row. */
const row = (page: Page, name: string) =>
  page.evaluate((name) => {
    const found = [...document.querySelectorAll(".year-table tr")].find(
      (row) => row.querySelector("th")?.textContent === name,
    );
    return [...(found?.querySelectorAll("td") ?? [])].map((cell) =>
      [...cell.querySelectorAll(".money")].map((money) => money.textContent).join(" "),
    );
  }, name);

/** Name, amount and average of each row of a list by category. */
const listed = (page: Page, kind: string, currency: string) =>
  page.evaluate(
    ([kind, currency]) => {
      const found = [...document.querySelectorAll(`.sources[data-kind="${kind}"]`)].find(
        (table) => table.querySelector("thead th")?.textContent === currency,
      );
      return [...(found?.querySelectorAll("tbody tr") ?? [])].map((row) =>
        [...row.children]
          .filter((_, index) => index !== 1)
          .map((cell) => cell.textContent)
          .join(" | "),
      );
    },
    [kind, currency],
  );

const readouts = (page: Page) => page.locator(".strip .readout").allTextContents();

async function setUp(page: Page) {
  // The months that have started depend on the date of the device.
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
  const account = (name: string, currency: string, type: string, opening: string) =>
    post(page, "/accounts", {
      name,
      currency,
      type,
      openingBalance: opening,
      openingDate: "2025-11-01",
    });
  const bank = await account("Bank", "EUR", "onBudget", "2000.00");
  const mortgage = await account("Mortgage", "EUR", "tracking", "-100000.00");
  const rubles = await account("Rubles", "RUB", "onBudget", "0.00");
  const dollars = await account("Dollars", "USD", "onBudget", "0.00");
  const category = async (type: string, name: string) =>
    (await post(page, "/categories", { type, name })).id;
  const salary = await category("income", "Salary");
  const groceries = await category("expense", "Groceries");
  const trip = await category("expense", "Trip");
  const add = (account: number, date: string, type: string, amount: string, categoryId: number) =>
    post(page, "/transactions", {
      accountId: account,
      date,
      amount: type === "expense" ? `-${amount}` : amount,
      lines: [{ type, amount, categoryId }],
    });
  const transfer = (from: [number, string], to: [number, string], date: string) =>
    post(page, "/transfers", {
      from: { accountId: from[0], amount: from[1], date },
      to: { accountId: to[0], amount: to[1], date },
    });

  // 2025: the first two months in the app, and dollars for a trip over the new year.
  await add(bank.id, "2025-11-05", "income", "3000.00", salary);
  await add(bank.id, "2025-11-06", "expense", "400.00", groceries);
  await transfer([bank.id, "900.00"], [dollars.id, "1000.00"], "2025-12-20");
  await add(dollars.id, "2025-12-28", "expense", "300.00", trip);
  // 2026
  await add(dollars.id, "2026-01-03", "expense", "500.00", trip);
  await transfer([dollars.id, "200.00"], [bank.id, "180.00"], "2026-01-10");
  await add(bank.id, "2026-01-05", "income", "3000.00", salary);
  await add(bank.id, "2026-01-06", "expense", "600.00", groceries);
  await add(bank.id, "2026-01-07", "refund", "50.00", groceries);
  await transfer([bank.id, "650.00"], [rubles.id, "60000.00"], "2026-02-02");
  await add(rubles.id, "2026-02-03", "expense", "1000.50", groceries);
  await transfer([bank.id, "780.00"], [mortgage.id, "780.00"], "2026-03-05");
}

test("the household's year, with every amount", async ({ page }) => {
  await setUp(page);

  await test.step("an expense entered today", async () => {
    await openAdd(page);
    await side(page).getByLabel("Amount").fill("87,40");
    await side(page).getByLabel("Account").selectOption({ label: "Bank (EUR)" });
    await side(page).getByLabel("Category", { exact: true }).selectOption({ label: "Groceries" });
    await save(page);
    await page.getByRole("link", { name: "Dashboard" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Dashboard of 2026");
  });

  await test.step("what there is now", async () => {
    const part = (name: string) => page.getByRole("region", { name });
    await expect(part("Funds now").locator(".sums .money")).toHaveText([
      "€4,812.60",
      "$0.00",
      "₽59,000",
    ]);
    await expect(part("Funds now").getByRole("link")).toHaveText([/^Bank/, /^Dollars/, /^Rubles/]);
    await expect(part("Debts now").locator(".sums")).toHaveText("-€99,220.00");
    await expect(part("Assets now")).toContainText("No assets.");
  });

  await test.step("2026 month by month", async () => {
    expect(await row(page, "Start")).toEqual(["", "", "", "", "€3,700.00 $700.00 ₽0"]);
    expect(await row(page, "January")).toEqual([
      "€3,000.00 ·",
      "-€550.00 -$500.00",
      "€2,450.00 -$500.00",
      "€180.00 -$200.00",
      "€6,330.00 $0.00",
    ]);
    // The exchange to rubles is neither income nor cost. Rubles are whole.
    expect(await row(page, "February")).toEqual([
      "· ·",
      "· -₽1,001",
      "· -₽1,001",
      "-€650.00 ₽60,000",
      "€5,680.00 ₽59,000",
    ]);
    // The mortgage does not have regular repayments yet, so its payment is a transfer.
    expect(await row(page, "March")).toEqual([
      "· ·",
      "· ·",
      "· ·",
      "-€780.00 ·",
      "€4,900.00 ₽59,000",
    ]);
    expect(await row(page, "December")).toEqual([
      "· ·",
      "-€87.40 ·",
      "-€87.40 ·",
      "· ·",
      "€4,812.60 ₽59,000",
    ]);
    expect(await row(page, "Total")).toEqual([
      "€3,000.00 · ·",
      "-€637.40 -$500.00 -₽1,001",
      "€2,362.60 -$500.00 -₽1,001",
      "-€1,250.00 -$200.00 ₽60,000",
      "€4,812.60 $0.00 ₽59,000",
    ]);
    // The funds of the current month equal the funds now.
    const funds = page.getByRole("region", { name: "Funds now" }).locator(".sums .money");
    expect((await row(page, "December"))[4]).toBe(
      [(await funds.allTextContents())[0], "₽59,000"].join(" "),
    );
    await expect(page.locator(".year-table thead th")).toHaveText([
      "Month",
      "Income",
      "Costs",
      "Balance",
      "Transfers",
      "Funds",
    ]);
    // Elsewhere, the payment to the mortgage is not spending.
    const totals = await send(page, "GET", "/summary?from=2026-03-01&to=2026-03-31", undefined);
    expect(totals[0]).toEqual({ currency: "EUR", income: "0.00", spending: "0.00" });
  });

  await test.step("2026 by category", async () => {
    expect(await listed(page, "costs", "EUR")).toEqual(["Groceries | €637.40 | €53.12"]);
    expect(await listed(page, "costs", "USD")).toEqual(["Trip | $500.00 | $41.67"]);
    expect(await listed(page, "costs", "RUB")).toEqual(["Groceries | ₽1,001 | ₽83"]);
    expect(await listed(page, "income", "EUR")).toEqual(["Salary | €3,000.00 | €250.00"]);
    await page.getByRole("button", { name: "Jan", exact: true }).click();
    await expect
      .poll(() => listed(page, "costs", "EUR"))
      .toEqual(["Groceries | €550.00 | €53.12"]);
  });

  await test.step("regular repayments of the mortgage", async () => {
    await page.getByRole("region", { name: "Debts now" }).getByRole("link").click();
    await page.getByRole("checkbox", { name: "Regular repayments" }).check();
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/mortgage.png`, fullPage: true });
    }
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(page).toHaveURL(/settings/);
    await page.getByRole("link", { name: "Dashboard" }).click();
    await expect(page.locator(".year-table thead th")).toHaveText([
      "Month",
      "Income",
      "Costs",
      "Repayments",
      "Balance",
      "Transfers",
      "Funds",
    ]);
    expect(await row(page, "March")).toEqual([
      "· ·",
      "· ·",
      "-€780.00 ·",
      "-€780.00 ·",
      "· ·",
      "€4,900.00 ₽59,000",
    ]);
    expect(await row(page, "Total")).toEqual([
      "€3,000.00 · ·",
      "-€637.40 -$500.00 -₽1,001",
      "-€780.00 · ·",
      "€1,582.60 -$500.00 -₽1,001",
      "-€470.00 -$200.00 ₽60,000",
      "€4,812.60 $0.00 ₽59,000",
    ]);
    expect(await listed(page, "repayments", "EUR")).toEqual(["Mortgage | €780.00 | €65.00"]);
    expect(await listed(page, "costs", "EUR")).toEqual(["Groceries | €637.40 | €53.12"]);
  });

  await test.step("2025, the first year, with the opened accounts", async () => {
    await page.getByRole("link", { name: "Previous year" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Dashboard of 2025");
    await expect(page.getByRole("link", { name: "Previous year" })).toHaveCount(0);
    await expect(page.locator(".year-table thead th")).toHaveText([
      "Month",
      "Income",
      "Costs",
      "Balance",
      "Transfers",
      "Opened",
      "Funds",
    ]);
    expect(await row(page, "October")).toEqual(["", "", "", "", "", ""]);
    expect(await row(page, "November")).toEqual([
      "€3,000.00",
      "-€400.00",
      "€2,600.00",
      "·",
      "€2,000.00",
      "€4,600.00",
    ]);
    expect(await row(page, "December")).toEqual([
      "· ·",
      "· -$300.00",
      "· -$300.00",
      "-€900.00 $1,000.00",
      "· ·",
      "€3,700.00 $700.00",
    ]);
    // From November, the first month with income or costs.
    expect(await listed(page, "income", "EUR")).toEqual(["Salary | €3,000.00 | €1,500.00"]);
    expect(await listed(page, "costs", "USD")).toEqual(["Trip | $300.00 | $150.00"]);
    await expect(page.locator(".strip")).toHaveCount(2);
  });
});

test("the graphs follow the pointer, the keyboard and the chosen month", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
  const marked = page.locator(".graph .marked");
  await expect(marked).toHaveText("December, so far");
  await expect(page.locator(".strip")).toHaveCount(3);

  const plot = (await page.locator(".strip .plot").first().boundingBox())!;
  await page.mouse.move(plot.x + (plot.width * 5) / 11, plot.y + plot.height / 2);
  await expect(marked).toHaveText("June");
  expect(await readouts(page)).toEqual(["€4,900.00 +€0.00", "$0.00 +$0.00", "₽59,000 +₽0"]);
  const left = await page
    .locator(".strip .marker")
    .evaluateAll((all) => all.map((marker) => (marker as HTMLElement).style.left));
  expect(new Set(left).size).toBe(1);
  await page.mouse.move(plot.x + plot.width / 11, plot.y + 10);
  await expect(marked).toHaveText("February");
  expect(await readouts(page)).toEqual(["€5,680.00 -€650.00", "$0.00 +$0.00", "₽59,000 +₽59,000"]);
  await page.mouse.move(10, 10);
  await expect(marked).toHaveText("December, so far");

  const slider = page.getByRole("slider", { name: "Month in the graphs" });
  await slider.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(marked).toHaveText("November");
  await page.keyboard.press("Home");
  await expect(slider).toHaveAttribute("aria-valuetext", "January: €6,330.00, $0.00, ₽0");
  await slider.blur();

  await page.locator(".year-table").getByRole("button", { name: "March" }).click();
  await expect(page).toHaveURL(/detail=03/);
  await expect(marked).toHaveText("March");
  await expect(page.locator(".year-table tr[aria-current] th")).toHaveText("March");
  if (process.env.SHOTS) {
    for (const width of [1440, 1024, 360]) {
      await page.setViewportSize({ width, height: 900 });
      await page.screenshot({ path: `${process.env.SHOTS}/normal-${width}.png`, fullPage: true });
    }
  }
});

test("on a phone only the table of months scrolls", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
  const long = "Hausratversicherungsgesellschaft and everything else at home";
  const big = await post(page, "/accounts", {
    name: long,
    currency: "USD",
    type: "onBudget",
    openingBalance: "123456789012.34",
    openingDate: "2026-06-01",
  });
  const category = await post(page, "/categories", { type: "expense", name: long });
  await post(page, "/transactions", {
    accountId: big.id,
    date: "2026-07-01",
    amount: "-98765432109.87",
    lines: [{ type: "expense", amount: "98765432109.87", categoryId: category.id }],
  });

  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${URL}/?year=2026&detail=07`);
    await page.locator(".strip").first().waitFor();
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${width}`).toBe(width);
    if (process.env.SHOTS) {
      await page.screenshot({
        path: `${process.env.SHOTS}/dashboard-${width}.png`,
        fullPage: true,
      });
    }
  }

  // Scroll the table to the funds: the names of the months stay, the page does not move.
  const frame = page.getByRole("region", { name: "Month by month" }).locator(".scroll");
  await frame.evaluate((frame) => frame.scrollTo({ left: frame.scrollWidth }));
  await expect.poll(() => frame.evaluate((frame) => frame.scrollLeft)).toBeGreaterThan(0);
  const july = page.locator(".year-table").getByRole("button", { name: "July" });
  const box = (await july.boundingBox())!;
  const frameBox = (await frame.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(frameBox.x - 1);
  expect(await page.evaluate(() => window.scrollX)).toBe(0);
  const funds = page.locator(".year-table thead th").last();
  const fundsBox = (await funds.boundingBox())!;
  expect(fundsBox.x + fundsBox.width).toBeLessThanOrEqual(360 + 1);
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/dashboard-360-scrolled.png` });
  }
});
