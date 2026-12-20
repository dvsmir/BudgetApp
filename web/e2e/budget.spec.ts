import { expect, type Page, test } from "@playwright/test";
import { clean, login, openAdd, post, save, side, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);

/** A month counted from the current one, as `2026-12` and as the screens show it. */
function month(offset: number) {
  const now = new Date();
  const first = new Date(Date.UTC(now.getFullYear(), now.getMonth() + offset, 1));
  const format = (options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat("en-GB", { ...options, timeZone: "UTC" }).format(first);
  return {
    id: first.toISOString().slice(0, 7),
    name: format({ month: "long" }),
    full: format({ month: "long", year: "numeric" }),
  };
}
const [last, current, next] = [month(-1), month(0), month(1)];

const account = (page: Page, name: string, currency: string, openingBalance: string) =>
  post(page, "/accounts", {
    name,
    currency,
    type: "onBudget",
    openingBalance,
    openingDate: `${last.id}-01`,
  });
const category = async (page: Page, name: string, type = "expense"): Promise<number> =>
  (await post(page, "/categories", { type, name })).id;

const summary = (page: Page, label: string) =>
  page.locator(".summary > div").filter({ hasText: label }).locator("dd");
const ready = (page: Page) => summary(page, "Ready to assign");
const assigned = (page: Page, name: string) => page.getByLabel(`Assign to ${name} in`);
const activity = (page: Page, name: string) =>
  page.getByRole("link", { name: `Activity of ${name}:` });
const available = (page: Page, name: string) =>
  page.getByRole("button", { name: `Available in ${name}:` });

async function assign(page: Page, name: string, amount: string) {
  await assigned(page, name).fill(amount);
  await Promise.all([
    page.waitForResponse((response) => response.url().endsWith("/budget/assignments")),
    assigned(page, name).press("Enter"),
  ]);
  // It can be changed again when the new amounts are there.
  await expect(assigned(page, name)).toBeEditable();
}

async function spend(page: Page, name: string, amount: string, left: string) {
  await openAdd(page);
  const form = side(page);
  await form.getByLabel("Amount").fill(amount);
  await form.getByLabel("Account").selectOption({ label: "Bank (EUR)" });
  await form.getByLabel("Category", { exact: true }).selectOption({ label: name });
  await expect(page.getByText(`${left} available in ${current.full}`)).toBeVisible();
  await save(page);
  await page.getByRole("link", { name: "Budget" }).click();
}

test("a household plans its money for two months", async ({ page, browser }) => {
  await login(page);
  const bank = await account(page, "Bank", "EUR", "1000.00");
  await account(page, "Rubles", "RUB", "0.00");
  const groceries = await category(page, "Groceries");
  for (const name of ["Going out", "Household", "Savings"]) {
    await category(page, name);
  }
  const salary = await category(page, "Salary", "income");
  const add = (type: string, date: string, amount: string, categoryId: number) =>
    post(page, "/transactions", {
      accountId: bank.id,
      date,
      amount: type === "expense" ? `-${amount}` : amount,
      lines: [{ type, amount, categoryId }],
    });
  await add("expense", `${last.id}-20`, "200.00", groceries);

  await test.step("start this month, with older spending left out", async () => {
    await page.goto(`${URL}/budget`);
    await expect(page.getByLabel("First month").locator("option:checked")).toHaveText(current.full);
    await page.getByRole("button", { name: "Start" }).click();
    await expect(page.getByRole("heading", { name: `Budget of ${current.full}` })).toBeVisible();
    await expect(ready(page)).toHaveText("€800.00");
    await expect(available(page, "Groceries")).toHaveText("€0.00");
  });

  await test.step("give the income a job", async () => {
    await add("income", `${current.id}-01`, "3000.00", salary);
    await page.reload();
    await expect(ready(page)).toHaveText("€3,800.00");
    await assign(page, "Groceries", "400");
    await assign(page, "Going out", "50");
    await assign(page, "Household", "200,00");
    await assign(page, "Savings", "1800");
    await expect(ready(page)).toHaveText("€1,350.00");
  });

  await test.step("spend after checking what is left, and too much once", async () => {
    await spend(page, "Groceries", "60", "€400.00");
    await expect(available(page, "Groceries")).toHaveText("€340.00");
    await spend(page, "Going out", "70", "€50.00");
    await expect(available(page, "Going out")).toHaveText("-€20.00");
    await expect(summary(page, "Overspent")).toHaveText("€20.00");
    await expect(ready(page)).toHaveText("€1,350.00");
  });

  await test.step("cover it from another category", async () => {
    await page.getByRole("button", { name: "Cover Going out" }).click();
    await page.getByLabel("Move from").selectOption({ label: "Household: €200.00" });
    await page.getByRole("button", { name: "Move", exact: true }).click();
    await expect(available(page, "Going out")).toHaveText("€0.00");
    await expect(available(page, "Household")).toHaveText("€180.00");
    await expect(summary(page, "Overspent")).toHaveCount(0);
    await expect(ready(page)).toHaveText("€1,350.00");
    // The category stays open with its new amounts.
    await expect(side(page).getByRole("heading")).toHaveText("Going out");
    await expect(side(page).locator(".left-over")).toContainText("€0.00");
  });

  await test.step("exchange savings, which stay savings", async () => {
    await page.goto(`${URL}/transfers/new`);
    await page.getByLabel("From account").selectOption({ label: "Bank (EUR)" });
    await page.getByLabel("To account").selectOption({ label: "Rubles (RUB)" });
    await page.getByLabel("Amount sent").fill("1000");
    await page.getByLabel("Amount received").fill("95000");
    await page.getByLabel("Category of this money").selectOption({ label: "Savings" });
    await save(page);

    await page.goto(`${URL}/budget`);
    await expect(available(page, "Savings")).toHaveText("€800.00");
    const savings = page.locator(".budget li").filter({ hasText: "Savings" });
    await expect(savings).toContainText("moved -€1,000.00");
    await expect(ready(page)).toHaveText("€1,350.00");
    await page.getByRole("group", { name: "Currency" }).getByRole("link", { name: /^RUB/ }).click();
    await expect(available(page, "Savings")).toHaveText(/95,000\.00$/);
    await expect(ready(page)).toHaveText(/^\D*0\.00$/);
    await page.goBack();
    await expect(ready(page)).toHaveText("€1,350.00");
  });

  await test.step("see the transactions behind an amount", async () => {
    await activity(page, "Savings").click();
    await expect(page.locator("a.entry")).toHaveCount(1);
    await expect(page.locator("a.entry")).toContainText("Transfer to Rubles");
    // An exchange is not spending.
    const euros = page.getByRole("table", { name: "Totals" }).getByRole("row", { name: "EUR" });
    await expect(euros).toContainText("€0.00");
    await expect(page.getByText("Filter (4)")).toBeVisible();
    await page.goBack();
    await activity(page, "Groceries").click();
    // Not the expense of the month before.
    await expect(page.locator("a.entry")).toHaveCount(1);
    await expect(page.locator("a.entry")).toContainText("-€60.00");
    await page.goBack();
  });

  await test.step("continue in the next month and copy this one", async () => {
    await expect(page.getByRole("button", { name: /^Copy/ })).toHaveCount(0);
    await page.getByRole("link", { name: "Next month" }).click();
    await expect(page.getByRole("heading", { name: next.full })).toBeVisible();
    await expect(available(page, "Groceries")).toHaveText("€340.00");
    await assign(page, "Groceries", "450");
    await expect(available(page, "Groceries")).toHaveText("€790.00");
    await expect(ready(page)).toHaveText("€900.00");

    await page.getByRole("button", { name: `Copy ${current.name}` }).click();
    // Going out 70, Household 180 and Savings 1800.
    await expect(page.getByText(/Assign €2,050\.00 as in/)).toBeVisible();
    await page.getByRole("button", { name: `Copy ${current.name}` }).click();
    await expect(assigned(page, "Savings")).toHaveValue("€1,800.00");
    await expect(assigned(page, "Household")).toHaveValue("€180.00");
    await expect(assigned(page, "Groceries")).toHaveValue("€450.00");
    await expect(ready(page)).toHaveText("-€1,150.00");
    await expect(page.getByText(/€1,150\.00 too much is assigned/)).toBeVisible();

    await assign(page, "Savings", "0");
    await expect(ready(page)).toHaveText("€650.00");
    await page.getByRole("link", { name: "Previous month" }).click();
    await expect(summary(page, "Assigned in later months")).toHaveText("€700.00");
    await expect(ready(page)).toHaveText("€650.00");
    await expect(available(page, "Groceries")).toHaveText("€340.00");
  });

  await test.step("money cannot be lost by archiving", async () => {
    await page.goto(`${URL}/categories`);
    await page.getByRole("button", { name: "Archive Household" }).click();
    const note = page.getByRole("alert");
    // 180 of this month and 180 of the next one.
    await expect(note).toContainText("move the remaining 360.00 EUR");
  });

  await test.step("the other person works on the same budget", async () => {
    const other = await browser.newContext({ ignoreHTTPSErrors: true, locale: "en-GB" });
    const boris = await other.newPage();
    await login(boris, "boris");
    await boris.goto(`${URL}/budget`);
    await expect(ready(boris)).toHaveText("€650.00");
    await assigned(boris, "Groceries").click();
    await page.goto(`${URL}/budget`);
    await assign(page, "Groceries", "410");
    await assigned(boris, "Groceries").fill("380");
    await assigned(boris, "Groceries").press("Enter");
    await boris.getByRole("button", { name: "Reload" }).click();
    await expect(assigned(boris, "Groceries")).toHaveValue("€410.00");
    await other.close();
  });

  await test.step("start a month earlier after all", async () => {
    await page.goto(`${URL}/budget`);
    await page.getByText(`Budget start: ${current.full}`).click();
    await page.getByLabel("First month").selectOption({ label: last.full });
    await page.getByRole("button", { name: "Change" }).click();
    await page.getByText(`Budget start: ${last.full}`).waitFor();
    await expect(available(page, "Groceries")).toHaveText("€150.00");
    // 650 before, minus 10 more for groceries, plus the old expense of 200.
    await expect(ready(page)).toHaveText("€840.00");
  });
});

test("groups and order are the same everywhere, also with the keyboard", async ({ page }) => {
  await login(page);
  await account(page, "Bank", "EUR", "100.00");
  await account(page, "Rubles", "RUB", "100.00");
  for (const name of ["Groceries", "Going out", "Household", "Repairs"]) {
    await category(page, name);
  }
  await post(page, "/category-groups", { name: "Daily" });
  await page.goto(`${URL}/categories`);

  await page.getByLabel("New group").fill("Home");
  await page.getByLabel("New group").press("Enter");
  await expect(page.getByRole("region", { name: "Home" })).toBeVisible();
  for (const [name, group] of [
    ["Household", "Home"],
    ["Repairs", "Home"],
    ["Going out", "Daily"],
    ["Groceries", "Daily"],
  ] as const) {
    await page.getByRole("button", { name: `Edit ${name}` }).click();
    await page.getByLabel("Group", { exact: true }).selectOption({ label: group });
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(page.getByRole("region", { name: group }).getByText(name)).toBeVisible();
  }
  // Only with the keyboard, which stays on the button.
  const up = page.getByRole("button", { name: "Move Groceries up" });
  await up.focus();
  await page.keyboard.press("Enter");
  await expect(up).toHaveAttribute("aria-disabled", "true");
  await expect(up).toBeFocused();
  const down = page.getByRole("button", { name: "Move Daily down" });
  await down.focus();
  await page.keyboard.press("Space");
  await expect(down).toHaveAttribute("aria-disabled", "true");
  await expect(down).toBeFocused();
  const order = ["Household", "Repairs", "Groceries", "Going out"];
  const names = async (selector: string) => page.locator(selector).allInnerTexts();
  await expect.poll(() => names(".rows .name")).toEqual(order);

  await page.goto(`${URL}/transactions/new`);
  const picker = side(page).getByLabel("Category", { exact: true });
  await expect(picker.locator("optgroup")).toHaveCount(2);
  expect(await picker.locator("option").allTextContents()).toEqual(["Choose…", ...order]);

  await page.goto(`${URL}/budget`);
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.locator(".budget h2")).toHaveText(["Home", "Daily"]);
  expect(await names(".budget .name")).toEqual(order);

  // Only used categories, and this is remembered.
  await page.getByRole("group", { name: "Currency" }).getByRole("link", { name: /^RUB/ }).click();
  await assign(page, "Repairs", "70");
  await page.getByLabel("Hide unused categories").check();
  expect(await names(".budget .name")).toEqual(["Repairs"]);
  await page.reload();
  await expect(page.getByLabel("Hide unused categories")).toBeChecked();
  expect(await names(".budget .name")).toEqual(["Repairs"]);

  // Categories stay when their group is deleted.
  await page.goto(`${URL}/categories`);
  const home = page.getByRole("region", { name: "Home" });
  await home.getByRole("button", { name: "Delete" }).first().click();
  await home.getByRole("button", { name: "Delete" }).first().click();
  await expect(page.getByRole("region", { name: "Without a group" })).toContainText("Repairs");
  await expect(home).toHaveCount(0);
});

test("transactions can be limited to a currency", async ({ page }) => {
  await login(page);
  const bank = await account(page, "Bank", "EUR", "100.00");
  const rubles = await account(page, "Rubles", "RUB", "0.00");
  const food = await category(page, "Food");
  for (const [accountId, amount] of [
    [bank.id, "5.00"],
    [rubles.id, "300.00"],
  ]) {
    await post(page, "/transactions", {
      accountId,
      date: `${current.id}-02`,
      amount: `-${amount}`,
      lines: [{ type: "expense", amount, categoryId: food }],
    });
  }
  await page.goto(`${URL}/transactions`);
  await expect(page.locator("a.entry")).toHaveCount(4);
  await page.getByText("Filter", { exact: true }).click();
  await page.getByLabel("Currency").selectOption("RUB");
  await expect(page.locator("a.entry")).toHaveCount(2);
  const rows = page.getByRole("table", { name: "Totals" }).locator("tbody tr");
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText("300.00");
  await expect(page).toHaveURL(/currency=RUB/);
});
