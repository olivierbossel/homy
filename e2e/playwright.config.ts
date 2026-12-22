import { defineConfig, devices } from "@playwright/test";

/** The app (Vite) and a dedicated API with its own database; see README.md. */
export const APP_URL = process.env.E2E_APP_URL ?? "http://localhost:7420";
export const API_URL = `http://127.0.0.1:${process.env.E2E_API_PORT ?? "8790"}`;
/** The fake Telegram Bot API that `scripts/start-api.mjs` runs next to the API. */
export const TELEGRAM_URL = `http://127.0.0.1:${process.env.E2E_TELEGRAM_PORT ?? "8791"}`;

export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? "github" : "list",
  use: {
    baseURL: APP_URL,
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] } },
    { name: "mobile", use: { ...devices["Pixel 7"] }, grep: /@mobile/ },
  ],
  webServer: [
    {
      command: "node scripts/start-api.mjs",
      url: `${API_URL}/api/health`,
      timeout: 300_000,
      reuseExistingServer: !process.env.CI,
    },
    {
      command: "pnpm --dir .. dev",
      url: APP_URL,
      timeout: 120_000,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
