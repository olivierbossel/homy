import { ADMIN_EMAIL, admin, api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

// Runs in the admin project, after every other test: these settings are global.
test.describe.configure({ mode: "serial" });

let token: string;
test.beforeAll(async () => {
  token = await admin();
});
test.afterAll(async () => {
  await api("PATCH", "/api/instance/settings", token, {
    log_retention_days: 30,
    log_detail_hours: 0,
  });
});

test("the admin reads every household's logs and chooses how long they stay", async ({
  browser,
}) => {
  const { owner } = await household();
  const name = `Logs ${Date.now().toString(36)}`;
  await api("PATCH", "/api/households/current", owner.token, { name });
  await api("POST", "/api/shopping/lists", owner.token, { name: "Private words", space: "mine" });

  const page = await signedIn(browser, { token, id: "", email: ADMIN_EMAIL, name: "Ida Admin" });
  await page.goto("/admin?tab=logs");
  await page.getByRole("combobox", { name: "Household", exact: true }).click();
  await page.getByRole("option", { name }).click();
  const list = page.getByRole("list", { name: "Logs", exact: true });
  await expect(async () => {
    await page.getByRole("button", { name: "Refresh" }).click();
    await expect(
      list.getByRole("listitem").filter({ hasText: "POST /api/shopping/lists →" }),
    ).toHaveCount(1, { timeout: 1_000 });
  }).toPass({ timeout: 10_000 });
  await expect(page.getByText("Private words")).toHaveCount(0);

  const days = page.getByRole("spinbutton", { name: "Keep logs for (days)" });
  await expect(days).toHaveValue("30");
  await days.fill("14");
  await days.press("Enter");
  await expect(page.getByText("Saved").first()).toBeVisible();
  expect((await api("GET", "/api/instance/settings", token)).json.log_retention_days).toBe(14);

  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(page.getByText(/^On until .* · All households$/)).toBeVisible();
  await page.getByRole("button", { name: "Stop now" }).click();
  await expect(page.getByRole("button", { name: "Start", exact: true })).toBeVisible();
});
