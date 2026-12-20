import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

const HEADER = "Date,Account,Amount,Type,Category,Payee,Note,Tags,Group";

/**
 * A made-up file of 600 rows, lines 2 to 601: shopping in "Joint EUR", and every 50th line in
 * "Savings". Each line in `wrong` gets the error that `wrong` gives it.
 */
function file(wrong: Record<number, (line: number) => string>): string {
  const lines = [HEADER];
  for (let line = 2; line <= 601; line++) {
    const account = line % 50 === 0 ? "Savings" : "Joint EUR";
    const good = `2026-03-02,${account},-1.25,expense,Groceries,Shop ${line},,,`;
    lines.push(wrong[line]?.(line) ?? good);
  }
  return lines.join("\n") + "\n";
}

const noType = (line: number) => `2026-03-02,Joint EUR,-1.25,,Groceries,Shop ${line},,,`;
const badDate = (line: number) => `02-03-2026,Joint EUR,-1.25,expense,Groceries,Shop ${line},,,`;
const archived = (line: number) => `2026-03-02,Joint EUR,-1.25,expense,Old shop,Shop ${line},,,`;

async function choose(page: Page, text: string) {
  await page.getByLabel("File to import").setInputFiles({
    name: "long.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(text),
  });
  await page.getByRole("table", { name: "Rows of the file" }).waitFor();
}

async function setUp(page: Page) {
  await login(page);
  for (const name of ["Joint EUR", "Savings"]) {
    await post(page, "/accounts", {
      name,
      currency: "EUR",
      type: "onBudget",
      openingBalance: "1000.00",
      openingDate: "2026-01-01",
    });
  }
  await post(page, "/categories", { type: "expense", name: "Groceries" });
  const old = await post(page, "/categories", { type: "expense", name: "Old shop" });
  await send(page, "PATCH", `/categories/${old.id}?version=${old.version}`, { archived: true });
}

test("the rows with errors of a long file are found from the message", async ({ page }) => {
  await setUp(page);
  await page.goto(`${URL}/import`);
  await choose(page, file({ 12: archived, 450: noType, 590: badDate }));
  const message = page.getByRole("alert");
  await expect(message).toContainText("3 rows have errors: lines 12, 450 and 590.");

  await test.step("a line beyond the first 200 rows, hidden by the account, is gone to", async () => {
    await page.getByLabel("Account").selectOption({ label: "Savings" });
    await expect(page.getByRole("rowheader", { name: "450, has an error" })).toHaveCount(0);
    await message.getByRole("button", { name: "Go to line 450" }).click();
    const header = page.getByRole("rowheader", { name: "450, has an error" });
    await expect(header).toBeFocused();
    await expect(header).toBeInViewport();
    await expect(page.getByLabel("Account")).toHaveValue("");
    const row = page.getByRole("row", { name: /^450, has an error/ });
    await expect(row).toContainText("Shop 450");
  });

  await test.step("Show only these lists the three rows", async () => {
    await message.getByRole("button", { name: "Show only these" }).click();
    const headers = page.locator(".import-rows tbody th[scope=row]");
    await expect(headers).toHaveText([
      "12, has an error",
      "450, has an error",
      "590, has an error",
    ]);
    await expect(message.getByRole("button", { name: "Show only these" })).toHaveCount(0);
  });

  await test.step("an archived category fixed on the page leaves the list", async () => {
    await page.getByRole("button", { name: /^Category of line 12:/ }).click();
    const editor = page.getByRole("group", { name: "Line 12" });
    await editor.getByLabel("Category", { exact: true }).selectOption("Groceries");
    await expect(page.getByText("Checking…")).toHaveCount(0);
    await expect(message).toContainText("2 rows have errors: lines 450 and 590.");
  });
});

test("the message and the marked rows on every screen", async ({ page }) => {
  await setUp(page);
  const wrong: Record<number, (line: number) => string> = {};
  for (let line = 7; line <= 601; line += 15) wrong[line] = line % 2 ? badDate : noType;
  await page.goto(`${URL}/import`);
  await choose(page, file(wrong));
  const message = page.getByRole("alert");
  await expect(message).toContainText("40 rows have errors: lines 7, 22, 37,");
  await expect(message).toContainText("and 30 more.");

  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${URL}/import`);
    await choose(page, file(wrong));
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `the page at ${width}`).toBe(width);
    await message.scrollIntoViewIfNeeded();
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/errors-message-${width}.png` });
    }
    await message.getByRole("button", { name: "Go to line 142" }).click();
    const header = page.getByRole("rowheader", { name: "142, has an error" });
    await expect(header).toBeFocused();
    await expect(header).toBeInViewport();
    if (width === 360) {
      // The mark is on the row header, which stays when the table scrolls sideways.
      const frame = page.locator(".wide-table", { has: page.locator(".import-rows") });
      await frame.evaluate((element) => element.scrollTo({ left: element.scrollWidth }));
      await expect.poll(() => frame.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
      const box = (await header.boundingBox())!;
      expect(box.x, "the line number stays in view").toBeGreaterThanOrEqual(0);
    }
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/errors-rows-${width}.png` });
    }
  }
});
