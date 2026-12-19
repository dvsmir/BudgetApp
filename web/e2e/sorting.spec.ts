import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/**
 * A made-up statement of ABN AMRO: three visits to one shop, money back from another, a new shop,
 * a salary and the rent to a landlord with a long name. It opens with 1000.00 and closes with
 * 768.90.
 */
const STATEMENT = [
  "ABNANL2A",
  "940",
  "ABNANL2A",
  ":20:ABN AMRO BANK NV",
  ":25:417164300",
  ":28:00001/1",
  ":60F:C241202EUR1000,00",
  ":61:2412031203D42,10N426NONREF",
  ":86:BEA, BETAALPAS                   ALBERT HEIJN 1234,PAS123",
  "NR:AB123456, 03.12.24/14:33      AMSTERDAM",
  ":61:2412031203D9,00N426NONREF",
  ":86:BEA, GOOGLE PAY                  ALBERT HEIJN 5678,PAS123",
  "NR:AB123457, 03.12.24/18:02      DELFT",
  ":61:2412031203D15,00N426NONREF",
  ":86:BEA, BETAALPAS                   ALBERT HEIJN 1391,PAS123",
  "NR:AB123458, 03.12.24/19:40      UTRECHT",
  ":61:2412041204C35,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL44RABO0987654321/BIC/RABONL2U/NAME/ZALANDO SE/REMI/Retour 4711/EREF/X",
  ":61:2412041204D250,00N426NONREF",
  ":86:BEA, BETAALPAS                   BIKE SHOP DE SPAAK,PAS123",
  "NR:AB123459, 04.12.24/11:15      HAARLEM",
  ":61:2412051205C1000,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL55INGB0001234567/BIC/INGBNL2A/NAME/ACME B.V./REMI/Salary/EREF/X",
  ":61:2412051205D950,00NTRFNONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL88ASNB0001112223/BIC/ASNBNL21/NAME/WONINGSTICHTING VOORBEELD AMSTERDAM ZUID-OOST B.V./REMI/Huur december 2024 Kenmerk 4455 appartement 12-III/EREF/X",
  ":62F:C241205EUR768,90",
  "-",
  "",
].join("\r\n");

const TAGS = [
  "Holiday",
  "Kids",
  "Renovation of the kitchen",
  "Birthday",
  "Work",
  "Car",
  "Garden",
  "Gifts for the family",
  "Health",
];

async function choose(page: Page) {
  await page.getByLabel("File to import").setInputFiles({
    name: "MT940241205.STA",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(STATEMENT, "latin1"),
  });
  await page.getByRole("table", { name: "Rows of the file" }).waitFor();
}

/** Waits for the check of the newest changes. */
async function checked(page: Page) {
  await expect(page.getByText("Checking…")).toHaveCount(0);
}

async function category(page: Page, line: number, name: string) {
  await page.getByRole("button", { name: new RegExp(`^Category of line ${line}:`) }).click();
  const editor = page.getByRole("group", { name: `Line ${line}` });
  await editor.getByLabel("Category", { exact: true }).selectOption(name);
  return editor;
}

