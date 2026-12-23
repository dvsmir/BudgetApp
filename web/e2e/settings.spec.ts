import { expect, type Page, test } from "@playwright/test";
import { clean, login, send, settings, startEmpty, URL } from "./container";

test.beforeEach(startEmpty);
test.afterAll(clean);
test.use({ viewport: { width: 360, height: 740 } });

const LIVING = ["Groceries", "Eating out", "Rent", "Energy", "Insurance", "Clothes", "Transport"];

/** A made-up configuration file, long enough that the sections do not fit on one screen. */
const CONFIGURATION = [
  "Type,Name,Group,Keywords,Currency,Opening balance,Opening date,Number,Repayments,Interest",
  ...LIVING.map((name) => `expense,${name},Living,${name.toUpperCase()} SHOP; ${name} BV,,,,,,`),
  "expense,Holidays,Fun,,,,,,,",
  "expense,Gifts,,,,,,,,",
  "income,Salary,,ACME,,,,,,",
  "account,Joint EUR,,,EUR,1200.00,2024-12-02,NL91ABNA0417164300,,",
  "account,Credit card,,ICS,EUR,-627.04,2024-12-02,,,",
  "tracking,Savings,,,EUR,5000.00,2024-12-02,,,",
  "",
].join("\n");

/** Takes pictures at three widths, and checks that the page does not scroll sideways. */
async function look(page: Page, name: string) {
  for (const width of [1440, 1024, 360]) {
    await page.setViewportSize({ width, height: 740 });
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(sideways, `${name} at ${width}`).toBe(width);
    if (process.env.SHOTS) {
      const path = `${process.env.SHOTS}/settings-${name}-${width}.png`;
      await page.screenshot({ path, fullPage: true });
    }
  }
}

test("a household is configured on one page", async ({ page }) => {
  await login(page);
  await settings(page, "load a configuration file");
  const file = page.getByRole("region", { name: "Configuration file" });
  await expect(file.getByRole("heading")).toBeInViewport();
  await look(page, "empty");

  await test.step("a loaded file shows in the sections above it", async () => {
    await page.getByLabel("Load configuration").setInputFiles({
      name: "configuration.csv",
      mimeType: "text/csv",
      buffer: Buffer.from(CONFIGURATION, "utf8"),
    });
    const question = page.getByRole("group", { name: "Load the configuration" });
    await expect(question).toContainText("creates 2 groups, 10 categories and 3 accounts");
    await look(page, "question");
    await question.getByRole("button", { name: "Load" }).click();
    await expect(page.getByRole("status")).toHaveText("The configuration is loaded.");
    const accounts = page.getByRole("region", { name: "Accounts" });
    await expect(accounts.getByRole("link", { name: /Joint EUR/ })).toContainText("€1,200.00");
    await expect(page.getByRole("region", { name: "Living" })).toContainText("Groceries");
    await send(page, "POST", "/tags", { name: "Renovation" });
    const card = (await send(page, "GET", "/accounts", null)).find(
      (a: { name: string }) => a.name === "Credit card",
    );
    const path = `/accounts/${card.id}?version=${card.version}`;
    await send(page, "PATCH", path, { archived: true });
  });

  const sections = ["Accounts", "Categories", "Tags", "Configuration file"];
  const heading = (name: string) => page.getByRole("heading", { name, exact: true, level: 2 });

  await test.step("the links and the old addresses lead to the sections", async () => {
    for (const name of sections) {
      await page.goto(`${URL}/settings`);
      await page.getByRole("list", { name: "Sections" }).getByRole("link", { name }).click();
      await expect(heading(name)).toBeInViewport();
      await expect(heading(name)).toBeFocused();
    }
    for (const name of ["Accounts", "Categories", "Tags"]) {
      await page.goto(`${URL}/${name.toLowerCase()}`);
      await expect(heading(name)).toBeInViewport();
      expect(page.url()).toBe(`${URL}/settings#${name.toLowerCase()}`);
    }
    // The menu leads back to the top.
    await page.getByRole("navigation").getByRole("link", { name: "Settings" }).click();
    await expect(page.getByRole("heading", { name: "Settings" })).toBeInViewport();
    await look(page, "filled");
  });

  await test.step("an account opens from the page and leads back to it", async () => {
    await page.getByRole("link", { name: /Savings/ }).click();
    await page.getByLabel("Name").fill("Reserve");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("link", { name: /Reserve/ })).toBeInViewport();
    await expect(heading("Accounts")).toBeInViewport();
  });

  await test.step("going back returns to the place on the page", async () => {
    // Also when the address names a section, whose start is somewhere else.
    for (const address of ["/settings", "/settings#accounts"]) {
      await page.goto(URL + address);
      const account = page.getByRole("link", { name: /Reserve/ });
      await account.waitFor();
      await page.evaluate(() => scrollTo(0, 320));
      await account.click();
      await page.getByRole("heading", { name: "Reserve" }).waitFor();
      await page.goBack();
      await account.waitFor();
      await expect.poll(() => page.evaluate(() => scrollY), { message: address }).toBe(320);
    }
  });

  await settings(page, "Log out");
  await expect(page.getByRole("button", { name: "Log in" })).toBeVisible();
});
