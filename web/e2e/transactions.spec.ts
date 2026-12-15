import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, startEmpty, URL } from "./container";

test.beforeAll(startEmpty);
test.afterAll(clean);

async function setUp(page: Page) {
  await login(page);
  const bank = await post(page, "/accounts", {
    name: "Bank",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "1000.00",
    openingDate: "2026-12-01",
  });
  const food = await post(page, "/categories", { type: "expense", name: "Groceries" });
  const trip = await post(page, "/tags", { name: "Holiday" });
  for (let day = 1; day <= 12; day++) {
    await post(page, "/transactions", {
      accountId: bank.id,
      date: `2026-12-${String(day).padStart(2, "0")}`,
      amount: `-${day}.50`,
      payee: day % 3 === 0 ? "Hausratversicherungsgesellschaft and more" : `Shop ${day}`,
      note:
        day % 2 === 0
          ? "A longer note that says what this was for, so that the column needs room"
          : null,
      lines: [{ type: "expense", amount: `${day}.50`, categoryId: food.id, tagIds: [trip.id] }],
    });
  }
}

/** Where the list is and how wide it is, and the widths of the columns of its first row. */
const measure = (page: Page) =>
  page.evaluate(() => {
    const list = document.querySelector(".beside > .list")!.getBoundingClientRect();
    const row = document.querySelector(".entry")!;
    return {
      left: Math.round(list.left),
      width: Math.round(list.width),
      columns: [...row.children].map((cell) => Math.round(cell.getBoundingClientRect().width)),
    };
  });

test("the list keeps its width when a transaction opens beside it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await setUp(page);
  await page.goto(`${URL}/transactions`);
  const row = page.getByRole("link", { name: /Shop 2/ });
  await expect(row.locator(".notes")).toContainText("A longer note");
  await expect(row.locator(".tags")).toHaveText("#Holiday");
  await expect(row).not.toContainText("anna");
  const closed = await measure(page);
  // The note has the widest column of the text.
  const [, name, category, note, tags, account] = closed.columns as number[];
  expect(note).toBeGreaterThan(Math.max(name!, category!, tags!, account!));

  await row.click();
  await expect(page.locator(".side")).toContainText("Added by anna");
  expect(await measure(page)).toEqual(closed);
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/transactions-1440-open.png` });
  }
  await page.locator(".side").getByRole("link", { name: "Close" }).click();
  await expect(page.locator(".side")).toHaveCount(0);
  expect(await measure(page)).toEqual(closed);

  for (const width of [1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${URL}/transactions`);
    await page.getByRole("link", { name: /Shop 2/ }).click();
    await expect(page.locator(".side")).toBeVisible();
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${width}`).toBe(width);
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/transactions-${width}-open.png` });
      await page.goto(`${URL}/transactions`);
      await page.getByRole("link", { name: /Shop 2/ }).waitFor();
      await page.screenshot({ path: `${process.env.SHOTS}/transactions-${width}.png` });
    }
  }
});