/** Takes pictures of the editor at three widths, and checks that only tables scroll sideways. */
async function look(page: Page, name: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${name} at ${width}`).toBe(width);
    const editor = page.locator(".row-editor");
    const box = await editor.boundingBox();
    expect(box, "the editor is shown").not.toBeNull();
    expect(box!.x + box!.width, `the editor fits at ${width}`).toBeLessThanOrEqual(width);
    if (process.env.SHOTS) {
      const path = `${process.env.SHOTS}/sorting-${name}-${width}.png`;
      await page.screenshot({ path, fullPage: true });
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test("a statement is sorted on the Import page, imported, and undone", async ({ page }) => {
  await login(page);
  const joint = await post(page, "/accounts", {
    name: "Joint EUR",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "1000.00",
    openingDate: "2024-12-01",
    bankNumber: "NL91ABNA0417164300",
  });
  for (const [type, name] of [
    ["expense", "Groceries"],
    ["expense", "Clothes"],
    ["income", "Gifts"],
  ]) {
    await post(page, "/categories", { type, name });
  }
  for (const name of TAGS) {
    await post(page, "/tags", { name });
  }
  await page.goto(`${URL}/import`);
  await choose(page);

  await test.step("one card payment is sorted and applied to the same payee", async () => {
    const editor = await category(page, 8, "Groceries");
    const offer = page.getByRole("group", { name: "Same payee" });
    await expect(offer).toContainText("Apply “Groceries” to the 2 other rows of ALBERT HEIJN 1234?");
    await offer.getByRole("button", { name: "Apply" }).click();
    await checked(page);
    await editor.getByLabel("Holiday").check();
    await checked(page);
    for (const line of [8, 11, 14]) {
      const name = new RegExp(`^Category of line ${line}: Groceries`);
      await expect(page.getByRole("button", { name })).toBeVisible();
    }
    await expect(page.getByRole("button", { name: "Undo all changes (3 rows)" })).toBeVisible();
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("money back becomes a refund", async () => {
    const editor = await category(page, 17, "Clothes");
    await checked(page);
    const row = page.getByRole("row", { name: /^17 / });
    await expect(row).toContainText("refund");
    await expect(row).toContainText("in the file: income");
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("a new category is typed", async () => {
    await page.getByRole("button", { name: /^Category of line 19:/ }).click();
    const editor = page.getByRole("group", { name: "Line 19" });
    await editor.getByRole("button", { name: "New category" }).click();
    await editor.getByLabel("New expense category").fill("Bikes");
    await editor.getByRole("button", { name: "Add" }).click();
    await checked(page);
    await expect(page.locator(".new-names")).toContainText("Bikes");
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("a change is undone", async () => {
    const editor = await category(page, 22, "Gifts");
    await checked(page);
    await expect(page.getByRole("button", { name: /^Category of line 22: Gifts/ })).toBeVisible();
    await editor.getByRole("button", { name: "Undo change" }).click();
    await checked(page);
    await expect(page.getByRole("button", { name: /^Category of line 22: To sort/ })).toBeVisible();
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("the editor fits on every screen, with a long payee and many tags", async () => {
    await page.getByRole("button", { name: /^Tags of line 24:/ }).click();
    const editor = page.getByRole("group", { name: "Line 24" });
    await editor.getByLabel("Renovation of the kitchen").check();
    await checked(page);
    await look(page, "editor");
    await editor.getByLabel("Renovation of the kitchen").uncheck();
    await checked(page);
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("the import saves the sorted transactions", async () => {
    await page.getByRole("button", { name: "Import 7 transactions" }).click();
    await expect(page.locator(".done")).toContainText("Imported 7 transactions.");
    const categories: { id: number; name: string; type: string }[] = await send(
      page,
      "GET",
      "/categories",
      null,
    );
    const tags: { id: number; name: string }[] = await send(page, "GET", "/tags", null);
    const named = (id: number) => categories.find((c) => c.id === id)?.name;
    type Line = { type: string; categoryId: number; tagIds: number[] };
    const listed: { entries: { kind: string; amount: string; lines: Line[] }[] } = await send(
      page,
      "GET",
      `/transactions?account=${joint.id}`,
      null,
    );
    const sorted = Object.fromEntries(
      listed.entries
        .filter((e) => e.kind === "transaction")
        .map((e) => {
          const line = e.lines[0]!;
          const tagged = line.tagIds.map((id) => tags.find((t) => t.id === id)?.name);
          return [e.amount, [line.type, named(line.categoryId), ...tagged].join(" ")];
        }),
    );
    expect(sorted).toEqual({
      "-42.10": "expense Groceries Holiday",
      "-9.00": "expense Groceries",
      "-15.00": "expense Groceries",
      "35.00": "refund Clothes",
      "-250.00": "expense Bikes",
      "1000.00": "income To sort",
      "-950.00": "expense To sort",
    });
    type Balance = { name: string; balance: string };
    const accounts: Balance[] = await send(page, "GET", "/accounts", null);
    expect(accounts.find((a) => a.name === "Joint EUR")?.balance).toBe("768.90");
  });

  await test.step("undo removes the import and the categories it created", async () => {
    const item = page.getByRole("region", { name: "Earlier imports" }).getByRole("listitem");
    await item.getByRole("button", { name: "Undo" }).click();
    await item.getByRole("group").getByRole("button", { name: "Undo" }).click();
    await expect(page.getByRole("region", { name: "Earlier imports" })).toHaveCount(0);
    const categories: { name: string }[] = await send(page, "GET", "/categories", null);
    expect(categories.map((c) => c.name).sort()).toEqual(["Clothes", "Gifts", "Groceries"]);
  });
});
