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

/** Name, amount and average of each row of a list of the year or of the month. */
const listed = (page: Page, kind: string, currency: string, period = "year") =>
  page.evaluate(
    ([kind, currency, period]) => {
      const lists = `.breakdown[data-period="${period}"] .sources[data-kind="${kind}"]`;
      const found = [...document.querySelectorAll(lists)].find(
        (table) => table.querySelector("thead th")?.textContent === currency,
      );
      return [...(found?.querySelectorAll("tbody tr") ?? [])].map((row) =>
        [...row.children]
          .filter((_, index) => index !== 1)
          .map((cell) => cell.textContent)
          .join(" | "),
      );
    },
    [kind, currency, period],
  );

/** The change of wealth with its start and end, and each reason, of a currency in a section. */
const why = async (page: Page, section: string, currency: string) => {
  const part = page.getByRole("region", { name: section, exact: true });
  const found = part.locator(`.why[data-currency="${currency}"]`);
  const sum = await found.locator(".sum .money").allTextContents();
  const reasons = await found.locator(".reasons tr").evaluateAll((rows) =>
    rows.map((row) => [...row.querySelectorAll("th, .money")].map((c) => c.textContent).join(" ")),
  );
  return [sum.join(" "), ...reasons];
};

/** The rows of the table by account in a section, which has to be open. */
const accounts = (page: Page, section: string) =>
  page
    .getByRole("region", { name: section, exact: true })
    .locator(".investments tbody tr")
    .evaluateAll((rows) => rows.map((row) => [...row.children].map((c) => c.textContent).join(" | ")));

/** The lines of the cash flow of the month. */
const flow = (page: Page, currency: string) =>
  page
    .locator(`.flow[data-currency="${currency}"] > div`)
    .evaluateAll((rows) => rows.map((row) => [...row.children].map((c) => c.textContent).join(" ")));

const readouts = (page: Page, kind: string) =>
  page.locator(`.strip[data-kind="${kind}"] .readout`).allTextContents();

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
    await expect(part("Available now").locator(".sums .money")).toHaveText([
      "€4,812.60",
      "$0.00",
      "₽59,000",
    ]);
    await expect(part("Available now").getByRole("link")).toHaveText([/^Bank/, /^Dollars/, /^Rubles/]);
    await expect(part("Debts now").locator(".sums")).toHaveText("-€99,220.00");
    await expect(part("Assets now")).toContainText("No assets.");
    await expect(part("Wealth now").locator(".money")).toHaveText([
      "-€94,407.40",
      "$0.00",
      "₽59,000",
      "-€87.40",
      "$0.00",
      "₽0",
      "+€1,892.60",
      "-$700.00",
      "+₽59,000",
    ]);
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
    const funds = page.getByRole("region", { name: "Available now" }).locator(".sums .money");
    expect((await row(page, "December"))[4]).toBe(
      [(await funds.allTextContents())[0], "₽59,000"].join(" "),
    );
    await expect(page.locator(".year-table thead th")).toHaveText([
      "Month",
      "Income",
      "Costs",
      "Left",
      "Transfers",
      "Available",
    ]);
    // Elsewhere, the payment to the mortgage is not spending.
    const totals = await send(page, "GET", "/summary?from=2026-03-01&to=2026-03-31", undefined);
    expect(totals[0]).toEqual({ currency: "EUR", income: "0.00", spending: "0.00" });
  });

  await test.step("why wealth changed in 2026", async () => {
    const section = "Why wealth changed in 2026";
    expect(await why(page, section, "EUR")).toEqual([
      "+€1,892.60 -€96,300.00 -€94,407.40",
      "Income less costs +€2,362.60",
      "Exchanged -€470.00",
    ]);
    expect(await why(page, section, "USD")).toEqual([
      "-$700.00 $700.00 $0.00",
      "Income less costs -$500.00",
      "Exchanged -$200.00",
    ]);
    expect(await why(page, section, "RUB")).toEqual([
      "+₽59,000 ₽0 ₽59,000",
      "Income less costs -₽1,001",
      "Exchanged +₽60,000",
    ]);
    expect((await accounts(page, section)).slice(0, 3)).toEqual([
      "Available money | €3,700.00 | €1,112.60 | · | · | · | · | €4,812.60",
      "Mortgage | -€100,000.00 | €780.00 | · | · | · | · | -€99,220.00",
      "Total EUR | -€96,300.00 | €1,892.60 | · | · | · | · | -€94,407.40",
    ]);
  });

  await test.step("2026 by category", async () => {
    expect(await listed(page, "costs", "EUR")).toEqual(["Groceries | €637.40 | €53.12"]);
    expect(await listed(page, "costs", "USD")).toEqual(["Trip | $500.00 | $41.67"]);
    expect(await listed(page, "costs", "RUB")).toEqual(["Groceries | ₽1,001 | ₽83"]);
    expect(await listed(page, "income", "EUR")).toEqual(["Salary | €3,000.00 | €250.00"]);
    await page.getByRole("button", { name: "Jan", exact: true }).click();
    await expect
      .poll(() => listed(page, "costs", "EUR", "month"))
      .toEqual(["Groceries | €550.00 | €53.12"]);
    expect(await listed(page, "costs", "EUR")).toEqual(["Groceries | €637.40 | €53.12"]);
  });

  await test.step("January, with the same logic as the year", async () => {
    await expect(page.locator(".part h2")).toHaveText("January");
    expect(await why(page, "Why wealth changed in January", "EUR")).toEqual([
      "+€2,630.00 -€96,300.00 -€93,670.00",
      "Income less costs +€2,450.00",
      "Exchanged +€180.00",
    ]);
    expect(await flow(page, "EUR")).toEqual([
      "Income €3,000.00",
      "Costs -€550.00",
      "Left €2,450.00",
      "Exchanged €180.00",
      "Available changed by +€2,630.00",
    ]);
    expect(await flow(page, "USD")).toEqual([
      "Income $0.00",
      "Costs -$500.00",
      "Left -$500.00",
      "Exchanged -$200.00",
      "Available changed by -$700.00",
    ]);
    // Paid to a loan without regular repayments: paid back, and wealth stays the same.
    await page.getByRole("button", { name: "Mar", exact: true }).click();
    await expect(page.locator(".part h2")).toHaveText("March");
    expect(await flow(page, "EUR")).toEqual([
      "Income €0.00",
      "Costs €0.00",
      "Left €0.00",
      "Paid back: Mortgage -€780.00",
      "Available changed by -€780.00",
    ]);
    expect(await why(page, "Why wealth changed in March", "EUR")).toEqual([
      "€0.00 -€94,320.00 -€94,320.00",
    ]);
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
      "Left",
      "Transfers",
      "Available",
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
      "Left",
      "Transfers",
      "Opened",
      "Available",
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
    // Wealth, balance and available money in euros and dollars.
    await expect(page.locator(".strip")).toHaveCount(6);
  });
});

