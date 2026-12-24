import { expect, type Page, test } from "@playwright/test";
import { clean, login, post, send, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 1440, height: 900 } });

/**
 * A made-up statement of the savings account: money from the joint account, the bank's costs,
 * a payout of a broker and the interest of the bank.
 */
const STATEMENT = [
  "ABNANL2A",
  "940",
  "ABNANL2A",
  ":20:ABN AMRO BANK NV",
  ":25:123456789",
  ":28:00001/1",
  ":60F:C241219EUR5100,00",
  ":61:2412201220C500,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL91ABNA0417164300/BIC/ABNANL2A/NAME/J DE VRIES/REMI/Saving/EREF/X",
  ":61:2412311231D1,50N426NONREF",
  ":86:ABN AMRO BANK N.V.               KOSTEN SPAARREKENING        1,50",
  ":61:2412211221C40,00N658NONREF",
  ":86:/TRTP/SEPA OVERBOEKING/IBAN/NL55INGB0000000001/BIC/INGBNL2A/NAME/BROKER N.V./REMI/Payout/EREF/X",
  ":61:2412311231C8,20N426NONREF",
  ":86:ABN AMRO BANK N.V.               RENTE                       8,20",
  ":62F:C241231EUR5646,70",
  "-",
  "",
].join("\r\n");

/** The texts of the cells of a row of the wealth of the year, by the name of its account. */
async function investment(page: Page, name: string): Promise<string[]> {
  const row = page.locator("[aria-labelledby=why-year] .investments tr", { has: page.getByRole("rowheader", { name }) });
  return row.locator("td").allTextContents();
}

async function recordByHand(page: Page) {
  const form = page.getByRole("form", { name: "Update value" });
  await form.getByRole("button", { name: "Change" }).click();
  await form.getByLabel("Change").fill("12.34");
  await expect(form.getByLabel("Reason")).toHaveValue("interest");
  await form.getByLabel("On date").fill("2024-12-10");
  await form.getByLabel("Payee").fill("ABN AMRO");
  await form.getByRole("button", { name: "Record change" }).click();
  const list = page.getByRole("region", { name: "Value updates" });
  await expect(list.getByRole("listitem", { name: "Interest on 2024-12-10" })).toBeVisible();

  await form.getByRole("button", { name: "New value" }).click();
  await form.getByLabel("Worth now").fill("5100");
  await form.getByLabel("On date").fill("2024-12-15");
  await form.getByRole("button", { name: "Update value" }).click();
  const market = list.getByRole("listitem", { name: "Market change on 2024-12-15" });
  await expect(market).toContainText("+€87.66");
}

test("value changes by hand and from a statement, on the dashboard", async ({ page }) => {
  await login(page);
  const joint = await post(page, "/accounts", {
    name: "Joint EUR",
    currency: "EUR",
    type: "onBudget",
    openingBalance: "1000.00",
    openingDate: "2024-12-01",
    bankNumber: "NL91ABNA0417164300",
  });
  const savings = await post(page, "/accounts", {
    name: "Savings",
    currency: "EUR",
    type: "tracking",
    openingBalance: "5000.00",
    openingDate: "2024-12-01",
    bankNumber: "NL02ABNA0123456789",
  });

  await test.step("interest and a stated value are recorded by hand", async () => {
    await page.goto(`${URL}/accounts/${savings.id}`);
    await recordByHand(page);
  });

  await test.step("the reason of the stated value is changed", async () => {
    const list = page.getByRole("region", { name: "Value updates" });
    const market = list.getByRole("listitem", { name: "Market change on 2024-12-15" });
    await market.getByRole("button", { name: "Edit" }).click();
    const editor = page.getByRole("form", { name: "Change the value update of 2024-12-15" });
    await editor.getByLabel("Reason").selectOption("interest");
    await editor.getByLabel("Note").fill("Bonus interest");
    await editor.getByRole("button", { name: "Save" }).click();
    const changed = list.getByRole("listitem", { name: "Interest on 2024-12-15" });
    await expect(changed).toContainText("Bonus interest");
  });

  await test.step("a statement of the account is imported and one payout sorted", async () => {
    await page.goto(`${URL}/import`);
    await page.getByLabel("File to import").setInputFiles({
      name: "MT940241231.STA",
      mimeType: "application/octet-stream",
      buffer: Buffer.from(STATEMENT, "latin1"),
    });
    await page.getByRole("table", { name: "Rows of the file" }).waitFor();
    await expect(page.getByRole("button", { name: /^Type of line 12: interest/ })).toBeVisible();
    await expect(page.getByRole("button", { name: /^Type of line 10: costs/ })).toBeVisible();
    await page.getByRole("button", { name: /^Type of line 12:/ }).click();
    const editor = page.getByRole("group", { name: "Line 12" });
    await editor.getByLabel("Reason").selectOption("dividend");
    await expect(page.getByText("Checking…")).toHaveCount(0);
    await expect(page.getByRole("button", { name: /^Type of line 12: dividend/ })).toBeVisible();
    await editor.getByRole("button", { name: "Done" }).click();
    await page.getByRole("button", { name: /^Import 4 / }).click();
    await expect(page.locator(".done")).toContainText("Imported 4");
  });

  await test.step("the dashboard shows each amount in its column", async () => {
    await page.goto(`${URL}/?year=2024`);
    const section = page.getByRole("region", { name: "Why wealth changed in 2024" });
    await section.getByText("By account").click();
    expect(await investment(page, "Savings")).toEqual([
      "€0.00",
      "€500.00",
      "€108.20",
      "€40.00",
      "-€1.50",
      "·",
      "€5,000.00",
      "€5,646.70",
    ]);
    // The transfer to the savings changed the funds. Nothing changed income or costs.
    const board = await send(page, "GET", "/dashboard?year=2024&month=2024-12", null);
    const euros = board.currencies.find((c: { currency: string }) => c.currency === "EUR");
    const { income, costs, transfers, funds } = euros.total;
    expect([income, costs, transfers, funds]).toEqual(["0.00", "0.00", "-500.00", "500.00"]);
    const accounts: { id: number; balance: string }[] = await send(page, "GET", "/accounts", null);
    expect(accounts.find((a) => a.id === savings.id)!.balance).toBe("5646.70");
    expect(accounts.find((a) => a.id === joint.id)!.balance).toBe("500.00");
  });
});

