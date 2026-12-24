import { expect, test } from "@playwright/test";
import { certificate, certificateNames, clean, log, removeContainer, start } from "./container";

test.beforeEach(clean);
test.afterAll(clean);

test("the certificate has the name of the computer, also after an upgrade", async () => {
  await start("--hostname", "HOMEPC");
  expect(await certificateNames()).toEqual(["homepc", "homepc.local", "localhost"]);
  expect(log()).toMatch(/BudgetApp \d+\.\d+\.\d+/);
  expect(log()).toContain("open https://homepc.local:8443");
  const before = await certificate();
  removeContainer();
  await start("--hostname", "HOMEPC");
  expect(await certificate()).toBe(before);
});

test("a container without a name keeps its certificate", async () => {
  await start();
  expect(await certificateNames()).toEqual(["localhost"]);
  expect(log()).toContain("open https://localhost:8443");
  const before = await certificate();
  removeContainer();
  await start();
  expect(await certificate()).toBe(before);
});
