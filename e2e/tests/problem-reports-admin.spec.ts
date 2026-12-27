import { ADMIN_EMAIL, admin, api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

// Runs in the admin project: it reads the reports of the whole installation.
test("the admin sees every household's reports and marks one as handled", async ({ browser }) => {
  const { owner } = await household();
  const text = `Mail stopped ${Date.now()}`;
  const made = await api("POST", "/api/logs/reports", owner.token, { text, version: "0.1.0" });
  expect(made.status).toBe(201);

  const token = await admin();
  const page = await signedIn(browser, { token, id: "", email: ADMIN_EMAIL, name: "Ida Admin" });
  await page.goto("/");
  await page.getByRole("button", { name: "Ida Admin" }).click();
  await page.getByRole("menuitem", { name: /problems? to look at/ }).click();
  const row = page
    .getByRole("list", { name: "Reported by members" })
    .getByRole("listitem")
    .filter({ hasText: text });
  await expect(row).toContainText("Keller");
  // The "…" menu, with the keyboard.
  await row.getByRole("button", { name: "Actions for this report" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Mark as handled" }).focus();
  await page.keyboard.press("Enter");
  await expect(row).toHaveCount(0);
  await page.getByRole("combobox", { name: "Show reports" }).click();
  await page.getByRole("option", { name: "Handled" }).click();
  await expect(row).toBeVisible();
  const open = await api("GET", "/api/instance/reports?handled=false", token);
  expect(open.json.map((r: { text: string }) => r.text)).not.toContain(text);
});
