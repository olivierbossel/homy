import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

async function addSubscription(page: Page, name: string, amount: string, interval?: string) {
  await page.getByRole("button", { name: "Add subscription" }).click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Name").fill(name);
  await sheet.getByLabel("Amount").fill(amount);
  if (interval) {
    await sheet.getByLabel("Interval").click();
    await page.getByRole("option", { name: interval, exact: true }).click();
  }
  await sheet.getByRole("button", { name: "Add", exact: true }).click();
  await expect(sheet).toBeHidden();
}

const totals = (page: Page) => page.locator("section.panel").first();

test("add subscriptions and see what they cost a month and a year", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/subscriptions");
  await expect(page.getByText(/^Add the things you pay for regularly/)).toBeVisible();

  await addSubscription(page, "Netflix", "22.90");
  const netflix = page.getByRole("button", { name: /^Netflix/ });
  await expect(netflix).toContainText("CHF 22.90/ month");
  await expect(netflix).toContainText("Every month");
  await expect(totals(page)).toContainText("Per monthCHF 22.90");
  await expect(totals(page).getByText("CHF 274.80 a year")).toBeVisible();

  // A yearly one counts for a twelfth each month.
  await addSubscription(page, "Car insurance", "1200", "year");
  const car = page.getByRole("button", { name: /^Car insurance/ });
  await expect(car).toContainText("CHF 100.00/ month");
  await expect(car).toContainText("CHF 1,200.00 billed");
  await expect(car).toContainText("Every year");
  await expect(totals(page)).toContainText("Per monthCHF 122.90");
  await expect(totals(page).getByText("CHF 1,474.80 a year")).toBeVisible();
  await expect(totals(page).getByText("2 active")).toBeVisible();
});

test("edit, cancel and delete a subscription", async ({ browser }) => {
  const { owner } = await household();
  for (const body of [
    { name: "Spotify", amount_minor: 1295, interval: "month" },
    { name: "Swisscom blue", amount_minor: 6990, interval: "month" },
  ])
    expect((await api("POST", "/api/subscriptions", owner.token, body)).status).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/subscriptions");
  await expect(totals(page)).toContainText("Per monthCHF 82.85");

  // Edit the price.
  await page.getByRole("button", { name: /^Spotify/ }).click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByRole("heading", { name: "Spotify" })).toBeVisible();
  await expect(sheet.getByLabel("Amount")).toHaveValue("12.95");
  await sheet.getByLabel("Amount").fill("15.95");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByRole("button", { name: /^Spotify/ })).toContainText("CHF 15.95");
  await expect(totals(page)).toContainText("Per monthCHF 85.85");

  // Cancel: it leaves the current list and the totals.
  await page.getByRole("button", { name: /^Swisscom blue/ }).click();
  await sheet.getByRole("button", { name: "Mark cancelled" }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByRole("button", { name: /^Swisscom blue/ })).toHaveCount(0);
  await expect(totals(page)).toContainText("Per monthCHF 15.95");
  await expect(totals(page).getByText("1 active")).toBeVisible();

  await page.getByRole("tab", { name: "Cancelled" }).click();
  const cancelled = page.getByRole("button", { name: /^Swisscom blue/ });
  await expect(cancelled).toContainText("Cancelled");

  // Delete it for good.
  await cancelled.click();
  await sheet.getByRole("button", { name: "Delete" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete" });
  await expect(confirm.getByText("Delete Swisscom blue?")).toBeVisible();
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("Cancelled subscriptions show up here.")).toBeVisible();
  await page.getByRole("tab", { name: "All" }).click();
  await expect(page.getByRole("button", { name: /^Spotify/ })).toBeVisible();
  await expect(page.getByText("Swisscom blue")).toHaveCount(0);
});
