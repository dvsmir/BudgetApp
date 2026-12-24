import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, save, send, side, startEmpty, URL } from "./container";

test.use({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true });
test.beforeAll(startEmpty);
test.afterAll(clean);

/** Everything stays inside the width of the screen. Only the table of months may scroll. */
async function fits(page: Page, screen = 360) {
  const { wide, width } = await page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const wide = [...document.querySelectorAll("body *")]
      .filter((element) => !element.parentElement?.closest(".scroll"))
      .filter((element) => element.getBoundingClientRect().right > width + 1)
      .map((element) => `${element.tagName} ${element.className} ${element.textContent}`);
    return { wide: wide.slice(0, 5), width: document.documentElement.scrollWidth };
  });
  expect(wide, `${page.url()} at ${screen}`).toEqual([]);
  expect(width, `${page.url()} at ${screen}`).toBe(screen);
}

test("an expense in a shop needs an amount, an account and a category", async ({ page }) => {
  await login(page);
  for (const name of ["Cash", "Card"]) {
    await post(page, "/accounts", {
      name,
      currency: "EUR",
      type: "onBudget",
      openingBalance: "100.00",
      openingDate: "2026-01-01",
    });
  }
  await post(page, "/categories", { type: "expense", name: "Food" });
  await page.goto(URL);
  await page.getByRole("link", { name: "Transactions", exact: true }).tap();
  await page.getByRole("link", { name: "Add", exact: true }).tap();
  const form = side(page);
  await form.getByLabel("Amount").fill("12,50");
  await form.getByLabel("Account").selectOption({ label: "Cash (EUR)" });
  await form.getByLabel("Category", { exact: true }).selectOption({ label: "Food" });
  await fits(page);
  await save(page);
  const now = new Date();
  const today = now.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });
  const day = page.getByRole("region", { name: today });
  await expect(day.getByRole("link", { name: /Food/ })).toContainText("-€12.50");
});

test("no screen scrolls sideways, also with long names and large amounts", async ({ page }) => {
  await page.goto(URL);
  await page.getByRole("button", { name: "Log in" }).waitFor();
  await fits(page);
  await login(page);
  const long = "Hausratversicherungsgesellschaft and everything else at home";
  const account = (name: string, currency: string, type: string) =>
    post(page, "/accounts", {
      name,
      currency,
      type,
      openingBalance: "123456789.99",
      openingDate: "2026-01-01",
    });
  const bank = await account(long, "EUR", "onBudget");
  const rubles = await account(`${long} in rubles`, "RUB", "onBudget");
  const asset = await account(`${long} as an asset`, "EUR", "tracking");
  const category = await post(page, "/categories", { type: "expense", name: long });
  await post(page, "/categories", { type: "income", name: long });
  const tag = await post(page, "/tags", { name: long });
  const line = { type: "expense", categoryId: category.id, tagIds: [tag.id], note: long };
  const split = await post(page, "/transactions", {
    accountId: rubles.id,
    date: "2026-12-12",
    amount: "-12345678.90",
    payee: long,
    note: long,
    lines: [
      { ...line, amount: "12345678.00" },
      { ...line, amount: "0.90" },
    ],
  });
  const transfer = await post(page, "/transfers", {
    from: { accountId: bank.id, amount: "1000000.00", date: "2026-12-12" },
    to: { accountId: rubles.id, amount: "95000000.00", date: "2026-12-12" },
    categoryId: category.id,
    note: long,
  });

  const group = await post(page, "/category-groups", { name: long });
  const grouped = await post(page, "/categories", {
    type: "expense",
    name: `${long} too`,
    groupId: group.id,
  });
  // Without a first month, the budget asks for one.
  await page.goto(`${URL}/budget`);
  await page.getByLabel("First month").waitFor();
  await fits(page);
  await send(page, "PUT", "/budget/first-month", { month: "2026-12", expected: null });
  for (const [categoryId, currency, amount] of [
    [category.id, "EUR", "98765432.10"],
    [grouped.id, "EUR", "123456789012.34"],
    [grouped.id, "RUB", "-123456789012.34"],
  ]) {
    const body = { categoryId, currency, month: "2026-12", amount, expected: "0" };
    await send(page, "PUT", "/budget/assignments", body);
  }

  const pages = [
    "/",
    "/?year=2026&detail=12",
    "/trends",
    "/budget?month=2026-12",
    "/budget?month=2027-01",
    "/budget?month=2026-12&currency=RUB",
    "/transactions",
    `/transactions?currency=EUR&account=${bank.id}&category=${category.id}&tag=${tag.id}`,
    "/transactions/new",
    `/transactions/${split.id}`,
    "/transfers/new",
    `/transfers/${transfer.id}`,
    "/settings",
    "/accounts/new",
    `/accounts/${bank.id}`,
    `/accounts/${asset.id}`,
  ];
  for (const screen of [1440, 1024, 360]) {
    await page.setViewportSize({ width: screen, height: 740 });
    for (const path of pages) {
      await page.goto(URL + path);
      await page.locator("main :is(h1, .side form)").filter({ visible: true }).first().waitFor();
      await fits(page, screen);
    }
    if (screen > 360) {
      // A category beside the table.
      await page.goto(`${URL}/budget?month=2026-12`);
      await page.locator(".budget .name button").first().click();
      await page.locator(".side form").waitFor();
      await fits(page, screen);
    }
  }
  // Forms and questions that open inside a screen.
  await page.goto(`${URL}/budget?month=2027-01&currency=RUB`);
  await page.getByRole("button", { name: /^Assigned to/ }).first().tap();
  await fits(page);
  await page.getByRole("button", { name: /^Cover/ }).first().tap();
  await page.getByLabel("Amount to move").waitFor();
  await fits(page);
  await page.goto(`${URL}/budget?month=2027-01`);
  await page.getByRole("button", { name: /^Copy/ }).tap();
  await fits(page);
  await page.getByText(/^Budget start/).tap();
  await fits(page);
  await page.goto(`${URL}/settings`);
  await page.getByRole("button", { name: /^Edit/ }).first().tap();
  await fits(page);
  const tags = page.getByRole("region", { name: "Tags" });
  await tags.getByRole("button", { name: "Delete" }).tap();
  await fits(page);
  await tags.getByRole("button", { name: "Cancel" }).tap();
  await tags.getByRole("button", { name: /^Edit/ }).tap();
  await fits(page);
  await page.goto(`${URL}/transactions/new`);
  await page.getByRole("button", { name: "New category" }).tap();
  await page.getByRole("button", { name: "New tag" }).tap();
  await fits(page);
});

