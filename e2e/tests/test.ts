import { test as base } from "@playwright/test";

export * from "@playwright/test";

/**
 * Playwright's `test`, closing every browser context a test opened (`signedIn`, `newContext`) when
 * it ends. A worker keeps its browser for all its tests: left open, their pages pile up to more
 * memory than a CI machine has, and the job dies without a result.
 */
export const test = base.extend<{ closeContexts: undefined }>({
  closeContexts: [
    async ({ browser }, use) => {
      await use(undefined);
      await Promise.all(browser.contexts().map((c) => c.close()));
    },
    { auto: true },
  ],
});
