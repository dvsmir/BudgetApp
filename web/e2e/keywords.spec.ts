import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { clean, login, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** A made-up configuration file, with a long name and a long keyword to see how they wrap. */
const CONFIGURATION = [
  "Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number,Repayments,Interest",
  "expense,Groceries,Food,ALBERT HEIJN; LIDL; BAKKERIJ VAN DE HOEK EN ZONEN AMSTERDAM,,,,,,",
  "expense,Transport,Going out,WWW.OVPAY.NL; NS GROEP,,,,,,",
  "expense,Supermarket with a long name for the page,,,,,,,,",
  "income,Salary,,ACME,,,,,,",
  "account,Credit card,,ICS,EUR,-627.04,2024-12-02,,,",
  "account,Joint EUR,,,EUR,120.00,2024-12-02,417164300,,",
  "",
].join("\n");

/**
 * A made-up statement of ABN AMRO: a shop and a public transport card payment that keywords
 * sort, the bill of the credit card, two visits to a shop without history, and a salary. It
 * opens with 120.00 and closes with 426.36.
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
  ":61:2412031203D3,50N426NONREF",
  ":86:BEA, BETAALPAS                   NLOVABCDEFGHJK12,PAS123",
  "NR:AB123457, 03.12.24/08:01      WWW.OVPAY.NL",
  ":61:2412031203D627,04NDDTNONREF",
  ":86:/TRTP/SEPA Incasso algemeen doorlopend/CSID/NL00ZZZ000000000000/NAME/ICS/MARF/X1/REMI/Monthly statement/EREF/X2",
  ":61:2412031203D9,00N426NONREF",
  ":86:BEA, BETAALPAS                   JUMBO AMSTELVEEN BUITE,PAS123",
  "NR:AB123458, 03.12.24/17:45      AMSTELVEEN",
  ":61:2412041204D12,00N426NONREF",
  ":86:BEA, BETAALPAS                   JUMBO DIEMEN 0021,PAS123",
  "NR:AB123459, 04.12.24/18:02      DIEMEN",
  ":61:2412041204C1000,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL44RABO0987654321/BIC/RABONL2U/NAME/ACME B.V./REMI/Salary",
  ":62F:C241204EUR426,36",
  "-",
  "",
].join("\r\n");

async function checked(page: Page) {
  await expect(page.getByText("Checking…")).toHaveCount(0);
}

const categoryOf = (page: Page, line: number) =>
  page.getByRole("button", { name: new RegExp(`^Category of line ${line}:`) });

/** Takes pictures at three widths, and checks that only tables scroll sideways. */
async function look(page: Page, name: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${name} at ${width}`).toBe(width);
    if (process.env.SHOTS) {
      const path = `${process.env.SHOTS}/keywords-${name}-${width}.png`;
      await page.screenshot({ path, fullPage: true });
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test("a configuration is loaded, and its keywords sort and import a statement", async ({ page }) => {
  await login(page);
  const open = async (content: string) => {
    await page.getByLabel("Load configuration").setInputFiles({
      name: "configuration.csv",
      mimeType: "text/csv",
      buffer: Buffer.from(content, "utf8"),
    });
  };

  await test.step("a file with errors is not loaded", async () => {
    await page.goto(`${URL}/settings`);
    await open(
      CONFIGURATION.replace("expense,Transport", "expens,Transport")
        .replace("EUR,-627.04", "GBP,")
        .replace("ZONEN AMSTERDAM", "ZONEN AMSTERDAM; lidl"),
    );
    await expect(page.getByRole("alert").getByRole("listitem")).toHaveText([
      "Line 2, Keywords: The category has the keyword “lidl” already.",
      "Line 3, Type: Write the type as expense, income, account or tracking.",
      "Line 6, Currency: Write the currency as EUR, USD or RUB.",
      "Line 6, Opening balance: A new account needs an opening balance.",
    ]);
    await look(page, "configuration-errors");
  });

  await test.step("a configuration file sets up the empty app after a question", async () => {
    await open(CONFIGURATION);
    const question = page.getByRole("group", { name: "Load the configuration" });
    await expect(question).toContainText(
      "Loading configuration.csv creates 2 groups, 4 categories and 2 accounts.",
    );
    await expect(page.getByRole("button", { name: "Edit Groceries" })).toHaveCount(0);
    await look(page, "configuration-question");
    await question.getByRole("button", { name: "Load" }).click();
    await expect(page.getByRole("status")).toHaveText("The configuration is loaded.");
    await expect(page.getByLabel("Keywords: WWW.OVPAY.NL, NS GROEP")).toBeVisible();
    await page.getByRole("button", { name: "Edit Groceries" }).click();
    await expect(page.getByLabel("Keywords of Groceries")).toHaveValue(
      "ALBERT HEIJN\nLIDL\nBAKKERIJ VAN DE HOEK EN ZONEN AMSTERDAM",
    );
    await look(page, "categories");
    await page.getByRole("button", { name: "Cancel" }).click();

    // The file that the app saves is the same, and changes nothing.
    const download = page.waitForEvent("download");
    await page.getByRole("button", { name: "Save configuration" }).click();
    const saved = await (await download).path();
    expect(readFileSync(saved, "utf8")).toBe(CONFIGURATION);
    await open(CONFIGURATION);
    await expect(question).toContainText("configuration.csv changes nothing.");
    await expect(question.getByRole("button", { name: "Load" })).toHaveCount(0);

    const accounts: { id: number; name: string }[] = await send(page, "GET", "/accounts", null);
    const card = accounts.find((a) => a.name === "Credit card")!;
    await page.goto(`${URL}/accounts/${card.id}`);
    await expect(page.getByLabel("Keywords")).toHaveValue("ICS");
    await look(page, "account");
  });

  await test.step("the keywords sort the statement", async () => {
    await page.goto(`${URL}/import`);
    await page.getByLabel("File to import").setInputFiles({
      name: "MT940241204.STA",
      mimeType: "application/octet-stream",
      buffer: Buffer.from(STATEMENT, "latin1"),
    });
    await page.getByRole("heading", { name: /^MT940241204\.STA/ }).waitFor();
    const rows = page.getByRole("table", { name: "Rows of the file" }).locator("tbody tr");
    await expect(categoryOf(page, 8)).toHaveAccessibleName(/^Category of line 8: Groceries/);
    await expect(rows.nth(0)).toContainText("by keyword “ALBERT HEIJN”");
    // A card payment whose payee is a code, and whose note names the transport company.
    await expect(categoryOf(page, 11)).toHaveAccessibleName(/^Category of line 11: Transport/);
    await expect(rows.nth(1)).toContainText("by keyword “WWW.OVPAY.NL”");
    // The bill of the credit card is a transfer, with its other side added.
    await expect(rows.nth(2)).toContainText("transfer");
    await expect(rows.nth(2)).toContainText("by keyword “ICS”");
    await expect(rows.nth(3)).toContainText("Credit card");
    await expect(rows.nth(3)).toContainText("added: other side of the transfer");
    await expect(page.getByRole("alert")).toContainText("2 rows have errors: lines 16 and 19.");
    await expect(rows.filter({ hasText: "ACME B.V." })).toContainText("by keyword “ACME”");
    await look(page, "import");
  });

  await test.step("a keyword added from a row sorts the other visit", async () => {
    await categoryOf(page, 16).click();
    const editor = page.getByRole("group", { name: "Line 16" });
    await editor.getByLabel("Category", { exact: true }).selectOption("Groceries");
    await checked(page);
    const adding = editor.getByRole("form", { name: "Add a keyword" });
    const field = adding.getByLabel("Keyword of Groceries");
    await expect(field).toHaveValue("JUMBO AMSTELVEEN BUITE");
    await look(page, "add-keyword");
    await field.fill("JUMBO");
    await adding.getByRole("button", { name: "Add a keyword" }).click();
    await expect(editor.getByRole("status")).toHaveText(
      "“JUMBO” is a keyword of Groceries. The file is checked again.",
    );
    await checked(page);
    await expect(categoryOf(page, 19)).toHaveAccessibleName(/^Category of line 19: Groceries/);
    const rows = page.getByRole("table", { name: "Rows of the file" }).locator("tbody tr");
    await expect(rows.filter({ hasText: "JUMBO DIEMEN" })).toContainText("by keyword “JUMBO”");
    await editor.getByRole("button", { name: "Done" }).click();
  });

  await test.step("the import saves what the keywords gave", async () => {
    await page.getByRole("button", { name: "Import 6 transactions" }).click();
    await expect(page.locator(".done")).toContainText("Imported 6 transactions.");
    type Line = { type: string; categoryId: number };
    type Entry = { kind: string; amount: string; lines: Line[] };
    const joint = (await send(page, "GET", "/accounts", null)).find(
      (a: { name: string }) => a.name === "Joint EUR",
    );
    const listed = await send(page, "GET", `/transactions?account=${joint.id}`, null);
    const entries: Entry[] = listed.entries;
    const categories: { id: number; name: string; keywords: string[] }[] = await send(
      page,
      "GET",
      "/categories",
      null,
    );
    const nameOf = (id: number) => categories.find((c) => c.id === id)!.name;
    const sorted = Object.fromEntries(
      entries
        .filter((entry) => entry.kind === "transaction")
        .map((entry) => {
          const line = entry.lines[0]!;
          return [entry.amount, `${line.type} ${nameOf(line.categoryId)}`];
        }),
    );
    expect(sorted).toEqual({
      "-42.10": "expense Groceries",
      "-3.50": "expense Transport",
      "-9.00": "expense Groceries",
      "-12.00": "expense Groceries",
      "1000.00": "income Salary",
    });
    const accounts: { name: string; balance: string }[] = await send(
      page,
      "GET",
      "/accounts",
      null,
    );
    expect(Object.fromEntries(accounts.map((a) => [a.name, a.balance]))).toEqual({
      "Joint EUR": "426.36",
      "Credit card": "0.00",
    });
    expect(categories.find((c) => c.name === "Groceries")!.keywords).toEqual([
      "ALBERT HEIJN",
      "LIDL",
      "BAKKERIJ VAN DE HOEK EN ZONEN AMSTERDAM",
      "JUMBO",
    ]);
  });
});