test("the graphs follow the pointer, the keyboard and the chosen month", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
  const marked = page.locator(".graph .marked");
  const all = (name: string) => [name, name, name];
  await expect(marked).toHaveText(all("December"));
  // Wealth, balance and available money in three currencies.
  await expect(page.locator(".strip")).toHaveCount(9);

  const plot = (await page.locator(".strip .plot").first().boundingBox())!;
  await page.mouse.move(plot.x + (plot.width * 5.5) / 12, plot.y + plot.height / 2);
  await expect(marked).toHaveText(all("June"));
  expect(await readouts(page, "wealth")).toEqual([
    "-€94,320.00 €0.00 in the month",
    "$0.00 $0.00 in the month",
    "₽59,000 ₽0 in the month",
  ]);
  const left = await page
    .locator(".strip .marker")
    .evaluateAll((all) => all.map((marker) => (marker as HTMLElement).style.left));
  expect(new Set(left).size).toBe(1);
  // The pointer over another graph moves all of them too.
  const other = (await page.locator('.strip[data-kind="funds"] .plot').first().boundingBox())!;
  await page.mouse.move(other.x + (other.width * 1.5) / 12, other.y + 10);
  await expect(marked).toHaveText(all("February"));
  expect(await readouts(page, "funds")).toEqual([
    "€5,680.00 -€650.00 in the month",
    "$0.00 $0.00 in the month",
    "₽59,000 +₽59,000 in the month",
  ]);
  await page.mouse.move(10, 10);
  await expect(marked).toHaveText(all("December"));

  const slider = page.getByRole("slider", { name: "Month in the graphs" });
  await slider.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(marked).toHaveText(all("November"));
  await page.keyboard.press("Home");
  await expect(slider).toHaveAttribute(
    "aria-valuetext",
    /^January: wealth -€93,670.00, wealth \$0.00, wealth ₽0, income €3,000.00, costs -€550.00, left €2,450.00, available €6,330.00/,
  );
  await slider.blur();

  await page.locator(".year-table").getByRole("button", { name: "March" }).click();
  await expect(page).toHaveURL(/detail=03/);
  await expect(marked).toHaveText(all("March"));
  // The month is lower on the page, so choosing it leads there.
  const title = page.locator(".part h2");
  await expect(title).toHaveText("March");
  await expect(title).toBeFocused();
  await expect(title).toBeInViewport();
  await expect(page.locator(".year-table tr[aria-current] th")).toHaveText("March");
  if (process.env.SHOTS) {
    for (const width of [1920, 1440, 1024, 360]) {
      await page.setViewportSize({ width, height: 900 });
      await page.screenshot({ path: `${process.env.SHOTS}/normal-${width}.png`, fullPage: true });
    }
  }
});