/** Several years of value updates in accounts with long names. */
async function history(page: Page) {
  const accounts = [
    ["Brokerage account of the whole family at the bank", "USD", "12000.00"],
    ["Savings for the renovation of the kitchen", "EUR", "8000.00"],
    ["Mortgage of the house in the old town", "EUR", "-180000.00"],
  ] as const;
  const ids: number[] = [];
  for (const [name, currency, opening] of accounts) {
    const account = await post(page, "/accounts", {
      name,
      currency,
      type: "tracking",
      openingBalance: opening,
      openingDate: "2023-01-01",
    });
    ids.push(account.id);
  }
  const [brokerage, savings, mortgage] = ids as [number, number, number];
  for (const year of [2023, 2024, 2025]) {
    for (const [account, date, change, reason, payee] of [
      [brokerage, `${year}-03-31`, "41.20", "dividend", "Broker N.V."],
      [brokerage, `${year}-06-30`, "-3.75", "costs", "Broker N.V."],
      [brokerage, `${year}-09-30`, "38.90", "dividend", "Broker N.V."],
      [savings, `${year}-12-31`, "152.18", "interest", "ABN AMRO BANK N.V."],
      [mortgage, `${year}-12-31`, "-3720.00", "interest", "ABN AMRO BANK N.V."],
    ] as const) {
      await post(page, `/accounts/${account}/value-updates`, { date, change, reason, payee });
    }
    await post(page, `/accounts/${brokerage}/value-updates`, {
      date: `${year}-12-31`,
      value: String(13000 + (year - 2023) * 900),
      note: `Statement of December ${year}, with a long note about the holdings`,
    });
  }
  return brokerage;
}

test("the account page and the section fit every screen", async ({ page }) => {
  await login(page);
  const brokerage = await history(page);
  for (const [name, address] of [
    ["account", `/accounts/${brokerage}`],
    ["dashboard", "/?year=2025"],
  ] as const) {
    await page.goto(`${URL}${address}`);
    const shown =
      name === "account"
        ? page.getByRole("region", { name: "Value updates" })
        : page.getByRole("region", { name: "Why wealth changed in 2025" });
    await expect(shown).toBeVisible();
    if (name === "dashboard") {
      for (const table of await page.getByText("By account").all()) await table.click();
    }
    for (const width of [1920, 1440, 1024, 360]) {
      await page.setViewportSize({ width, height: 900 });
      const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
      expect(sideways, `${name} at ${width}`).toBe(width);
      if (name === "dashboard") {
        // The names of the accounts stay in place when the table scrolls.
        const frame = shown.locator(".scroll");
        await frame.evaluate((element) => element.scrollTo({ left: element.scrollWidth }));
        const header = shown.getByRole("rowheader", { name: /^Savings for the renovation/ });
        const box = await header.boundingBox();
        expect(box!.x, `the name is visible at ${width}`).toBeGreaterThanOrEqual(0);
        await frame.evaluate((element) => element.scrollTo({ left: 0 }));
      }
      if (process.env.SHOTS) {
        const path = `${process.env.SHOTS}/investments-${name}-${width}.png`;
        await page.screenshot({ path, fullPage: true });
      }
    }
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});
