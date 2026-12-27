import { api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

const pad = (n: number) => String(n).padStart(2, "0");
const iso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const daysFromNow = (n: number) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return iso(d);
};
const lastMonth = () => {
  const d = new Date();
  return iso(new Date(d.getFullYear(), d.getMonth() - 1, 15));
};

async function spend(token: string, account: string, day: string, amount: number, payee: string) {
  const r = await api("POST", "/api/transactions", token, {
    account_id: account,
    booked_on: day,
    amount_minor: amount,
    payee,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("alerts point out a large payment, and can be dismissed or turned off", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const acc = await api("POST", "/api/accounts", owner.token, { name: "Compte", space: "family" });
  await spend(owner.token, acc.json.id, daysFromNow(0), -150_000, "Apple Store");
  // Ana's own large payment is hers alone.
  const ana = members[0];
  const own = await api("POST", "/api/accounts", ana.token, { name: "Ana", space: "mine" });
  await spend(ana.token, own.json.id, daysFromNow(0), -200_000, "Bijouterie");

  const page = await signedIn(browser, owner);
  await page.goto("/money");
  const alerts = page.getByRole("list", { name: "Alerts" });
  await expect(alerts).toContainText("Large payment: Apple Store");
  await expect(page.getByText(/Bijouterie/)).toHaveCount(0);

  // Today shows it too.
  await page.goto("/");
  await expect(page.getByText(/Large payment: Apple Store/)).toBeVisible();

  // Dismissed from its "…" menu.
  await page.goto("/money");
  await alerts.getByRole("button", { name: /^Actions for: Large payment: Apple Store/ }).click();
  await page.getByRole("menuitem", { name: "Dismiss" }).click();
  await expect(page.getByText("Nothing unusual in your money.")).toBeVisible();

  // Large payments turned off in Settings → Money: a new one isn't pointed out.
  await page.getByRole("link", { name: "Alert settings" }).click();
  await expect(page).toHaveURL(/\/settings\/money$/);
  await page.getByLabel("Large payments").click();
  await expect(page.getByText("Saved")).toBeVisible();
  await page.goto("/money");
  await spend(owner.token, acc.json.id, daysFromNow(0), -180_000, "Interdiscount");
  await page.reload();
  await expect(page.getByText("Nothing unusual in your money.")).toBeVisible();

  // Ana sees her own.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/money");
  await expect(anaPage.getByRole("list", { name: "Alerts" })).toContainText(
    "Large payment: Bijouterie",
  );
});

test("the forecast shows bills coming and warns below a balance", async ({ browser }) => {
  const { owner } = await household();
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "Compte courant",
    balance_minor: 100_000,
    space: "family",
  });
  expect(acc.status, JSON.stringify(acc.json)).toBe(201);
  const bill = await api("POST", "/api/invoices", owner.token, {
    payee: "Assura",
    space: "family",
    amount_minor: 80_000,
    due_date: daysFromNow(2),
  });
  expect(bill.status).toBe(201);
  await spend(owner.token, acc.json.id, lastMonth(), -42_000, "Coop");

  const page = await signedIn(browser, owner);
  await page.goto("/money");
  const forecast = page.getByRole("listitem", { name: "Compte courant" });
  await expect(forecast).toContainText("Assura · bill");
  await expect(forecast).toContainText("CHF 200.00");

  await forecast.getByRole("button", { name: "Warn me below…" }).click();
  const dialog = page.getByRole("dialog", { name: "Compte courant" });
  await dialog.getByLabel("Warn below (CHF)").fill("500");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(forecast).toContainText("Heading below CHF 500.00");
  await expect(page.getByRole("list", { name: "Alerts" })).toContainText(
    "Compte courant may drop to CHF 200.00",
  );

  // Last month in review.
  await expect(page.getByRole("heading", { name: /in review$/ })).toBeVisible();
  await expect(page.getByRole("region", { name: /in review$/ })).toContainText("Coop CHF 420.00");
});