test("the menu is on one line", async ({ page }) => {
  await login(page);
  const places = page.getByRole("navigation").locator(".place");
  await expect(places).toHaveText([
    "Dashboard",
    "Budget",
    "Transactions",
    "Deductions",
    "Trends",
    "Settings",
  ]);
  // On both sides of each width at which the menu changes.
  for (const width of [360, 416, 420, 528, 536, 768]) {
    await page.setViewportSize({ width, height: 740 });
    const boxes = await places.evaluateAll((all) =>
      all.map((place) => {
        const { top, left, right } = place.getBoundingClientRect();
        return { top, left, right };
      }),
    );
    expect(new Set(boxes.map((box) => box.top)).size, `${width}`).toBe(1);
    boxes.slice(1).forEach((box, index) => {
      expect(box.left, `${width}`).toBeGreaterThanOrEqual(boxes[index]!.right + 4);
    });
    expect(boxes.at(-1)!.right, `${width}`).toBeLessThanOrEqual(width);
    const scrolled = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(scrolled, `${width}`).toBe(width);
    // Below 26rem it is a symbol with the same name.
    const settings = page.getByRole("navigation").getByRole("link", { name: "Settings" });
    await expect(settings).toBeVisible();
    await expect(settings.locator("svg")).toBeVisible({ visible: width <= 416 });
  }
  await page.setViewportSize({ width: 360, height: 740 });
  await page.getByRole("navigation").getByRole("link", { name: "Settings" }).tap();
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
});

test("a list returns to its place when the form over it closes", async ({ page }) => {
  await login(page);
  const account = await post(page, "/accounts", {
    name: "Long",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2025-01-01",
  });
  const { id } = await post(page, "/categories", { type: "expense", name: "Parking" });
  for (let i = 1; i <= 30; i++) {
    await post(page, "/transactions", {
      accountId: account.id,
      date: "2025-02-03",
      amount: "-1.00",
      payee: `Garage ${i}`,
      lines: [{ type: "expense", amount: "1.00", categoryId: id }],
    });
  }
  await page.goto(`${URL}/transactions?category=${id}`);
  const entry = page.getByRole("link", { name: /Garage 4 / });
  await entry.scrollIntoViewIfNeeded();
  const before = await page.evaluate(() => scrollY);
  expect(before).toBeGreaterThan(500);
  for (const leave of ["Close", "back"]) {
    await entry.tap();
    await side(page).getByLabel("Amount").waitFor();
    await expect(entry).toBeHidden();
    expect(await page.evaluate(() => scrollY)).toBe(0);
    if (leave === "back") {
      await page.goBack();
    } else {
      await side(page).getByRole("link", { name: "Close" }).tap();
    }
    await expect(entry).toBeInViewport();
    expect(await page.evaluate(() => scrollY)).toBe(before);
    expect(page.url()).toContain(`/transactions?category=${id}`);
  }
});

test("text fields are large enough that an iPhone does not zoom in", async ({ page }) => {
  await login(page);
  for (const path of ["/transactions/new", "/transfers/new", "/accounts/new", "/settings"]) {
    await page.goto(URL + path);
    const fields = page.locator("main").locator("input:not([type=radio], [type=checkbox]), select");
    await fields.filter({ visible: true }).first().waitFor();
    const sizes = await fields.evaluateAll((all) =>
      all.map((field) => parseFloat(getComputedStyle(field).fontSize)),
    );
    expect(Math.min(...sizes), path).toBeGreaterThanOrEqual(16);
  }
});
