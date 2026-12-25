import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, save, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);

/** A month counted from the current one, as `2026-12` and as the screens show it. */
function month(offset: number) {
  const now = new Date();
  const first = new Date(Date.UTC(now.getFullYear(), now.getMonth() + offset, 1));
  const name = new Intl.DateTimeFormat("en-GB", { month: "long", timeZone: "UTC" }).format(first);
  return { id: first.toISOString().slice(0, 7), name };
}
const [last, current, next] = [month(-1), month(0), month(1)];

const summary = async (page: Page) =>
  (await page.locator(".summary > div").allInnerTexts()).map((line) => line.replace(/\s+/g, " "));
const field = (page: Page, label: string) => page.locator(`input[aria-label^="${label} in"]`);
const shot = async (page: Page, name: string) => {
  if (process.env.SHOTS) {
    await page.screenshot({ path: `${process.env.SHOTS}/${name}.png`, fullPage: true });
  }
};

test("a month is planned before its money is there", async ({ page }) => {
  await login(page);
  const account = (name: string, type: string, openingBalance: string) =>
    post(page, "/accounts", {
      name,
      currency: "EUR",
      type,
      openingBalance,
      openingDate: `${last.id}-01`,
    });
  const bank = await account("Bank", "onBudget", "1000.00");
  await account("Savings", "tracking", "0.00");
  await account("Flat", "tracking", "200000.00");
  const groceries = await post(page, "/categories", { type: "expense", name: "Groceries" });
  await post(page, "/categories", { type: "expense", name: "Travel" });
  const salary = await post(page, "/categories", { type: "income", name: "Salary" });
  const add = (type: string, date: string, amount: string, categoryId: number) =>
    post(page, "/transactions", {
      accountId: bank.id,
      date,
      amount: type === "expense" ? `-${amount}` : amount,
      lines: [{ type, amount, categoryId }],
    });
  await add("expense", `${last.id}-20`, "200.00", groceries.id);
  await add("income", `${last.id}-25`, "3000.00", salary.id);

  await test.step("without plans, there is one amount", async () => {
    await page.goto(`${URL}/budget`);
    await page.getByRole("button", { name: "Start" }).click();
    await expect.poll(() => summary(page)).toEqual(["Ready to assign €3,800.00"]);
  });

  await test.step("plan the usual salary and assign more than there is", async () => {
    await field(page, "Plan Salary").click();
    await page.getByRole("button", { name: "Average €3,000.00" }).click();
    await expect(field(page, "Plan Salary")).toHaveValue("3000.00");
    await page.keyboard.press("Enter");
    // Enter goes on to the first category.
    await expect(field(page, "Assign to Groceries")).toBeFocused();
    await expect(page.getByRole("button", { name: "Average €200.00" })).toBeVisible();
    await expect
      .poll(() => summary(page))
      .toEqual([`Left to assign in ${current.name} €6,800.00`, "Ready to assign now €3,800.00"]);
    await page.keyboard.type("4000");
    await page.keyboard.press("Enter");
    await expect
      .poll(() => summary(page))
      .toEqual([
        `Left to assign in ${current.name} €2,800.00`,
        "Ready to assign now €0.00",
        "Waiting for planned income €200.00",
      ]);
  });

  const afterSavings = [
    `Left to assign in ${current.name} €2,500.00`,
    "Ready to assign now €0.00",
    "Waiting for planned income €500.00",
  ];
  const reminder = page.getByRole("link", { name: "Move €300.00 to Savings" });
  await test.step("plan savings and make the transfer", async () => {
    await field(page, "Plan Savings").fill("300");
    await page.keyboard.press("Enter");
    await expect.poll(() => summary(page)).toEqual(afterSavings);
    await shot(page, "plan-1280");
    await reminder.click();
    await expect(page.getByLabel("From account").locator("option:checked")).toHaveText("Bank (EUR)");
    await expect(page.getByLabel("To account").locator("option:checked")).toHaveText(
      "Savings (EUR)",
    );
    await save(page);
    await page.goto(`${URL}/budget`);
    await expect.poll(() => summary(page)).toEqual(afterSavings);
    await expect(reminder).toHaveCount(0);
    await expect(page.getByRole("link", { name: "Moved for Savings: €300.00" })).toBeVisible();
  });

  await test.step("the salary arrives, a little lower", async () => {
    await add("income", `${current.id}-01`, "2900.00", salary.id);
    await page.reload();
    await expect
      .poll(() => summary(page))
      .toEqual([`Left to assign in ${current.name} €2,500.00`, "Ready to assign now €2,400.00"]);
    await page.getByRole("link", { name: "Received for Salary: €2,900.00" }).click();
    await expect(page.locator("a.entry")).toHaveCount(1);
    await page.goBack();
  });

  await test.step("copy it to the next month, which needs more than it gets", async () => {
    await page.getByRole("link", { name: "Next month" }).click();
    await page.getByRole("button", { name: `Copy ${current.name}` }).click();
    await expect(
      page.getByText(
        /Assign €4,000\.00, plan income of €3,000\.00 and plan savings of €300\.00 as in/,
      ),
    ).toBeVisible();
    await page.getByRole("button", { name: `Copy ${current.name}` }).click();
    await expect
      .poll(() => summary(page))
      .toEqual([`Left to assign in ${next.name} €1,200.00`, "Ready to assign now €1,100.00"]);
    await expect(reminder).toHaveCount(0);

    await page.getByRole("button", { name: "Travel", exact: true }).click();
    await page.getByLabel("Move from").selectOption({ label: "Left to Assign: €1,200.00" });
    await page.getByLabel("Amount to move").fill("200");
    await page.getByRole("button", { name: "Move", exact: true }).click();
    await expect
      .poll(() => summary(page))
      .toEqual([`Left to assign in ${next.name} €1,000.00`, "Ready to assign now €900.00"]);
    await page.getByRole("link", { name: "Previous month" }).click();
    await expect
      .poll(() => summary(page))
      .toEqual([
        `Left to assign in ${current.name} €1,000.00`,
        "Ready to assign now €900.00",
        "Assigned in later months €4,200.00",
      ]);
  });

  await test.step("everything fits at each width", async () => {
    // Something is still to move again.
    await field(page, "Plan Savings").fill("1300");
    await page.keyboard.press("Enter");
    await expect(page.getByRole("link", { name: "Move €1,000.00 to Savings" })).toBeVisible();
    for (const width of [1920, 1024, 360]) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`${URL}/budget`);
      await page.getByRole("region", { name: "Savings accounts" }).waitFor();
      if (width > 360) {
        await field(page, "Assign to Groceries").click();
      } else {
        await page.getByRole("button", { name: /^Planned for Salary/ }).click();
      }
      await expect(page.getByRole("button", { name: /^Average/ })).toBeVisible();
      const wide = await page.evaluate(() => document.documentElement.scrollWidth);
      expect(wide).toBeLessThanOrEqual(width);
      await shot(page, `budget-plans-${width}`);
      if (width > 360) {
        await page.getByRole("button", { name: "Travel", exact: true }).click();
        await field(page, "Assign to Groceries").click();
        await shot(page, `budget-plans-beside-${width}`);
      }
    }
  });
});
