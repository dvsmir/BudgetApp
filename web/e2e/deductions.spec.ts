import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeAll(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** Made by the service tests: gross 6340.00 with 240.00 for earlier months, and 3880.00 paid. */
const PAYSLIP = "../server/tests/fixtures/payslip-2026.pdf";

/** The name of each row of a source with its amounts of the year and of March. */
const rows = (page: Page, source: string) =>
  page
    .getByRole("region", { name: `${source}, EUR` })
    .locator(".deductions-table tr:has(td)")
    .evaluateAll((all) =>
      all.map((row) => {
        const cells = [...row.children].map((cell) => cell.textContent);
        return cells[1] === cells[4] ? `${cells[0]} ${cells[1]}` : cells.join(" | ");
      }),
    );

/** Everything that must stay the same when pay details are saved. */
const others = async (page: Page) =>
  JSON.stringify([
    await send(page, "GET", "/dashboard?year=2026&month=2026-04", undefined),
    await send(page, "GET", "/budget?month=2026-03&currentMonth=2026-03", undefined),
    await send(page, "GET", "/accounts", undefined),
  ]);

/** Neither the page nor any control reaches beyond the screen. */
async function fits(page: Page, what: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 800 });
    const wide = await page.evaluate(() => {
      const screen = document.documentElement.clientWidth;
      const out = [...document.querySelectorAll("main *")]
        .filter((element) => !element.closest(".scroll"))
        .filter((element) => {
          const { left, right, width } = element.getBoundingClientRect();
          return width > 0 && (right > screen + 1 || left < -1);
        })
        .map((element) => element.outerHTML.slice(0, 80));
      return { page: document.documentElement.scrollWidth - screen, out };
    });
    expect(wide, `${what} at ${width}`).toEqual({ page: 0, out: [] });
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/${what}-${width}.png`, fullPage: true });
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test("a payslip and a commission explain the income of March", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-04-15T12:00:00"));
  await login(page);
  await post(page, "/accounts", {
    name: "Bank",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "0.00",
    openingDate: "2026-01-01",
  });
  await post(page, "/categories", { type: "income", name: "Salary" });
  await post(page, "/categories", { type: "income", name: "Lessons" });

  await test.step("the payslip is saved before the salary", async () => {
    await page.goto(`${URL}/deductions?year=2026`);
    await page.getByLabel("Add payslips (PDF)").setInputFiles(PAYSLIP);
    const slip = page.getByRole("region", { name: "payslip-2026.pdf" });
    await expect(slip.getByLabel("Paid by")).toHaveValue("EXAMPLE WORKS B.V.");
    await expect(slip.getByLabel("Period")).toHaveValue("March 2026");
    await expect(slip.getByLabel("Description of line 4")).toHaveValue(
      "Insurance allow. (retroactive)",
    );
    await expect(slip.getByLabel("Amount of line 4")).toHaveValue("240.00");
    await expect(slip.locator(".pay-sums dd")).toHaveText(["€6,340.00", "-€2,460.00", "€3,880.00"]);
    await expect(slip.getByRole("button", { name: "Save" })).toBeDisabled();
    await fits(page, "payslip");
    await slip.getByLabel("Group of line 6").selectOption("Other deduction");
    await slip.getByRole("button", { name: "Save" }).click();
    await expect(slip.getByText("Saved.")).toBeVisible();
    const open = page.getByRole("region", { name: "Not counted yet" });
    await expect(open).toContainText("Waiting for the money");
    await expect(page.locator(".deductions-table")).toHaveCount(0);
  });

  await test.step("the salary is imported", async () => {
    const file = `Date,Account,Amount,Type,Category,Payee
