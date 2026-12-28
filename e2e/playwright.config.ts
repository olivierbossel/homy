import { defineConfig, devices } from "@playwright/test";

/** The app (Vite) and a dedicated API with its own database; see README.md. */
export const APP_URL = process.env.E2E_APP_URL ?? "http://localhost:7420";
/** The window of Homy Server (Vite), whose native side the tests play. */
export const SERVER_APP_URL = process.env.E2E_SERVER_APP_URL ?? "http://localhost:7430";
export const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "8790"}`;
/** The fake Telegram Bot API that `scripts/start-api.mjs` runs next to the API. */
export const TELEGRAM_URL = `http://127.0.0.1:${process.env.E2E_TELEGRAM_PORT ?? "8791"}`;
/** The fake IMAP server that `scripts/start-api.mjs` runs next to the API (password "app-pass"). */
export const IMAP_PORT = Number(process.env.E2E_IMAP_PORT ?? "8792");
/** The fake SMTP server next to it (any login). */
export const SMTP_PORT = Number(process.env.E2E_SMTP_PORT ?? "8793");

export default defineConfig({
  testDir: "tests",
  // Puts the installation settings back to open signup, in case a run stopped mid-way.
  globalSetup: "./global-setup.ts",
  fullyParallel: true,
  // One API and one database serve every worker: more than two and background jobs (photo
  // analysis, storage, compression) overrun their timeouts. `E2E_WORKERS` overrides it.
  workers: Number(process.env.E2E_WORKERS ?? 2),
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  // CI machines are slower: a page loads from the Vite dev server in more than the default 5 s.
  timeout: process.env.CI ? 60_000 : 30_000,
  expect: { timeout: process.env.CI ? 15_000 : 5_000 },
  reporter: process.env.CI ? "github" : "list",
  use: {
    baseURL: APP_URL,
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] }, testIgnore: /admin\.spec/ },
    {
      name: "mobile",
      use: { ...devices["Pixel 7"] },
      grep: /@mobile/,
      testIgnore: /admin\.spec/,
    },
    // Installation settings are global: change them only once every other test is done, and one file
    // at a time (one closes registration while another registers members).
    {
      name: "admin",
      use: { ...devices["Desktop Chrome"] },
      testMatch: /admin\.spec/,
      dependencies: ["desktop", "mobile"],
      fullyParallel: false,
      workers: 1,
    },
  ],
  webServer: [
    {
      command: "node scripts/start-api.mjs",
      url: `${API_URL}/api/health`,
      timeout: 300_000,
      reuseExistingServer: !process.env.CI,
    },
    {
      command: `pnpm --dir ../apps/homy exec vite --port ${new URL(APP_URL).port || 7420} --strictPort`,
      // Pages without a session (a visitor's share link) have no saved server address.
      // The Dev button stays hidden, except for the tests that turn it on (dev-tools.spec.ts).
      env: {
        VITE_HOMY_SERVER: API_URL,
        VITE_HOMY_DEV_FAKES: TELEGRAM_URL,
        VITE_HOMY_DEV_TOOLS: "off",
      },
      url: APP_URL,
      timeout: 120_000,
      reuseExistingServer: !process.env.CI,
    },
    {
      command: `pnpm --dir ../apps/server exec vite --port ${new URL(SERVER_APP_URL).port || 7430} --strictPort`,
      url: SERVER_APP_URL,
      timeout: 120_000,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
