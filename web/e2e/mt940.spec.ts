import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/**
 * A made-up statement of ABN AMRO: a shop seen before, a new shop, a transfer to the savings
 * account, and a salary. The statement opens with 120.00 and closes with 568.90.
 */
const STATEMENT = [
  "ABNANL2A",
  "940",
  "ABNANL2A",
  ":20:ABN AMRO BANK NV",
  ":25:417164300",
  ":28:00001/1",
  ":60F:C241202EUR120,00",
  ":61:2412031203D42,10N426NONREF",
  ":86:BEA, GOOGLE PAY                  ALBERT HEIJN 1234,PAS123",
  "NR:AB123456, 03.12.24/14:33      AMSTERDAM",
  ":61:2412031203D9,00N426NONREF",
  ":86:BEA, BETAALPAS                   NEW SHOP,PAS123",
  "NR:AB123457, 03.12.24/15:10      DELFT",
  ":61:2412031203D500,00NTRFNONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL02ABNA0123456789/BIC/ABNANL2A/NAME/ME/REMI/Saving/EREF/X",
  ":61:2412041204C1000,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL44RABO0987654321/BIC/RABONL2U/NAME/ACME B.V./REMI/Salary",
  ":62F:C241204EUR568,90",
  "-",
  "",
].join("\r\n");

const balances = async (page: Page) => {
  const accounts: { name: string; balance: string }[] = await send(page, "GET", "/accounts", null);
  return Object.fromEntries(accounts.map((a) => [a.name, a.balance]));
};

async function choose(page: Page) {
  await page.getByLabel("File to import").setInputFiles({
    name: "MT940241204.STA",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(STATEMENT, "latin1"),
  });
  await page.getByRole("heading", { name: /^MT940241204\.STA/ }).waitFor();
}

