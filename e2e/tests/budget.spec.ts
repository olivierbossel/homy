import { api, household, type Member, signedIn } from "./helpers";
import { expect, type Locator, test } from "./test";

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** An account plus the id of a default category, through the API. */
async function seed(owner: Member, key: string) {
  const account = await api("POST", "/api/accounts", owner.token, {
    name: "Everyday",
    balance_minor: 300_000,
    space: "family",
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
  await expect(page.getByRole("heading", { name: "Planned", exact: true })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Plan your month" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Not budgeted" })).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "Eating out" })).toContainText(
    "CHF 60.00",
  );
});

test("plan one month differently, carry over what's left, and plan a yearly cost", async ({
  browser,
}) => {
  const { owner } = await household();
  const { spend } = await seed(owner, "groceries");
  await spend("Coop", -12_000);
  const categories = (await api("GET", "/api/categories", owner.token)).json;
  const groceries = categories.find((c: { key: string }) => c.key === "groceries");
  await api("PUT", `/api/budget/${groceries.id}`, owner.token, { amount_minor: 40_000 });

  const page = await signedIn(browser, owner);
  await page.goto("/budget");
  const row = page.getByRole("button", { name: /^Groceries/ });
  await expect(row).toContainText("CHF 120.00 / CHF 400.00");

  // A bigger amount for this month only, and what's left carries over.
  await row.click();
  const dialog = page.getByRole("dialog", { name: "Groceries" });
  await dialog.getByLabel(/^Amount for .* only/).fill("500");
  await dialog.getByLabel("Carry over what's left").click();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(row).toContainText("CHF 120.00 / CHF 500.00");
  await expect(row).toContainText("This month only");
  const plan = (await api("GET", `/api/budget?month=${today().slice(0, 7)}`, owner.token)).json;
  const line = plan.lines.find((l: { category_id: string }) => l.category_id === groceries.id);
  expect(line.monthly_minor).toBe(40_000);
  expect(line.rollover).toBe(true);

  // Back to the monthly amount.
  await row.click();
  await expect(dialog.getByLabel("Carry over what's left")).toBeChecked();
  await dialog.getByLabel(/^Amount for .* only/).fill("");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(row).toContainText("CHF 120.00 / CHF 400.00");
  await expect(row).not.toContainText("This month only");

  // A yearly cost due this month shows up in its category's plan.
  await page.getByRole("button", { name: "Add a cost" }).click();
  const cost = page.getByRole("dialog", { name: "Add a cost" });
  await cost.getByLabel("Name").fill("Car insurance");
  await cost.getByLabel("Amount (CHF)").fill("300");
  await cost.getByRole("combobox", { name: "Category" }).click();
  await page.getByRole("option", { name: "Insurance" }).click();
  await cost.getByLabel("Due").fill(today().slice(0, 7));
  await cost.getByRole("combobox", { name: "Repeats" }).click();
  await page.getByRole("option", { name: "Every year" }).click();
  await cost.getByRole("button", { name: "Save" }).click();
  await expect(cost).toBeHidden();
  const costs = page.getByRole("region", { name: "Planned costs" });
  await expect(costs.getByRole("listitem")).toContainText("Car insurance");
  await expect(costs.getByRole("listitem")).toContainText("every year in");
  const insurance = page.getByRole("button", { name: /^Insurance/ });
  await expect(insurance).toContainText("CHF 0.00 / CHF 300.00");
  await expect(insurance).toContainText("includes CHF 300.00 planned costs");

  // Its "…" menu removes it, and the plan with it.
  await costs.getByRole("button", { name: "Actions for Car insurance" }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(costs.getByText("Nothing planned.")).toBeVisible();
  await expect(insurance).toHaveCount(0);
});

test("sort uncategorised spending from the budget, private accounts stay private", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Leo Keller" }]);
  const [leo] = members;
  const account = await api("POST", "/api/accounts", owner.token, {
    name: "Everyday",
    space: "family",
  });
  const mine = await api("POST", "/api/accounts", leo.token, { name: "Leo", space: "mine" });
  expect(mine.status, JSON.stringify(mine.json)).toBe(201);
  for (const [token, account_id, payee] of [
    [owner.token, account.json.id, "Kiosk Bahnhof"],
    [leo.token, mine.json.id, "Secret Shop"],
  ]) {
    const r = await api("POST", "/api/transactions", token, {
      account_id,
      booked_on: today(),
      amount_minor: -1_500,
      payee,
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }

  const page = await signedIn(browser, owner);
  await page.goto("/budget");
  const list = page.getByRole("region", { name: "Uncategorised spending" });
  await expect(list).toContainText("Kiosk Bahnhof");
  await expect(list).toContainText("CHF 15.00");
  // Leo's private account is not the owner's to see.
  await expect(page.getByText("Secret Shop")).toHaveCount(0);

  await list.getByRole("combobox", { name: "Category" }).click();
  await page.getByRole("option", { name: "Groceries" }).click();
  await expect(list).toHaveCount(0);
  await expect(page.getByRole("listitem").filter({ hasText: "Groceries" })).toContainText(
    "CHF 15.00",
  );

  // Leo sees his own, in his own budget.
  const leoPage = await signedIn(browser, leo);
  await leoPage.goto("/budget");
  await leoPage.getByRole("button", { name: /^Focus:/ }).click();
  await leoPage.getByRole("menuitem", { name: /^Focus/ }).click();
  await leoPage.getByRole("menuitemradio", { name: "Mine" }).click();
  await expect(leoPage.getByRole("region", { name: "Uncategorised spending" })).toContainText(
    "Secret Shop",
  );
});
