import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/** A made-up statement of the joint account with one payment of the mortgage. */
const STATEMENT = [
  "ABNANL2A",
  "940",
  "ABNANL2A",
  ":20:ABN AMRO BANK NV",
  ":25:417164300",
  ":28:00001/1",
  ":60F:C250131EUR4000,00",
  ":61:2502030203D1000,00N658NONREF",
  ":86:/TRTP/SEPA INCASSO/IBAN/NL55INGB0000000001/BIC/INGBNL2A/NAME/BANK N.V./REMI/Hypotheek februari/EREF/X",
  ":62F:C250203EUR3000,00",
  "-",
  "",
].join("\r\n");

/** Takes pictures at three widths, and checks that the page does not scroll sideways. */
async function look(page: Page, name: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 900 });
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${name} at ${width}`).toBe(width);
    for (const part of [".interest", ".repayments"]) {
      const box = await page.locator(part).first().boundingBox();
      expect(box, `${part} is shown`).not.toBeNull();
      expect(box!.x + box!.width, `${part} fits at ${width}`).toBeLessThanOrEqual(width);
    }
    // No column is hidden in a part that scrolls.
    const hidden = await page
      .locator(".scroll")
      .first()
      .evaluate((part) => part.scrollWidth - part.clientWidth);
    expect(hidden, `the repayments at ${width}`).toBe(0);
    if (process.env.SHOTS) {
      const path = `${process.env.SHOTS}/interest-${name}-${width}.png`;
      await page.screenshot({ path, fullPage: true });
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
}

test("a percentage of a mortgage splits its payments, also those of a statement", async ({
  page,
}) => {
  await login(page);
  const opened = { currency: "EUR", openingDate: "2025-01-01" };
  const joint = await post(page, "/accounts", {
    ...opened,
    name: "Joint EUR",
    type: "onBudget",
    openingBalance: "5000.00",
    bankNumber: "NL91ABNA0417164300",
  });
  const mortgage = await post(page, "/accounts", {
    ...opened,
    name: "Mortgage",
    type: "tracking",
    openingBalance: "-120000.00",
    repayments: true,
  });
  await send(page, "PATCH", `/accounts/${mortgage.id}?version=1`, { keywords: ["HYPOTHEEK"] });
  const side = (id: number) => ({ accountId: id, amount: "1000.00", date: "2025-01-02" });
  await post(page, "/transfers", { from: side(joint.id), to: side(mortgage.id) });
  await post(page, `/accounts/${mortgage.id}/value-updates`, {
    date: "2025-01-02",
    change: "-250.00",
    reason: "interest",
  });
  const account = `${URL}/accounts/${mortgage.id}`;
  const debt = page.locator(".title .balance");

  await test.step("the percentage is entered, and says what counts in addition", async () => {
    await page.goto(account);
    await expect(debt).toHaveText("-€119,250.00");
    const fields = page.getByRole("group", { name: "Interest in each repayment" });
    await fields.getByRole("button", { name: "Add a percentage" }).click();
    await expect(fields.getByLabel("From")).toHaveValue("2025-01-01");
    await fields.getByLabel("Percentage", { exact: true }).fill("30");
    await expect(fields.getByRole("status")).toContainText("1 value update since");
    await expect(fields.getByRole("status")).toContainText("-€250.00");
    await look(page, "editing");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await page.getByRole("link", { name: "Mortgage" }).waitFor();
  });

  await test.step("the interest by hand is deleted, and the payment is split", async () => {
    await page.goto(account);
    await expect(debt).toHaveText("-€119,550.00");
    const update = page.getByRole("listitem", { name: "Interest on 2025-01-02" });
    await update.getByRole("button", { name: "Delete" }).click();
    await update.getByRole("group").getByRole("button", { name: "Delete" }).click();
    await expect(debt).toHaveText("-€119,300.00");
    const row = page.getByRole("row", { name: /^0?2 Jan/ });
    await expect(row.locator("td")).toHaveText(["€1,000.00", "€300.00", "€700.00"]);
  });

  await test.step("a statement has another payment", async () => {
    await page.goto(`${URL}/import`);
    await page.getByLabel("File to import").setInputFiles({
      name: "MT940250203.STA",
      mimeType: "application/octet-stream",
      buffer: Buffer.from(STATEMENT, "latin1"),
    });
    const summary = page.getByRole("table", { name: "Per account" });
    await expect(summary.getByRole("row", { name: /^Mortgage/ })).toContainText("-€118,600.00");
    await page.getByRole("button", { name: "Import 1 transaction" }).click();
    await expect(page.locator(".done")).toContainText("Imported 1 transaction.");
  });

  await test.step("the page of the account and the dashboard agree", async () => {
    await page.goto(account);
    await expect(debt).toHaveText("-€118,600.00");
    const total = page.getByRole("row", { name: /^Total/ });
    await expect(total.locator("td")).toHaveText(["€2,000.00", "€600.00", "€1,400.00"]);
    await look(page, "saved");

    await page.goto(`${URL}/?year=2025`);
    const why = page.getByRole("region", { name: "Why wealth changed in 2025" });
    await why.getByText("By account").click();
    const row = why.locator(".investments tr", {
      has: page.getByRole("rowheader", { name: "Mortgage" }),
    });
    await expect(row).toContainText("€600.00");
    await expect(row).toContainText("€118,600.00");
  });
});