/** Takes pictures at three widths, and checks that only tables scroll sideways. */
async function look(page: Page, name: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${name} at ${width}`).toBe(width);
    if (process.env.SHOTS) {
      const path = `${process.env.SHOTS}/mt940-${name}-${width}.png`;
      await page.screenshot({ path, fullPage: true });
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test("a statement is checked, saved as CSV, imported, skipped again, and undone", async ({ page }) => {
  await login(page);
  const savings = await post(page, "/accounts", {
    name: "Savings",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2024-01-01",
    bankNumber: "NL02 ABNA 0123 4567 89",
  });
  const cash = await post(page, "/accounts", {
    name: "Cash",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2024-01-01",
  });
  const groceries = await post(page, "/categories", { type: "expense", name: "Groceries" });
  // An earlier purchase at another shop of the same chain, which the import learns from.
  await post(page, "/transactions", {
    accountId: cash.id,
    date: "2024-11-02",
    amount: "-20.00",
    payee: "Albert Heijn 5678",
    lines: [{ type: "expense", amount: "20.00", categoryId: groceries.id }],
  });
  const before = await balances(page);

  await test.step("the number of the statement makes an account", async () => {
    await page.goto(`${URL}/import`);
    await choose(page);
    const missing = page.getByRole("region", { name: "Accounts that are not in the app" });
    await expect(missing).toContainText("Number 417164300");
    await expect(missing).toContainText("EUR, 4 rows");
    await expect(page.getByRole("button", { name: /^Import \d/ })).toHaveCount(0);
    await look(page, "missing");

    await missing.getByRole("button", { name: "Create account" }).click();
    const form = missing.getByRole("form", { name: "New account 417164300" });
    await expect(form.getByLabel("Opening balance")).toHaveValue("120.00");
    await expect(form.getByLabel("Opening date")).toHaveValue("2024-12-03");
    await expect(form.getByLabel("Currency")).toBeDisabled();
    await form.getByLabel("Name").fill("Joint EUR");
    await form.getByRole("button", { name: "Create account" }).click();
    await expect(missing).toHaveCount(0);
    const joint = (await send(page, "GET", "/accounts", null)).find(
      (a: { name: string }) => a.name === "Joint EUR",
    );
    expect(joint.bankNumber).toBe("417164300");
  });

  await test.step("the check learns, finds the transfer, and leaves new payees to sort", async () => {
    const rows = page.getByRole("table", { name: "Rows of the file" }).locator("tbody tr");
    await expect(rows).toHaveCount(5);
    await expect(rows.nth(0)).toContainText("Groceries");
    await expect(rows.nth(0)).toContainText("ALBERT HEIJN 1234");
    await expect(rows.nth(1)).toContainText("Choose a category.");
    await expect(rows.nth(2)).toContainText("transfer");
    await expect(rows.nth(3)).toContainText("Savings");
    await expect(rows.nth(3)).toContainText("added: other side of the transfer");
    await expect(rows.nth(4)).toContainText("income");
    const summary = page.getByRole("table", { name: "Per account" });
    await expect(summary.getByRole("row", { name: /^Joint EUR/ })).toContainText(
      "matches the bank",
    );
    await expect(rows.nth(4)).toContainText("Choose a category.");
    // Nothing is created for them.
    await expect(page.locator(".new-names li")).toHaveCount(0);
    await expect(page.getByRole("alert")).toContainText(
      "2 rows have errors: lines 11 and 16. Show only these. Nothing can be imported until they are solved. Choose a category for each row without one, or save the rows as CSV",
    );
    await look(page, "checked");
  });

  await test.step("the rows can be saved as CSV", async () => {
    const saving = page.waitForEvent("download");
    await page.getByRole("button", { name: "Save as CSV" }).click();
    const saved = await saving;
    expect(saved.suggestedFilename()).toBe("MT940241204.csv");
    const text = readFileSync(await saved.path(), "utf8");
    expect(text.split("\n")).toEqual([
      "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group",
      "2024-12-03,Joint EUR,-42.10,expense,Groceries,ALBERT HEIJN 1234,AMSTERDAM,,",
      "2024-12-03,Joint EUR,-9.00,expense,,NEW SHOP,DELFT,,",
      "2024-12-03,Joint EUR,-500.00,transfer,,,Saving,,T14",
      "2024-12-03,Savings,500.00,transfer,,,,,T14",
      "2024-12-04,Joint EUR,1000.00,income,,ACME B.V.,Salary,,",
      "",
    ]);
  });

  await test.step("the new shop and the salary are sorted on the page", async () => {
    await page.getByRole("button", { name: /^Category of line 11:/ }).click();
    let editor = page.getByRole("group", { name: "Line 11" });
    await editor.getByLabel("Category", { exact: true }).selectOption("Groceries");
    await editor.getByRole("button", { name: "Done" }).click();
    await page.getByRole("button", { name: /^Category of line 16:/ }).click();
    editor = page.getByRole("group", { name: "Line 16" });
    await editor.getByRole("button", { name: "New category" }).click();
    await editor.getByLabel("New category", { exact: true }).fill("Salary");
    await editor.getByRole("button", { name: "Add" }).click();
    await editor.getByRole("button", { name: "Done" }).click();
    await expect(page.locator(".new-names li")).toHaveText(["Salary income"]);
  });

  await test.step("the import adds the transactions and the transfer", async () => {
    await page.getByRole("button", { name: "Import 4 transactions" }).click();
    await expect(page.locator(".done")).toContainText("Imported 4 transactions.");
    expect(await balances(page)).toEqual({
      ...before,
      "Joint EUR": "568.90",
      Savings: "500.00",
    });
  });

  await test.step("the same statement again adds nothing", async () => {
    await choose(page);
    await expect(page.getByText("4 transactions are possible duplicates")).toBeVisible();
    await expect(page.getByRole("button", { name: "Import 0 transactions" })).toBeDisabled();
  });

  await test.step("undo removes the import, its added side and its categories", async () => {
    const item = page.getByRole("region", { name: "Earlier imports" }).getByRole("listitem");
    await item.getByRole("button", { name: "Undo" }).click();
    await item.getByRole("group").getByRole("button", { name: "Undo" }).click();
    await expect(page.getByRole("region", { name: "Earlier imports" })).toHaveCount(0);
    const after = await balances(page);
    expect(after.Savings).toBe("0.00");
    expect(after["Joint EUR"]).toBe("120.00");
    const categories: { name: string }[] = await send(page, "GET", "/categories", null);
    expect(categories.map((c) => c.name)).toEqual(["Groceries"]);
  });
  expect(savings.id).toBeGreaterThan(0);
});