test("borrowed rubles, chosen with the keyboard", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-15T12:00:00"));
  await login(page);
  const loan = await post(page, "/accounts", {
    name: "Family loan",
    currency: "RUB",
    type: "tracking",
    openingBalance: "0.00",
    openingDate: "2025-11-01",
  });
  const all: { id: number; name: string }[] = await send(page, "GET", "/accounts", undefined);
  const rubles = all.find((account) => account.name === "Rubles")!;
  await post(page, "/transfers", {
    from: { accountId: loan.id, amount: "100000.00", date: "2026-12-10" },
    to: { accountId: rubles.id, amount: "100000.00", date: "2026-12-10" },
  });
  await page.goto(`${URL}/?year=2026&detail=11`);
  await page.getByRole("button", { name: "Nov", exact: true }).focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.locator(".part h2")).toHaveText("December, so far");
  await expect(page).toHaveURL(/detail=12/);
  expect(await flow(page, "RUB")).toEqual([
    "Income ₽0",
    "Costs ₽0",
    "Left ₽0",
    "Borrowed: Family loan ₽100,000",
    "Available changed by +₽100,000",
  ]);
  const section = "Why wealth changed in December";
  expect(await why(page, section, "RUB")).toEqual(["₽0 ₽59,000 ₽59,000"]);
  await expect(page.getByRole("region", { name: section })).toContainText(
    "₽100,000 borrowed from Family loan is not in this change",
  );
  const wealth = page.getByRole("region", { name: "Wealth now" }).locator(".sums .money");
  await expect(wealth).toHaveText(["-€94,407.40", "$0.00", "₽59,000"]);
  if (process.env.SHOTS) {
    for (const width of [1920, 1440, 1024, 360]) {
      await page.setViewportSize({ width, height: 900 });
      await page.screenshot({ path: `${process.env.SHOTS}/borrowed-${width}.png`, fullPage: true });
    }
  }
});

test("on a phone only the tables scroll", async ({ page }) => {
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

  for (const width of [1920, 1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${URL}/?year=2026&detail=07`);
    await page.locator(".strip").first().waitFor();
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${width}`).toBe(width);
    const top = (selector: string) =>
      page.locator(selector).evaluateAll((all) =>
        all.map((element) => Math.round(element.getBoundingClientRect().top)),
      );
    // Each name of a month is below its part of the graph, and none touches the next.
    const names = await page.locator(".strip").first().evaluate((strip) => {
      const plot = strip.querySelector(".plot")!.getBoundingClientRect();
      return [...strip.querySelectorAll(".ticks span")]
        .map((name, index) => ({ box: name.getBoundingClientRect(), index, name }))
        .filter(({ name }) => getComputedStyle(name).visibility === "visible")
        .map(({ box, index }) => ({
          left: box.left,
          right: box.right,
          off: Math.abs((box.left + box.right) / 2 - plot.left - ((index + 0.5) / 12) * plot.width),
        }));
    });
    expect(names.length).toBeGreaterThanOrEqual(6);
    for (const [index, name] of names.entries()) {
      expect(name.off, `month ${index} at ${width}`).toBeLessThan(2);
      if (index > 0) expect(name.left).toBeGreaterThan(names[index - 1]!.right);
    }
    const tables = page.locator(".by-account");
    expect(await tables.evaluateAll((all) => all.map((t) => (t as HTMLDetailsElement).open))).toEqual(
      [width >= 1600, false],
    );
    // Three currencies under each other: the wealth, and its changes in the month and the year.
    expect(new Set(await top("[aria-labelledby=now-wealth] .money")).size).toBe(9);
    // The graphs are beside each other when there is room.
    expect(new Set(await top(".graph")).size, `graphs at ${width}`).toBe(width < 1024 ? 3 : 1);
    expect(new Set(await top(".now > section")).size).toBe(width < 768 ? 4 : 1);
    if (process.env.SHOTS) {
      await page.screenshot({
        path: `${process.env.SHOTS}/dashboard-${width}.png`,
        fullPage: true,
      });
    }
  }

  // The dashboard fills a wide window, and other pages keep their width.
  const main = () => page.locator("main").evaluate((main) => main.getBoundingClientRect().width);
  await page.setViewportSize({ width: 1920, height: 900 });
  expect(await main()).toBeGreaterThan(1880);
  await page.goto(`${URL}/settings`);
  await page.getByRole("heading", { level: 1 }).waitFor();
  expect(await main()).toBe(1240);
  await page.setViewportSize({ width: 360, height: 900 });
  await page.goto(`${URL}/?year=2026&detail=07`);
  await page.locator(".strip").first().waitFor();

  // Scroll the table to the last column: the names of the months stay, the page does not move.
  const frame = page.getByRole("region", { name: "Cash flow by month" }).locator(".scroll");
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
