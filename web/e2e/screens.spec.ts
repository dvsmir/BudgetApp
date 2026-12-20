import { expect, type Page, test } from "@playwright/test";
import { addAccount, clean, login, post, save, side, startEmpty, URL } from "./container";

test.beforeAll(startEmpty);
test.afterAll(clean);
test.beforeEach(({ page }) => login(page));

const balance = (page: Page, name: string) => page.getByRole("link", { name });

test("accounts: add, change, update the value and archive", async ({ page }) => {
  await addAccount(page, { name: "Flat", type: "tracking", opening: "200 000" });
  await expect(balance(page, "Flat")).toContainText("€200,000.00");

  await balance(page, "Flat").click();
  await page.getByLabel("Opening balance").fill("201000,5");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(balance(page, "Flat")).toContainText("€201,000.50");

  await balance(page, "Flat").click();
  await page.getByLabel("Worth now").fill("215000");
  await page.getByRole("button", { name: "Update value" }).click();
  await expect(page.locator(".title")).toContainText("€215,000.00");
  // Now the account is used, so it cannot be deleted. Its value update can.
  await expect(page.getByLabel("Currency")).toBeDisabled();
  const details = page.locator("form", { has: page.getByLabel("Currency") });
  await expect(details.getByRole("button", { name: "Delete" })).toHaveCount(0);
  const updates = page.getByRole("region", { name: "Value updates" });
  await expect(updates.getByRole("button", { name: "Delete" })).toHaveCount(1);

  await page.getByRole("link", { name: "Show its transactions" }).click();
  await expect(page.getByRole("link", { name: /Value update/ })).toContainText("+€13,999.50");
  await page.getByRole("button", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByRole("link", { name: /Value update/ })).toHaveCount(0);

  await page.goto(`${URL}/accounts`);
  await expect(balance(page, "Flat")).toContainText("€201,000.50");
  await balance(page, "Flat").click();
  await page.getByRole("button", { name: "Archive" }).click();
  await expect(page.getByRole("button", { name: "Restore" })).toBeVisible();
  await page.goto(`${URL}/accounts`);
  await expect(page.getByRole("region", { name: "Archived" })).toContainText("Flat");
  await balance(page, "Flat").click();
  await page.getByRole("button", { name: "Restore" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(balance(page, "Flat")).toHaveCount(0);
});

test("categories and tags: add, rename, archive, and the message for one in use", async ({
  page,
}) => {
  const account = await post(page, "/accounts", {
    name: "Names",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2026-01-01",
  });
  for (const list of ["Expenses", "Income", "Projects"]) {
    await page.goto(`${URL}/${list === "Projects" ? "tags" : "categories"}`);
    const region = page.getByRole("region", { name: list });
    const add = region.getByRole("textbox", { name: /^New .*(category|tag)/ });
    await add.fill("Gifts");
    await add.press("Enter");
    await region.getByRole("button", { name: "Edit Gifts" }).click();
    await region.getByRole("textbox", { name: /^Name of/ }).fill("Presents");
    await region.getByRole("button", { name: "Save" }).click();
    await expect(region.getByRole("button", { name: "Edit Presents" })).toBeVisible();

    await add.fill("presents");
    await add.press("Enter");
    await expect(region.getByRole("alert")).toContainText(/already/);

    await region.getByRole("button", { name: "Archive Presents" }).click();
    await region.getByText("Archived (1)").click();
    await region.getByRole("button", { name: "Restore Presents" }).click();
    await expect(region.getByText("Archived (1)")).toHaveCount(0);
  }

  const get = async (path: string) => (await page.request.get(`${URL}/api/v1${path}`)).json();
  const category = (await get("/categories")).find((c: any) => c.type === "expense");
  const tag = (await get("/tags"))[0];
  await post(page, "/transactions", {
    accountId: account.id,
    date: "2026-12-01",
    amount: "-5.00",
    lines: [{ type: "expense", amount: "5.00", categoryId: category.id, tagIds: [tag.id] }],
  });
  for (const [path, list] of [
    ["categories", "Expenses"],
    ["tags", "Projects"],
  ]) {
    await page.goto(`${URL}/${path}`);
    const region = page.getByRole("region", { name: list });
    await region.getByRole("button", { name: "Delete" }).click();
    await region.getByRole("button", { name: "Delete" }).click();
    await expect(region.getByRole("alert")).toContainText(/archive/i);
    await expect(region.getByRole("button", { name: "Edit Presents" })).toBeVisible();
  }
});

test("transfers: one currency, with a category, and to a tracking account", async ({ page }) => {
  await addAccount(page, { name: "Daily", opening: "500" });
  await addAccount(page, { name: "Savings", opening: "0" });
  await addAccount(page, { name: "Dollars", currency: "USD", opening: "0" });
  await addAccount(page, { name: "Car", type: "tracking", opening: "0" });
  const { id } = await post(page, "/categories", { type: "expense", name: "Reserve" });
  const category = page.getByLabel("Category of this money");

  await page.goto(`${URL}/transfers/new`);
  await page.getByLabel("From account").selectOption({ label: "Daily (EUR)" });
  await page.getByLabel("To account").selectOption({ label: "Savings (EUR)" });
  await side(page).getByLabel("Amount").fill("100");
  await expect(category).toHaveCount(0);
  await save(page);
  await page.getByRole("link", { name: /Transfer to Savings/ }).waitFor();

  await page.goto(`${URL}/transfers/new`);
  await page.getByLabel("From account").selectOption({ label: "Daily (EUR)" });
  await page.getByLabel("To account").selectOption({ label: "Car (EUR)" });
  await side(page).getByLabel("Amount").fill("50");
  await category.selectOption(String(id));
  await save(page);
  await expect(page.getByRole("link", { name: /Transfer to Car/ })).toContainText("Reserve");

  // The second account changes, and with it the currency and the amounts.
  await page.getByRole("link", { name: /Transfer to Savings/ }).click();
  await page.getByLabel("To account").selectOption({ label: "Dollars (USD)" });
  await page.getByLabel("Amount received").fill("110");
  await save(page);
  await page.getByRole("link", { name: /Transfer to Dollars/ }).click();
  await expect(page.getByText(/^Rate: 1\.10* USD per EUR$/)).toBeVisible();

  await page.goto(`${URL}/accounts`);
  await expect(balance(page, "Daily")).toContainText("€350.00");
  await expect(balance(page, "Savings")).toContainText("€0.00");
  await expect(balance(page, "Dollars")).toContainText("$110.00");
  await expect(balance(page, "Car")).toContainText("€50.00");

  await page.goto(`${URL}/transactions`);
  await page
    .getByRole("link", { name: /Transfer from Daily/ })
    .first()
    .click();
  await page.getByRole("button", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Delete" }).click();
  await side(page).waitFor({ state: "detached" });
});

test("transactions: filters, totals and loading more", async ({ page }) => {
  const account = await post(page, "/accounts", {
    name: "Busy",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2025-01-01",
  });
  const category = await post(page, "/categories", { type: "expense", name: "Snacks" });
  const tag = await post(page, "/tags", { name: "Trip" });
  for (let i = 1; i <= 130; i++) {
    await post(page, "/transactions", {
      accountId: account.id,
      date: i <= 120 ? "2025-03-10" : "2025-04-10",
      amount: "-1.00",
      payee: `Shop ${i}`,
      lines: [
        {
          type: "expense",
          amount: "1.00",
          categoryId: category.id,
          tagIds: i % 2 ? [tag.id] : [],
        },
      ],
    });
  }
  await page.goto(`${URL}/transactions`);
  await page.getByText("Filter", { exact: true }).click();
  await page.locator(".filters").getByLabel("Account").selectOption({ label: "Busy" });
  const spending = page.getByRole("table", { name: "Totals" }).getByRole("row", { name: "EUR" });
  await expect(spending).toContainText("€130.00");

  // Scrolling down loads the rest.
  const shops = page.getByRole("link", { name: /Shop \d+/ });
  await expect(async () => {
    await page.mouse.wheel(0, 20_000);
    expect(await shops.count()).toBe(130);
  }).toPass();
  const names = await shops.locator(".name").allInnerTexts();
  expect(new Set(names).size).toBe(130);
  await expect(page.getByRole("button", { name: /Load/ })).toHaveCount(0);

  await page.getByLabel("Tag").selectOption({ label: "Trip" });
  await page.getByLabel("To date").fill("2025-03-31");
  await expect(spending).toContainText("€60.00");
  await expect(page.getByText("Filter (3)")).toBeVisible();

  // The filter is still there after looking at a transaction.
  await shops.first().click();
  await page.getByRole("heading", { name: "Change transaction" }).waitFor();
  await page.goBack();
  await expect(spending).toContainText("€60.00");
  await page.getByRole("button", { name: "Show all" }).click();
  await expect(spending).not.toContainText("€60.00");
});

test("the other person sees who added a transaction", async ({ page, browser }) => {
  const other = await browser.newContext({ ignoreHTTPSErrors: true, locale: "en-GB" });
  const boris = await other.newPage();
  await login(boris, "boris");
  const account = await post(page, "/accounts", {
    name: "Shared",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2026-01-01",
  });
  const category = await post(page, "/categories", { type: "income", name: "Interest" });
  await post(page, "/transactions", {
    accountId: account.id,
    date: "2026-12-12",
    amount: "7.00",
    payee: "Bank interest",
    lines: [{ type: "income", amount: "7.00", categoryId: category.id }],
  });
  await boris.goto(`${URL}/transactions`);
  await boris.getByRole("link", { name: /Bank interest/ }).click();
  await expect(boris.locator(".side")).toContainText("Added by anna");
  await other.close();
});
