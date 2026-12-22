import { expect, type Locator, test } from "@playwright/test";
import { api, household, type Member, signedIn } from "./helpers";

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** An account plus the id of a default category, through the API. */
async function seed(owner: Member, key: string) {
  const account = await api("POST", "/api/accounts", owner.token, {
    name: "Everyday",
    opening_balance_minor: 300_000,
  });
  expect(account.status, JSON.stringify(account.json)).toBe(201);
  const categories = (await api("GET", "/api/categories", owner.token)).json;
  const category = categories.find((c: { key: string }) => c.key === key);
  const spend = async (payee: string, amount_minor: number) =>
    expect(
      (
        await api("POST", "/api/transactions", owner.token, {
          account_id: account.json.id,
          booked_on: today(),
          amount_minor,
          payee,
          category_id: category.id,
        })
      ).status,
    ).toBe(201);
  return { spend };
}

/** The filled share of a meter, as a CSS width ("30%"). */
const meterWidth = (row: Locator) =>
  row
    .locator('[aria-hidden="true"] > div')
    .first()
    .evaluate((el) => (el as HTMLElement).style.width);

test("set a monthly budget and watch spending fill it", async ({ browser }) => {
  const { owner } = await household();
  const { spend } = await seed(owner, "groceries");
  const page = await signedIn(browser, owner);
  await page.goto("/budget");
  await expect(page.getByRole("heading", { name: "Plan your month" })).toBeVisible();

  await page.getByRole("button", { name: "Groceries", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Groceries" });
  await dialog.getByLabel("Monthly amount (CHF)").fill("400");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  const row = page.getByRole("button", { name: /^Groceries/ });
  await expect(row).toContainText("CHF 0.00 / CHF 400.00");
  await expect(row).toContainText("CHF 400.00 left");
  expect(await meterWidth(row)).toBe("0%");
  await expect(page.getByText("of CHF 400.00 planned")).toBeVisible();

  // Spending in the category, from the bank account, moves the meter.
  await spend("Coop", -12_000);
  await page.reload();
  await expect(row).toContainText("CHF 120.00 / CHF 400.00");
  await expect(row).toContainText("CHF 280.00 left");
  expect(await meterWidth(row)).toBe("30%");

  // Over budget: full meter in the status colour, with the amount over.
  await spend("Migros", -33_000);
  await page.reload();
  await expect(row).toContainText("CHF 450.00 / CHF 400.00");
  await expect(row).toContainText("CHF 50.00 over");
  expect(await meterWidth(row)).toBe("100%");
  await expect(row.locator(".bg-destructive")).toHaveCount(1);

  // Today shows the month at a glance.
  await page.goto("/");
  await expect(page.getByText("CHF 450.00 spent of CHF 400.00")).toBeVisible();
});

test("change and remove a budget", async ({ browser }) => {
  const { owner } = await household();
  const { spend } = await seed(owner, "dining");
  await spend("Pizzeria", -6_000);
  const categories = (await api("GET", "/api/categories", owner.token)).json;
  const dining = categories.find((c: { key: string }) => c.key === "dining");
  expect(
    (await api("PUT", `/api/budget/${dining.id}`, owner.token, { amount_minor: 20_000 })).status,
  ).toBeLessThan(300);

  const page = await signedIn(browser, owner);
  await page.goto("/budget");
  const row = page.getByRole("button", { name: /^Eating out/ });
  await expect(row).toContainText("CHF 60.00 / CHF 200.00");
  expect(await meterWidth(row)).toBe("30%");

  await row.click();
  const dialog = page.getByRole("dialog", { name: "Eating out" });
  await expect(dialog.getByLabel("Monthly amount (CHF)")).toHaveValue("200.00");
  await dialog.getByLabel("Monthly amount (CHF)").fill("120");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(row).toContainText("CHF 60.00 / CHF 120.00");
  expect(await meterWidth(row)).toBe("50%");

  // Removing it moves the spending to "Not budgeted".
  await row.click();
  await dialog.getByRole("button", { name: "Remove budget" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole("heading", { name: "Planned" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Plan your month" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Not budgeted" })).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "Eating out" })).toContainText(
    "CHF 60.00",
  );
});