2026-02-25,Bank,3700.00,income,Salary,Example Works
2026-03-25,Bank,3880.00,income,Salary,Example Works
2026-03-10,Bank,95.88,income,Lessons,Payment service
2026-03-20,Bank,70.00,income,Lessons,A client
2026-03-28,Bank,300.00,income,Salary,Child benefit
`;
    await page.goto(`${URL}/import`);
    const buffer = Buffer.from(file);
    await page
      .getByLabel("File to import")
      .setInputFiles({ name: "march.csv", mimeType: "text/csv", buffer });
    await page.getByRole("button", { name: /^Import 5/ }).click();
    await expect
      .poll(async () => (await send(page, "GET", "/accounts", undefined))[0].balance)
      .toBe("8045.88");
  });
  const before = await others(page);

  await test.step("the waiting payslip is connected", async () => {
    await page.goto(`${URL}/?year=2026`);
    await page.getByRole("link", { name: "Before taxes and deductions" }).click();
    await expect(page.getByRole("heading", { name: "Deductions 2026" })).toBeVisible();
    await expect(page.getByRole("navigation").locator("[aria-current]")).toHaveText("Deductions");
    // No payment is known to have deductions until the payslip is connected.
    await expect(page.locator(".deductions-table")).toHaveCount(0);
    await page.getByRole("link", { name: /EXAMPLE WORKS/ }).click();
    await expect(page.getByRole("checkbox", { name: /Equals the net amount/ })).toBeChecked();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("heading", { name: "Deductions 2026" })).toBeVisible();
    await expect(page.getByRole("region", { name: "Not counted yet" })).toHaveCount(0);
  });

  await test.step("the commissions of a payout are entered", async () => {
    await page.getByRole("navigation").getByRole("link", { name: "Transactions" }).click();
    await page.getByRole("link", { name: /Payment service/ }).click();
    await page.getByRole("link", { name: "Add gross pay and deductions" }).click();
    await expect(page.getByLabel("Paid by")).toHaveValue("Payment service");
    await expect(page.getByRole("checkbox", { name: /95\.88/ })).toBeChecked();
    // The client paid 100.00 and the service kept 3.00. The rest is the conversion.
    await page.getByLabel("Amount of line 1").fill("100");
    await page.getByLabel("Amount of line 2").fill("3");
    await expect(page.getByLabel("Amount of line 3")).toHaveAttribute("placeholder", "1.12");
    await expect(page.locator(".pay-sums dd")).toHaveText(["€100.00", "-€4.12", "€95.88"]);
    await fits(page, "form");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("heading", { name: "Deductions 2026" })).toBeVisible();
  });

  await test.step("every amount is right, and nothing else changed", async () => {
    await expect(page.locator(".deductions-table").first().locator("thead th")).toHaveText([
      "What",
      "Year",
      "Jan",
      "Feb",
      "Mar",
      "Apr",
    ]);
    // Salary 5000 + 400, and allowances 700 + 240. The client who paid directly is not
    // here. February has a salary without its payslip, and March has other income of this category.
    expect(await rows(page, "Salary")).toEqual([
      "Gross +€6,340.00",
      "Salary +€5,000.00",
      "Holiday allowance +€400.00",
      "Insurance allow. +€940.00",
      "Taxes and deductions -€2,460.00",
      "Wage tax -€1,550.00",
      "Spec tax rate -€710.00",
      "Sports club -€200.00",
      "Arrived | €7,880.00€4,000.00 without breakdown | · | €3,700.00 | €4,180.00€300.00 without breakdown | ·",
    ]);
    expect(await rows(page, "Lessons")).toEqual([
      "Gross +€100.00",
      "Client payment +€100.00",
      "Taxes and deductions -€4.12",
      "Service commission -€3.00",
      "Conversion commission -€1.12",
      "Arrived €95.88",
    ]);
    const february = page.locator(".deductions-table tbody td:nth-child(4)");
    expect(new Set(await february.allTextContents())).toEqual(new Set([""]));
    expect(await others(page)).toBe(before);
  });

  await test.step("the page fits, and the names stay visible", async () => {
    await page.getByText("Without breakdown: payslip or commissions missing (2)").click();
    await expect(page.getByRole("link", { name: /Example Works.*3,700/ })).toBeVisible();
    await fits(page, "deductions");
    await page.setViewportSize({ width: 360, height: 800 });
    const name = page.locator(".deductions-table").getByRole("rowheader", { name: "Wage tax" });
    const x = (await name.boundingBox())!.x;
    await page.locator(".scroll").first().evaluate((frame) => (frame.scrollLeft = frame.scrollWidth));
    expect(await page.locator(".scroll").first().evaluate((frame) => frame.scrollLeft)).toBeGreaterThan(50);
    expect(Math.abs((await name.boundingBox())!.x - x)).toBeLessThan(1);
    await expect(page.locator(".deductions-table tbody td:last-child").first()).toBeInViewport();
    await page.setViewportSize({ width: 1440, height: 900 });
  });

  await test.step("what arrived leads to the payslip", async () => {
    await page.locator(".source").first().getByRole("link", { name: "€4,180.00" }).click();
    await page.getByRole("link", { name: /Example Works/ }).click();
    await page.getByRole("link", { name: "Gross pay and deductions" }).click();
    await expect(page.getByLabel("Paid by")).toHaveValue("EXAMPLE WORKS B.V.");
    await page.goto(`${URL}/deductions?year=2026`);
  });

  await test.step("the same payslip is recognized, and a deleted one leaves the salary", async () => {
    const slip = page.getByRole("region", { name: "payslip-2026.pdf" });
    await page.getByLabel("Add payslips (PDF)").setInputFiles(PAYSLIP);
    await expect(slip).toContainText("already saved");
    await slip.getByRole("link", { name: "Open March 2026" }).click();
    await page.getByRole("button", { name: "Delete" }).click();
    await page.getByRole("button", { name: /delete/i }).last().click();
    await expect(page.getByRole("heading", { name: "Deductions 2026" })).toBeVisible();
    await expect(page.locator(".source")).toHaveCount(1);
    expect(await rows(page, "Lessons")).toContain("Arrived €95.88");
    expect(await others(page)).toBe(before);
  });
});

test("a file that is not a payslip is refused with a reason", async ({ page }) => {
  await login(page);
  await page.goto(`${URL}/deductions`);
  const buffer = readFileSync("e2e/deductions.spec.ts");
  await page
    .getByLabel("Add payslips (PDF)")
    .setInputFiles({ name: "notes.pdf", mimeType: "application/pdf", buffer });
  const slip = page.getByRole("region", { name: "notes.pdf" });
  await expect(slip.getByRole("alert")).toContainText("This file is not a PDF.");
  await slip.getByRole("link", { name: "Enter it by hand" }).click();
  await expect(page.getByRole("heading", { name: "Add deductions" })).toBeVisible();
});
