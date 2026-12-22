import { expect, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

/** A local calendar day `offset` days from today, as YYYY-MM-DD (the app compares local days). */
function day(offset = 0) {
  const d = new Date();
  d.setDate(d.getDate() + offset);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

test("add a bill, see it to pay, mark it paid", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/invoices");
  await expect(page.getByText(/^No bills waiting/)).toBeVisible();

  await page.getByRole("button", { name: "New bill" }).click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Payee").fill("Swisscom");
  await sheet.getByLabel("Amount").fill("1289.5");
  await expect(sheet.getByLabel("Currency")).toHaveValue("CHF");
  await sheet.getByLabel("Due date").fill(day(5));
  await sheet.getByRole("button", { name: "Add bill" }).click();
  await expect(sheet).toBeHidden();

  // The row: payee, relative due date, amount formatted in the bill's currency.
  const row = page.getByRole("listitem").filter({ hasText: "Swisscom" });
  await expect(row).toContainText("Due in 5 days");
  await expect(row).toContainText("CHF 1,289.50");
  await expect(page.getByText("1 due this week")).toBeVisible();

  // Opening it shows the same bill; mark paid from the row.
  await row.getByRole("button", { name: /^Swisscom/ }).click();
  await expect(sheet.getByRole("heading", { name: "Swisscom" })).toBeVisible();
  await expect(sheet.getByLabel("Due date")).toHaveValue(day(5));
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  await page.getByRole("button", { name: "Mark paid: Swisscom" }).click();
  await expect(page.getByText("Marked as paid")).toBeVisible();
  await expect(page.getByText(/^No bills waiting/)).toBeVisible();
  await expect(page.getByText("Nothing due. Nice.")).toBeVisible();

  await page.getByRole("tab", { name: "Paid" }).click();
  const paid = page.getByRole("listitem").filter({ hasText: "Swisscom" });
  const today = new Intl.DateTimeFormat("en", {
    day: "numeric",
    month: "short",
    year: "numeric",
  }).format(new Date());
  await expect(paid).toContainText(`Paid ${today}`);
  await expect(paid.getByRole("button", { name: "Mark paid: Swisscom" })).toHaveCount(0);
});

test("overdue and upcoming bills are on Today", async ({ browser }) => {
  const { owner } = await household();
  for (const [payee, amount_minor, due_date] of [
    ["Romande Energie", 14_230, day(-3)],
    ["Helsana", 41_000, day(2)],
  ] as const)
    expect(
      (
        await api("POST", "/api/invoices", owner.token, {
          payee,
          amount_minor,
          currency: "CHF",
          due_date,
        })
      ).status,
    ).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/");
  const card = page.locator("section.panel").filter({ hasText: "To pay" });
  await expect(card.getByText("CHF 552.30")).toBeVisible();
  await expect(card.getByText("1 overdue")).toBeVisible();
  await expect(card.getByText("1 due this week")).toBeVisible();
  const overdue = card.getByRole("link", { name: /Romande Energie/ });
  await expect(overdue).toContainText("Overdue · 3 days ago");
  await expect(overdue).toContainText("CHF 142.30");
  await expect(card.getByRole("link", { name: /Helsana/ })).toContainText("Due in 2 days");

  await overdue.click();
  await expect(page).toHaveURL(/\/invoices$/);
  await expect(page.getByRole("heading", { name: "Invoices" })).toBeVisible();
});

test("a member with the money apps off doesn't see them", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await api("POST", "/api/invoices", owner.token, {
    payee: "Swisscom",
    amount_minor: 8950,
    currency: "CHF",
    due_date: day(1),
  });
  const r = await api("PATCH", `/api/households/current/members/${ana.id}/policy`, owner.token, {
    disabled_apps: ["invoices", "subscriptions", "budget", "accounts"],
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  expect((await api("GET", "/api/invoices", ana.token)).status).toBe(404);

  const page = await signedIn(browser, ana);
  await page.goto("/");
  const nav = page.getByRole("navigation", { name: "Modules" }).filter({ visible: true });
  await expect(nav.getByRole("link", { name: "Documents" })).toBeVisible();
  for (const app of ["Invoices", "Subscriptions", "Budget", "Accounts"])
    await expect(nav.getByRole("link", { name: app })).toHaveCount(0);
  await expect(page.getByText("Swisscom")).toHaveCount(0);

  await page.goto("/invoices");
  await expect(page.getByRole("heading", { name: "Invoices is turned off" })).toBeVisible();
  await expect(page.getByText("Ask the household owner to turn it back on.")).toBeVisible();
  await expect(page.getByText("Swisscom")).toHaveCount(0);
  await page.goto("/budget");
  await expect(page.getByRole("heading", { name: "Budget is turned off" })).toBeVisible();

  // The owner still has them.
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/invoices");
  await expect(ownerPage.getByText("Swisscom")).toBeVisible();
});

test("@mobile the bills list fits a phone screen", async ({ browser }) => {
  const { owner } = await household();
  await api("POST", "/api/invoices", owner.token, {
    payee: "Caisse de compensation AVS du canton de Vaud, cotisations personnelles",
    amount_minor: 1_234_560,
    currency: "CHF",
    due_date: day(10),
  });
  await api("POST", "/api/invoices", owner.token, {
    payee: "Netflix",
    amount_minor: 2290,
    currency: "EUR",
    due_date: day(1),
  });
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 900 } });
  await page.goto("/invoices");
  await expect(page.getByText("CHF 12,345.60").first()).toBeVisible();
  await expect(page.getByText("+ €22.90")).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark paid: Netflix" })).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);

  await page.getByRole("button", { name: "Mark paid: Netflix" }).click();
  await expect(page.getByText("Marked as paid")).toBeVisible();
  await expect(page.getByText("Netflix")).toHaveCount(0);
});
