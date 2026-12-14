import { defineConfig } from "@playwright/test";

// The tests start the container image "budgetapp:test" themselves. See docs/development.md.
export default defineConfig({
  testDir: "e2e",
  outputDir: "test-results",
  workers: 1,
  timeout: 60_000,
  reporter: "list",
  use: {
    channel: "chrome",
    ignoreHTTPSErrors: true,
    locale: "en-GB",
    screenshot: "only-on-failure",
  },
});
