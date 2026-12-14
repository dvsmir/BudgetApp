import { expect, type Page, test } from "@playwright/test";
import {
  addAccount,
  certificate,
  clean,
  login,
  removeContainer,
  start,
  startEmpty,
  URL,
  user,
} from "./container";

test.beforeAll(startEmpty);
test.afterAll(clean);

const totals = (page: Page) =>
  page.getByRole("table", { name: "Totals" }).locator("tbody tr").allInnerTexts();
const tidy = (rows: string[]) => rows.map((row) => row.replace(/\s+/g, " ").trim());

test("a first month of the household, kept when the container is replaced", async ({ page }) => {
  await login(page);
  await addAccount(page, { name: "Bank", opening: "1000" });
  await addAccount(page, { name: "Rubles", currency: "RUB", opening: "0" });

  await test.step("income, with its category created during entry", async () => {
    await page.getByRole("link", { name: "Add", exact: true }).click();
    await page.getByRole("radio", { name: "Income" }).check();
    await page.getByLabel("Amount").fill("3000");
    await page.getByLabel("Account").selectOption({ label: "Bank (EUR)" });
    await page.getByRole("button", { name: "New category" }).click();
    await page.getByLabel("New income category").fill("Salary");
    await page.getByRole("button", { name: "Add", exact: true }).click();
    await expect(page.getByLabel("Category", { exact: true })).toHaveValue(/\d+/);
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("link", { name: /Salary/ })).toContainText("+€3,000.00");
  });

  await test.step("a split expense with a tag on one line", async () => {
    await page.getByRole("link", { name: "Add", exact: true }).click();
    await page.getByLabel("Amount").fill("87,40");
    // The account of the last entry is chosen already.
    await expect(page.getByLabel("Account").locator("option:checked")).toHaveText("Bank (EUR)");
    await page.getByRole("button", { name: "Split into categories" }).click();
    for (const [index, amount, category] of [
      [1, "60", "Food"],
      [2, "27,40", "Home"],
    ] as const) {
      const line = page.getByRole("group", { name: `Line ${index}` });
      await line.getByLabel("Amount").fill(amount);
      await line.getByRole("button", { name: "New category" }).click();
      await line.getByLabel("New expense category").fill(category);
      await line.getByRole("button", { name: "Add", exact: true }).click();
      await expect(line.getByLabel("Category", { exact: true })).toHaveValue(/\d+/);
    }
    const second = page.getByRole("group", { name: "Line 2" });
    await second.getByRole("button", { name: "New tag" }).click();
    await second.getByLabel("New tag").fill("Renovation");
    await second.getByLabel("New tag").press("Enter");
    await expect(second.getByLabel("Renovation")).toBeChecked();
    await page.getByLabel("Shop or person").fill("Globus");
    await page.getByRole("button", { name: "Save" }).click();
    const entry = page.getByRole("link", { name: /Globus/ });
    await expect(entry).toContainText("-€87.40");
    await expect(entry).toContainText("Home €27.40#Renovation");
    await expect(entry).toContainText("Added by anna");
  });

  await test.step("an exchange with its rate", async () => {
    await page.getByRole("link", { name: "Add", exact: true }).click();
    await page.getByRole("radio", { name: "Transfer" }).click();
    await page.getByLabel("From account").selectOption({ label: "Bank (EUR)" });
    await page.getByLabel("To account").selectOption({ label: "Rubles (RUB)" });
    await page.getByLabel("Amount sent").fill("1000");
    await page.getByLabel("Amount received").fill("95000");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("link", { name: /Transfer to Rubles/ })).toContainText(
      "-€1,000.00",
    );
  });

  const check = async () => {
    await page.goto(`${URL}/entries`);
    await expect(page.getByRole("table", { name: "Totals" })).toBeVisible();
    // Neither the opening balance nor the exchange is income or spending.
    const rows = tidy(await totals(page));
    expect(rows.filter((row) => row.startsWith("EUR"))).toEqual(["EUR €3,000.00 €87.40"]);
    for (const row of rows.filter((row) => !row.startsWith("EUR"))) {
      expect(row).toMatch(/^(USD|RUB) \D*0\.00 \D*0\.00$/);
    }
    await page.goto(`${URL}/accounts`);
    await expect(page.getByRole("link", { name: "Bank" })).toContainText("€2,912.60");
    await expect(page.getByRole("link", { name: "Rubles" })).toContainText("95,000.00");
  };
  await check();

  await test.step("either side of the transfer opens the transfer", async () => {
    for (const side of [/Transfer to Rubles/, /Transfer from Bank/]) {
      await page.goto(`${URL}/entries`);
      await page.getByRole("link", { name: side }).click();
      await expect(page.getByRole("heading", { name: "Change transfer" })).toBeVisible();
      await expect(page.getByLabel("Amount sent")).toHaveValue("1000.00");
      await expect(page.getByText(/^Rate: 95(\.0+)? RUB per EUR$/)).toBeVisible();
    }
  });

  await test.step("a saved split can be changed", async () => {
    await page.goto(`${URL}/entries`);
    await page.getByRole("link", { name: /Globus/ }).click();
    const second = page.getByRole("group", { name: "Line 2" });
    await expect(second.getByLabel("Renovation")).toBeChecked();
    await second.getByLabel("Note").fill("paint");
    await page.getByRole("button", { name: "Save" }).click();
    await page.getByRole("link", { name: /Globus/ }).click();
    await expect(second.getByLabel("Note")).toHaveValue("paint");
  });

  await test.step("a new container has the same data, login and certificate", async () => {
    const before = await certificate();
    removeContainer();
    await start();
    expect(await certificate()).toBe(before);
    // No new login.
    await check();
  });

  await test.step("a new password ends the session", async () => {
    user("set-password", "anna", "another one");
    await page.goto(URL);
    await expect(page.getByRole("button", { name: "Log in" })).toBeVisible();
    await page.getByLabel("Name").fill("anna");
    await page.getByLabel("Password").fill("only for this test");
    await page.getByRole("button", { name: "Log in" }).click();
    await expect(page.getByRole("alert")).toBeVisible();
    await login(page, "anna", "another one");
    await page.getByRole("button", { name: "Log out" }).click();
    await expect(page.getByRole("button", { name: "Log in" })).toBeVisible();
    await page.reload();
    await expect(page.getByRole("button", { name: "Log in" })).toBeVisible();
  });
});
