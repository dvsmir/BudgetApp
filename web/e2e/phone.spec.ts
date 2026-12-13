import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, startEmpty, URL } from "./container";

test.use({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true });
test.beforeAll(startEmpty);
test.afterAll(clean);

/** Everything stays inside the width of the screen. */
async function fits(page: Page) {
  const { wide, width } = await page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const wide = [...document.querySelectorAll("body *")]
      .filter((element) => element.getBoundingClientRect().right > width + 1)
      .map((element) => `${element.tagName} ${element.className} ${element.textContent}`);
    return { wide: wide.slice(0, 5), width: document.documentElement.scrollWidth };
  });
  expect(wide, page.url()).toEqual([]);
  expect(width, page.url()).toBe(360);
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
  await page.getByRole("link", { name: "Add", exact: true }).tap();
  await page.getByLabel("Amount").fill("12,50");
  await page.getByLabel("Account").selectOption({ label: "Cash (EUR)" });
  await page.getByLabel("Category", { exact: true }).selectOption({ label: "Food" });
  await fits(page);
  await page.getByRole("button", { name: "Save" }).tap();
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

  for (const path of [
    "/",
    `/?account=${bank.id}&category=${category.id}&tag=${tag.id}`,
    "/transactions/new",
    `/transactions/${split.id}`,
    "/transfers/new",
    `/transfers/${transfer.id}`,
    "/accounts",
    "/accounts/new",
    `/accounts/${bank.id}`,
    `/accounts/${asset.id}`,
    "/categories",
    "/tags",
  ]) {
    await page.goto(URL + path);
    await page.locator("main h1").waitFor();
    await fits(page);
  }
  // Forms and questions that open inside a screen.
  await page.goto(`${URL}/tags`);
  await page.getByRole("button", { name: "Delete" }).tap();
  await fits(page);
  await page.getByRole("button", { name: "Cancel" }).tap();
  await page.getByRole("button", { name: /^Rename/ }).tap();
  await fits(page);
  await page.goto(`${URL}/transactions/new`);
  await page.getByRole("button", { name: "New category" }).tap();
  await page.getByRole("button", { name: "New tag" }).tap();
  await fits(page);
});
