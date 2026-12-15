import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, settings, side, startEmpty, URL } from "./container";

// A device that prefers light colors, with a screen as wide as the one of a computer.
test.use({ viewport: { width: 1440, height: 900 }, colorScheme: "light" });
test.beforeAll(startEmpty);
test.afterAll(clean);

const account = (page: Page, name: string, currency: string, openingBalance: string) =>
  post(page, "/accounts", {
    name,
    currency,
    type: "onBudget",
    openingBalance,
    openingDate: "2026-01-01",
  });

test("the settings menu closes by itself and returns the keyboard", async ({ page }) => {
  await login(page);
  const button = page.getByRole("button", { name: "Settings" });
  const menu = page.locator("#settings");
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(menu).toBeVisible();
  await expect(menu).toContainText("anna");
  await page.keyboard.press("Tab");
  await expect(menu.getByRole("link", { name: "Accounts" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await expect(button).toBeFocused();

  await button.click();
  await page.mouse.click(300, 700);
  await expect(menu).toBeHidden();

  await settings(page, "Categories");
  await expect(page.getByRole("heading", { name: "Categories" })).toBeVisible();
  await expect(menu).toBeHidden();
  await expect(button).toHaveAttribute("aria-current", "true");
});

test("the app is dark and uses only its own fonts", async ({ page }) => {
  const elsewhere: string[] = [];
  page.on("request", (request) => {
    if (!request.url().startsWith(URL) && !request.url().startsWith("data:")) {
      elsewhere.push(request.url());
    }
  });
  await login(page);
  await account(page, "Карта", "RUB", "1000.00");
  await page.goto(`${URL}/accounts`);
  const row = page.getByRole("link", { name: "Карта" });
  await expect(row).toContainText("₽1,000.00");
  // What the browser really painted, not only what the styles ask for.
  const session = await page.context().newCDPSession(page);
  await session.send("DOM.enable");
  await session.send("CSS.enable");
  const { root } = await session.send("DOM.getDocument");
  for (const [selector, font] of [
    ["a.row .name", /^Inter/],
    ["a.row .money", /^JetBrains Mono/],
  ] as const) {
    const { nodeId } = await session.send("DOM.querySelector", { nodeId: root.nodeId, selector });
    const { fonts } = await session.send("CSS.getPlatformFontsForNode", { nodeId });
    expect(fonts.length).toBeGreaterThan(0);
    for (const found of fonts) {
      expect(found.isCustomFont, `${selector}: ${found.familyName}`).toBe(true);
      expect(found.familyName).toMatch(font);
    }
  }
  expect(elsewhere).toEqual([]);

  for (const path of ["/transactions/new", "/budget", "/accounts/new"]) {
    await page.goto(URL + path);
    await page.locator("main :is(input, select)").first().waitFor();
    const schemes = await page
      .locator("html, main input, main select")
      .evaluateAll((all) => all.map((element) => getComputedStyle(element).colorScheme));
    expect(new Set(schemes), path).toEqual(new Set(["dark"]));
    const bright = await page.locator("body *").evaluateAll((all) =>
      all.flatMap((element) => {
        const color = getComputedStyle(element).backgroundColor;
        const [red, green, blue, alpha = 1] = color.match(/[\d.]+/g)!.map(Number);
        // The main button is the only bright area.
        const isBright = alpha > 0 && red! + green! + blue! > 300;
        return isBright && !element.matches(".primary") ? [element.outerHTML.slice(0, 100)] : [];
      }),
    );
    expect(bright, path).toEqual([]);
  }
});

test("a form is beside the list, which stays where it is", async ({ page }) => {
  await login(page);
  const main = await account(page, "Main", "EUR", "0.00");
  await account(page, "Cash", "EUR", "0.00");
  const food = await post(page, "/categories", { type: "expense", name: "Food" });
  for (let i = 1; i <= 60; i++) {
    await post(page, "/transactions", {
      accountId: main.id,
      date: "2026-03-10",
      amount: "-2.00",
      payee: `Shop ${i}`,
      lines: [{ type: "expense", amount: "2.00", categoryId: food.id }],
    });
  }
  const filtered = `/transactions?account=${main.id}`;
  await page.goto(URL + filtered);
  const entry = page.getByRole("link", { name: /Shop 25 / });
  await entry.scrollIntoViewIfNeeded();
  const place = async () => ({
    scroll: await page.evaluate(() => scrollY),
    top: (await entry.boundingBox())!.y,
  });
  const before = await place();
  expect(before.scroll).toBeGreaterThan(300);
  await entry.click();
  const form = side(page);
  await expect(form.getByLabel("Amount")).toHaveValue("2.00");
  await expect(form).toBeInViewport({ ratio: 0.9 });
  expect(Math.abs((await place()).top - before.top)).toBeLessThan(2);
  expect((await form.boundingBox())!.x).toBeGreaterThan(
    (await entry.boundingBox())!.x + (await entry.boundingBox())!.width,
  );
  expect(page.url()).toContain(`?account=${main.id}`);
  await form.getByRole("link", { name: "Close" }).click();
  expect(Math.abs((await place()).top - before.top)).toBeLessThan(2);

  // Adding with a filter: the list and the totals follow, and the form is ready for the next one.
  await page.goto(URL + filtered);
  await page.getByRole("link", { name: "Add", exact: true }).click();
  const total = page.getByRole("table", { name: "Totals" }).getByRole("row", { name: "EUR" });
  await expect(total).toContainText("€120.00");
  await form.getByLabel("Amount").fill("12.50");
  await form.getByLabel("Account").selectOption({ label: "Main (EUR)" });
  await form.getByLabel("Category", { exact: true }).selectOption({ label: "Food" });
  await form.getByLabel("Shop or person").fill("Пятёрочка");
  await form.getByLabel("Shop or person").press("Enter");
  await expect(total).toContainText("€132.50");
  await expect(page.getByRole("link", { name: /Пятёрочка/ })).toContainText("-€12.50");
  const saved = page.getByRole("status", { name: "Saved" });
  await expect(saved).toHaveText("Expense of €12.50 in Main saved.");
  await expect(form.getByLabel("Amount")).toBeFocused();
  await expect(form.getByLabel("Amount")).toHaveValue("");

  // One that the filter does not show. Going back asks, because it is not saved yet.
  await form.getByLabel("Amount").fill("3");
  await page.goBack();
  await form.getByRole("button", { name: "Keep" }).click();
  expect(page.url()).toContain(`/transactions/new?account=${main.id}`);
  await expect(form.getByLabel("Amount")).toHaveValue("3");
  await form.getByLabel("Account").selectOption({ label: "Cash (EUR)" });
  await form.getByLabel("Category", { exact: true }).selectOption({ label: "Food" });
  await form.getByRole("button", { name: "Save and close" }).click();
  await expect(saved).toHaveText("Expense of €3.00 in Cash saved.");
  await expect(total).toContainText("€132.50");
  expect(page.url()).toContain(`?account=${main.id}`);

  // The search finds it in any case, also together with a type.
  await page.goto(`${URL}/transactions`);
  await page.getByRole("searchbox").fill("ПЯТЁР");
  await expect(page.locator("a.entry")).toHaveCount(1);
  await expect(total).toContainText("€12.50");
  await page.getByRole("button", { name: "Income" }).click();
  await expect(page.locator("a.entry")).toHaveCount(0);
  await page.getByRole("button", { name: "Expenses" }).click();
  await expect(page.locator("a.entry")).toHaveCount(1);
});

test("a row has its amounts in one column", async ({ page }) => {
  await login(page);
  const bank = await account(page, "Bank", "EUR", "500.00");
  const other = await account(page, "Safe", "EUR", "0.00");
  const ids: number[] = [];
  for (const name of ["Bread", "Paint", "Plants"]) {
    ids.push((await post(page, "/categories", { type: "expense", name })).id);
  }
  await post(page, "/transactions", {
    accountId: bank.id,
    date: "2026-12-02",
    amount: "-87.40",
    payee: "Globus",
    note: "for the party",
    lines: [
      { type: "expense", amount: "60.00", categoryId: ids[0] },
      { type: "expense", amount: "20.00", categoryId: ids[1] },
      { type: "expense", amount: "7.40", categoryId: ids[2] },
    ],
  });
  await post(page, "/transfers", {
    from: { accountId: bank.id, amount: "10.00", date: "2026-12-03" },
    to: { accountId: other.id, amount: "10.00", date: "2026-12-03" },
  });
  await page.goto(`${URL}/transactions?account=${bank.id}`);
  const receipt = page.getByRole("link", { name: /Globus/ });
  await expect(receipt.locator(".line")).toHaveText([
    "Bread €60.00",
    "Paint €20.00",
    "Plants €7.40",
  ]);
  await expect(receipt.locator(".notes")).toHaveText("for the party");
  await expect(receipt).not.toContainText("anna");
  const opening = page.getByRole("link", { name: /Opening balance/ });
  const transfer = page.getByRole("link", { name: /Transfer to Safe/ });
  const rights = await Promise.all(
    [receipt, transfer, opening].map(async (row) => {
      const box = (await row.locator("> .money").boundingBox())!;
      return Math.round(box.x + box.width);
    }),
  );
  expect(new Set(rights).size).toBe(1);
  await opening.click();
  await expect(page.getByRole("heading", { name: "Bank" })).toBeVisible();
});

test("a month is planned with the keyboard", async ({ page }) => {
  await login(page);
  await send(page, "PUT", "/budget/first-month", { month: "2026-12", expected: null });
  await page.goto(`${URL}/budget?month=2026-12&currency=EUR`);
  const ready = page.locator(".summary dd").first();
  const amount = async () => Number((await ready.innerText()).replace(/[^\d.-]/g, ""));
  await page.getByLabel("Assign to Bread").click();
  const before = await amount();
  await page.keyboard.type("400");
  await page.keyboard.press("Enter");
  // The next field is the next category in the table.
  await page.keyboard.type("120");
  await page.keyboard.press("Enter");
  await expect.poll(amount).toBeCloseTo(before - 520, 2);
  await page.reload();
  await expect(page.getByLabel("Assign to Bread")).toHaveValue("€400.00");
  const values = await page
    .locator("input.assigned")
    .evaluateAll((all) => all.map((field) => (field as HTMLInputElement).value));
  expect(values.filter(Boolean)).toEqual(["€400.00", "€120.00"]);
});
