import { expect, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

async function spend(token: string, account: string, day: string, amount: number, text: string) {
  const r = await api("POST", "/api/transactions", token, {
    account_id: account,
    booked_on: day,
    amount_minor: amount,
    description: text,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("payees become companies, and a payment settles its bill", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "Compte courant",
    kind: "checking",
    space: "family",
  });
  expect(acc.status).toBe(201);
  const bill = await api("POST", "/api/invoices", owner.token, {
    payee: "Assura-Basis SA",
    amount_minor: 35000,
    due_date: "2026-12-20",
  });
  expect(bill.status).toBe(201);
  await spend(owner.token, acc.json.id, "2026-12-02", -4520, "MIGROS LAUSANNE 1234");
  await spend(owner.token, acc.json.id, "2026-12-09", -1890, "Migros");
  await spend(owner.token, acc.json.id, "2026-12-10", -690, "Kiosk du Pont");
  await spend(owner.token, acc.json.id, "2026-12-17", -35000, "ASSURA BASIS AG PRIMES");

  // Ana's private doctor stays hers.
  const ana = members[0];
  const priv = await api("POST", "/api/accounts", ana.token, {
    name: "Privé",
    kind: "checking",
    space: "mine",
  });
  await spend(ana.token, priv.json.id, "2026-12-05", -15000, "Cabinet Dr Martin");

  const page = await signedIn(browser, owner);
  await page.goto("/money/companies");
  const companies = page.getByTestId("company");
  const migros = companies.filter({ hasText: /^M/ }).filter({ hasText: "2 payments" });
  await expect(migros).toContainText("Groceries");
  await expect(companies.filter({ hasText: "Martin" })).toHaveCount(0);

  // A category for the kiosk, from its sheet.
  await companies.filter({ hasText: "Kiosk" }).getByRole("button").first().click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByRole("heading", { name: /^Kiosk/ })).toBeVisible();
  await sheet.getByRole("combobox", { name: "Category" }).click();
  await page.getByRole("option", { name: "Leisure" }).click();
  await expect(page.getByText("Company saved")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(companies.filter({ hasText: "Kiosk" })).toContainText("Leisure");

  // Merge it into Migros from its context menu.
  await companies.filter({ hasText: "Kiosk" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Merge into another…" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Into" }).click();
  await page.getByRole("option", { name: /^Migros/ }).click();
  await dialog.getByRole("button", { name: "Merge" }).click();
  await expect(page.getByText(/^Merged into Migros/)).toBeVisible();
  await expect(companies.filter({ hasText: "Kiosk" })).toHaveCount(0);
  await expect(companies.filter({ hasText: "3 payments" })).toBeVisible();

  // The bill was settled by the payment.
  await page.goto("/money/bills?status=paid");
  await page.getByRole("tab", { name: "Paid" }).click();
  await expect(page.getByText("payment found automatically")).toBeVisible();

  // Ana sees her doctor.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/money/companies");
  await expect(anaPage.getByTestId("company").filter({ hasText: "Martin" })).toBeVisible();
});
