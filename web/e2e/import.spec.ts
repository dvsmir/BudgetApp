import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** The made-up example of docs/import.md: a split, an exchange into rubles, a refund with
 * tags, a value row, a mortgage payment and new categories. */
const example = readFileSync("../docs/import.md", "utf8").split("```csv\n")[1]!.split("```")[0]!;

const balances = async (page: Page) => {
  const accounts: { name: string; balance: string }[] = await send(page, "GET", "/accounts", null);
  return Object.fromEntries(accounts.map((a) => [a.name, a.balance]));
};

async function choose(page: Page) {
  await page.getByLabel("File to import").setInputFiles({
    name: "example.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(example),
  });
  await page.getByRole("heading", { name: /^example\.csv/ }).waitFor();
}

test("a file is checked, imported, skipped the second time, and undone", async ({ page }) => {
  await login(page);
  const account = (name: string, currency: string, type: string, openingBalance: string) =>
    post(page, "/accounts", { name, currency, type, openingBalance, openingDate: "2026-01-01" });
  const joint = await account("Joint EUR", "EUR", "onBudget", "1000.00");
  await account("Brokerage USD", "USD", "tracking", "10000.00");
  await account("Mortgage", "EUR", "tracking", "-100000.00");
  await post(page, "/categories", { type: "income", name: "Salary" });
  const groceries = await post(page, "/categories", { type: "expense", name: "Groceries" });
  // Entered by hand before, so the same row of the file is a possible duplicate.
  await post(page, "/transactions", {
    accountId: joint.id,
    date: "2026-03-02",
    amount: "-42.10",
    payee: "albert heijn",
    lines: [{ type: "expense", amount: "42.10", categoryId: groceries.id }],
  });
  let before = await balances(page);

  await test.step("the check shows what the import would do", async () => {
    await page.getByRole("link", { name: "Transactions", exact: true }).click();
    await page.getByRole("link", { name: "Import", exact: true }).click();
    await expect(page).toHaveURL(/\/import$/);
    await choose(page);

    // "Rubles cash" is not in the app yet, so it is created here.
    const missing = page.getByRole("region", { name: "Accounts that are not in the app" });
    await expect(missing.getByRole("listitem")).toHaveCount(1);
    await expect(missing).toContainText("Rubles cash");
    await expect(page.getByRole("button", { name: /^Import \d/ })).toHaveCount(0);
    await missing.getByRole("button", { name: "Create account" }).click();
    const form = missing.getByRole("form", { name: "New account Rubles cash" });
    await expect(form.getByLabel("Opening date")).toHaveValue("2026-03-10");
    await form.getByLabel("Currency").selectOption("RUB");
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/import-missing-1440.png` });
    }
    await form.getByRole("button", { name: "Create Rubles cash" }).click();
    await expect(missing).toHaveCount(0);
    before = await balances(page);
    expect(before["Rubles cash"]).toBe("0.00");

    await expect(page.getByText(/^1 transaction is a possible duplicate/)).toBeVisible();
    const summary = page.getByRole("table", { name: "Per account" });
    await expect(summary.getByRole("row", { name: /^Joint EUR/ })).toContainText("€957.90");
    await expect(summary.getByRole("row", { name: /^Joint EUR/ })).toContainText("€2,417.90");
    const names = await page.locator(".new-names li").allTextContents();
    expect(names.sort()).toEqual([
      "Eating out expense",
      "Holiday",
      "Household expense",
      "Housing expense",
      "Kids",
      "Travel expense",
    ]);
    const rows = page.getByRole("table", { name: "Rows of the file" }).locator("tbody tr");
    await expect(rows).toHaveCount(13);
    // The value row counts the dividend before it.
    await expect(rows.nth(12)).toContainText("records 760.00");
    // Nothing is saved by a check.
    expect(await balances(page)).toEqual(before);
  });

  await test.step("the import adds everything else at once", async () => {
    await page.getByRole("button", { name: "Import 9 transactions" }).click();
    await expect(page.locator(".done")).toContainText("Imported 9 transactions.");
    expect(await balances(page)).toEqual({
      "Joint EUR": "2417.90",
      "Rubles cash": "25500.00",
      "Brokerage USD": "10800.00",
      Mortgage: "-98750.00",
    });
    const list = page.getByRole("region", { name: "Earlier imports" });
    await expect(list.getByRole("listitem")).toHaveCount(1);
    await expect(list.getByRole("listitem")).toContainText("example.csv");
    await expect(list.getByRole("listitem")).toContainText("9 transactions");
  });

  await test.step("the dashboard counts the imported money", async () => {
    await page.getByRole("link", { name: "Dashboard" }).click();
    const funds = page.getByRole("region", { name: "Available now" });
    await expect(funds).toContainText("€2,417.90");
    await expect(funds).toContainText("₽25,500");
  });

  await test.step("the same file again adds nothing", async () => {
    await page.goto(`${URL}/import`);
    await choose(page);
    await expect(page.getByText("9 transactions are possible duplicates")).toBeVisible();
    await expect(page.getByRole("button", { name: "Import 0 transactions" })).toBeDisabled();
    await expect(page.getByText("Everything in the file is a possible duplicate.")).toBeVisible();
  });

  await test.step("undo removes the import and the categories it created", async () => {
    const item = page.getByRole("region", { name: "Earlier imports" }).getByRole("listitem");
    await item.getByRole("button", { name: "Undo" }).click();
    await expect(item.getByRole("group")).toHaveAccessibleName(
      "Undo this import and delete its 9 transactions?",
    );
    await item.getByRole("group").getByRole("button", { name: "Undo" }).click();
    await expect(page.getByRole("region", { name: "Earlier imports" })).toHaveCount(0);
    expect(await balances(page)).toEqual(before);
    const categories: { name: string }[] = await send(page, "GET", "/categories", null);
    expect(categories.map((c) => c.name).sort()).toEqual(["Groceries", "Salary"]);
  });
});

test("a long file on every screen: only the tables scroll sideways", async ({ page }) => {
  await login(page);
  const long = "Hausratversicherungsgesellschaft and everything else at home";
  await post(page, "/accounts", {
    name: long,
    currency: "EUR",
    type: "onBudget",
    openingBalance: "123456789.00",
    openingDate: "2026-01-01",
  });
  const rows = Array.from({ length: 1999 }, (_, at) => {
    const day = String((at % 28) + 1).padStart(2, "0");
    const note = at % 7 === 0 ? `"A note, with a comma, that goes on for a while ${at}"` : "";
    return `2026-03-${day},${long},-${at + 1}.25,expense,${long},Payee ${at},${note},Kids;${long},`;
  });
  rows.push(`2026-03-31,${long},-1.00,,${long},,,,`);
  const content = `Date,Account,Amount,Type,Category,Payee,Note,Tags,Group\n${rows.join("\n")}\n`;
  await page.goto(`${URL}/import`);
  await page.getByLabel("File to import").setInputFiles({
    name: "a long file with a long name for every household member.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(content),
  });
  await expect(page.getByRole("alert")).toContainText("1 row has an error");
  await expect(page.getByRole("button", { name: /^Import \d/ })).toHaveCount(0);
  const table = page.getByRole("table", { name: "Rows of the file" });
  await expect(table.locator("tbody tr")).toHaveCount(200);

  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    await page.getByLabel("Show").selectOption("All rows");
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${width}`).toBe(width);
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/import-${width}.png` });
    }
  }

  await page.getByLabel("Show").selectOption("Rows with errors");
  await expect(table.locator("tbody tr")).toHaveCount(1);
  await expect(table.locator("tbody tr th")).toHaveText("2001, has an error");
  await expect(table.locator("tbody tr td").nth(3)).toHaveText("Enter a type.");
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/import-360-errors.png`, fullPage: true });
  }
});
