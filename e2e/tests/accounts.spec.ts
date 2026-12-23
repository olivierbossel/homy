import { expect, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

test("add an account and a transaction, and see the balance", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/accounts");
  await expect(page.getByText(/^Add your bank accounts/)).toBeVisible();

  await page.getByRole("button", { name: "Add account" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Name").fill("Everyday");
  await sheet.getByLabel("Bank").fill("PostFinance");
  await sheet.getByLabel("Current balance").fill("2500");
  await expect(sheet.getByLabel("Currency")).toHaveValue("CHF");
  await sheet.getByRole("button", { name: "Add account" }).click();
  await expect(sheet).toBeHidden();

  const card = page.getByRole("button", { name: /^Everyday/ });
  await expect(card).toContainText("Checking · PostFinance");
  await expect(card).toContainText("CHF 2,500.00");
  await expect(
    page.getByText("No transactions yet. Import a statement to get started."),
  ).toBeVisible();

  // Money out, with a category.
  await page.getByRole("button", { name: "Add transaction" }).click();
  await sheet.getByLabel("Payee").fill("Coop Pully");
  await sheet.getByLabel("Category").click();
  await page.getByRole("option", { name: "Groceries" }).click();
  await sheet.getByLabel("Amount").fill("-45.10");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(sheet).toBeHidden();

  const row = page.getByRole("listitem").filter({ hasText: "Coop Pully" });
  await expect(row).toContainText("− CHF 45.10");
  await expect(row.getByRole("combobox", { name: "Category" })).toHaveText("Groceries");
  // The balance is the one stated (here by the member): transactions never change it.
  await expect(card).toContainText("CHF 2,500.00");
  await expect(page.getByRole("button", { name: /^All accounts/ })).toContainText("CHF 2,500.00");

  // Money in.
  await page.getByRole("button", { name: "Add transaction" }).click();
  await sheet.getByLabel("Payee").fill("Refund");
  await sheet.getByLabel("Amount").fill("20");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Refund" })).toContainText(
    "+ CHF 20.00",
  );
  await expect(card).toContainText("CHF 2,500.00");

  // A balance entered by hand for the same day replaces it.
  await page.getByRole("button", { name: "Save: Everyday" }).click();
  await sheet.getByLabel("Balance", { exact: true }).fill("2474.90");
  await sheet.getByRole("button", { name: "Add", exact: true }).click();
  const balances = sheet.getByRole("list", { name: "Balances" });
  await expect(balances.getByRole("listitem")).toHaveCount(1);
  await expect(balances.getByRole("listitem")).toContainText("CHF 2,474.90");
  await page.keyboard.press("Escape");
  await expect(card).toContainText("CHF 2,474.90");
});

test("import a CSV statement and sort its transactions", async ({ browser }) => {
  const { owner } = await household();
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "Everyday",
    balance_minor: 100_000,
    balance_as_of: "2020-01-31",
  });
  expect(acc.status).toBe(201);
  const csv = [
    "Date,Description,Amount,Currency",
    `${today()},LOHN ACME SA,6500.00,CHF`,
    `${today()},PIZZERIA DA MARIO,-82.40,CHF`,
  ].join("\n");
  const file = { name: "statement.csv", mimeType: "text/csv", buffer: Buffer.from(csv) };

  const page = await signedIn(browser, owner);
  await page.goto("/accounts");
  await page.getByRole("button", { name: "Import statement" }).click();
  const dialog = page.getByRole("dialog", { name: "Import statement" });
  await expect(dialog.getByRole("combobox")).toHaveText("Everyday");
  await page.locator('input[type=file][accept*=".ofx"]').setInputFiles(file);
  await expect(page.getByText("2 imported, 0 already there")).toBeVisible();
  await expect(dialog).toBeHidden();

  // A CSV states no balance: the last one stays, with what moved since next to it.
  const card = page.getByRole("button", { name: /^Everyday/ });
  await expect(card).toContainText("CHF 1,000.00");
  await expect(card).toContainText("+ CHF 6,417.60 in 2 movements since");
  const salary = page.getByRole("listitem").filter({ hasText: /Acme/i });
  const pizza = page.getByRole("listitem").filter({ hasText: /Mario/i });
  await expect(salary).toContainText("+ CHF 6,500.00");
  await expect(pizza).toContainText("− CHF 82.40");

  // The same file again only adds what is new.
  await page.getByRole("button", { name: "Import statement" }).click();
  await page.locator('input[type=file][accept*=".ofx"]').setInputFiles(file);
  await expect(page.getByText("0 imported, 2 already there")).toBeVisible();
  await expect(card).toContainText("in 2 movements since");

  // Sort them from the list.
  const toSort = page.getByRole("button", { name: /to sort$/ });
  await expect(toSort).toHaveText("2 to sort");
  await pizza.getByRole("combobox", { name: "Category" }).click();
  await page.getByRole("option", { name: "Eating out" }).click();
  await expect(pizza.getByRole("combobox", { name: "Category" })).toHaveText("Eating out");
  await expect(toSort).toHaveText("1 to sort");

  // Only the unsorted ones, then the last one.
  await toSort.click();
  await expect(pizza).toHaveCount(0);
  await salary.getByRole("combobox", { name: "Category" }).click();
  await page.getByRole("option", { name: "Salary" }).click();
  await expect(toSort).toHaveCount(0);
  const sorted = await api("GET", "/api/transactions?uncategorized=true", owner.token);
  expect(sorted.json.uncategorized).toBe(0);
});
