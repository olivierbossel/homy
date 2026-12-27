import { api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

const pad = (n: number) => String(n).padStart(2, "0");
const iso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const today = () => iso(new Date());

test("a savings goal follows its account, and net worth adds up the balances", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const savings = await api("POST", "/api/accounts", owner.token, {
    name: "Épargne",
    space: "family",
    kind: "savings",
    balance_minor: 250_000,
    balance_as_of: today(),
  });
  expect(savings.status, JSON.stringify(savings.json)).toBe(201);
  const loan = await api("POST", "/api/accounts", owner.token, {
    name: "Car loan",
    space: "family",
    kind: "loan",
    balance_minor: 50_000,
    balance_as_of: today(),
  });
  expect(loan.status).toBe(201);
  // Ana's own goal stays hers.
  const own = await api("POST", "/api/money/goals", ana.token, {
    name: "Ana's bike",
    target_minor: 100_000,
    space: "mine",
  });
  expect(own.status, JSON.stringify(own.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/money/goals");
  await page.getByRole("button", { name: "New goal" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name").fill("Holidays");
  await dialog.getByLabel("Target (CHF)").fill("10000");
  await dialog.getByLabel("Kept in").click();
  await page.getByRole("option", { name: "Épargne" }).click();
  await dialog.getByRole("button", { name: "Save" }).click();

  const goals = page.getByRole("list", { name: "Savings goals" });
  const goal = goals.getByRole("listitem", { name: "Holidays" });
  await expect(goal).toContainText("25 %");
  await expect(goal).toContainText("2,500.00 of");
  await expect(goals).not.toContainText("Ana's bike");

  // Net worth: savings minus the loan.
  const nw = page.getByRole("region", { name: "Net worth" });
  await expect(nw).toContainText("2,000.00");
  await expect(nw).toContainText("Car loan");

  // Edited from its "…" menu: without an account, what's saved by hand.
  await goal.getByRole("button", { name: "Actions for: Holidays" }).click();
  await page.getByRole("menuitem", { name: "Edit" }).click();
  await dialog.getByLabel("Kept in").click();
  await page.getByRole("option", { name: "No account, I enter what's saved" }).click();
  await dialog.getByLabel("Saved so far (CHF)").fill("5000");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(goal).toContainText("50 %");

  // Deleted from its context menu.
  await goal.getByRole("button", { name: /^Holidays/ }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByText("Goal deleted")).toBeVisible();

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/money/goals");
  await expect(anaPage.getByRole("list", { name: "Savings goals" })).toContainText("Ana's bike");
});

test("shared expenses keep count of who owes whom until settled", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Leo Keller" }]);
  const [ana, leo] = members;
  const acc = await api("POST", "/api/accounts", owner.token, { name: "Joint" });
  const tx = await api("POST", "/api/transactions", owner.token, {
    account_id: acc.json.id,
    booked_on: today(),
    amount_minor: -6_000,
    payee: "Migros",
  });
  expect(tx.status).toBe(201);

  // The owner splits a bank payment with Ana from the transaction's context menu.
  const page = await signedIn(browser, owner);
  await page.goto("/money/accounts");
  await page.getByRole("button", { name: "Actions for: Migros" }).click();
  await page.getByRole("menuitem", { name: "Split with the household" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("What for")).toHaveValue("Migros");
  await expect(dialog.getByLabel("Amount (CHF)")).toHaveValue("60.00");
  await dialog.getByLabel("Leo Keller").click();
  await dialog.getByRole("button", { name: "Add expense" }).click();
  await expect(page.getByText("Expense added")).toBeVisible();

  await page.goto("/money/shared");
  const balances = page.getByRole("list", { name: "Who owes whom" });
  await expect(balances).toContainText("Ana Keller owes Nora Keller CHF");
  await expect(balances).toContainText("30.00");

  // Leo is not in it, and cannot record Ana's payment.
  const leoPage = await signedIn(browser, leo);
  await leoPage.goto("/money/shared");
  await expect(leoPage.getByRole("list", { name: "Who owes whom" })).toContainText("Ana Keller");
  await expect(leoPage.getByRole("button", { name: /^Settle/ })).toHaveCount(0);

  // Ana settles up.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/money/shared");
  await anaPage.getByRole("button", { name: /^Settle: Ana Keller owes/ }).click();
  await anaPage.getByRole("dialog").getByRole("button", { name: "Settle" }).click();
  await expect(anaPage.getByText("Payment recorded")).toBeVisible();
  await expect(anaPage.getByText("Everyone is even.")).toBeVisible();
  await expect(anaPage.getByRole("list", { name: "Latest expenses" })).toContainText(
    "Ana Keller paid Nora Keller",
  );

  // Leo cannot delete the owner's expense; the owner can.
  const del = await api("GET", "/api/money/shared", leo.token);
  const migros = del.json.expenses.find((e: { description: string }) => e.description === "Migros");
  expect((await api("DELETE", `/api/money/shared/${migros.id}`, leo.token)).status).toBe(403);
  await page.reload();
  await page
    .getByRole("list", { name: "Latest expenses" })
    .getByRole("button", { name: "Actions for: Migros" })
    .click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByRole("list", { name: "Latest expenses" })).not.toContainText("Migros");
});

test("the tax year groups payments, always shows the notice and exports", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const year = new Date().getFullYear() - 1;
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "PostFinance",
    balance_minor: 812_345,
    balance_as_of: `${year}-12-31`,
  });
  expect(acc.status, JSON.stringify(acc.json)).toBe(201);
  for (const [payee, amount, day] of [
    ["VIAC 3a Einzahlung", -705_600, `${year}-06-30`],
    ["Croix-Rouge suisse", -5_000, `${year}-07-01`],
  ] as const) {
    const r = await api("POST", "/api/transactions", owner.token, {
      account_id: acc.json.id,
      booked_on: day,
      amount_minor: amount,
      payee,
    });
    expect(r.status).toBe(201);
  }

  // A member sees the notice, but only the owner and admins choose the country.
  const anaPage = await signedIn(browser, members[0]);
  await anaPage.goto("/money/taxes");
  await expect(anaPage.getByRole("note")).toHaveText(
    "Indicative only. Check every figure and the current rules before you file anything.",
  );
  await expect(anaPage.getByLabel("Country")).toBeDisabled();
  await expect(anaPage.getByText("The owner and admins choose the country.")).toBeVisible();

  const page = await signedIn(browser, owner);
  await page.goto("/money/taxes");
  await expect(page.getByRole("note")).toBeVisible();
  await page.getByLabel("Country").click();
  await page.getByRole("option", { name: "Switzerland" }).click();
  await page.getByLabel("Canton or state").click();
  await page.getByRole("option", { name: "VD" }).click();

  const pension = page.getByRole("listitem", { name: "Pension and retirement" });
  await expect(pension).toContainText("Pilier 3a");
  await expect(pension).toContainText("7,056.00");
  await expect(page.getByRole("listitem", { name: "Donations" })).toContainText("50.00");
  await expect(page.getByRole("region", { name: "Balances on December 31" })).toContainText(
    "8,123.45",
  );
  await pension.getByRole("button").click();
  await expect(pension).toContainText("VIAC 3a Einzahlung");

  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Options", exact: true }).click();
  await page.getByRole("menuitem", { name: "Export PDF" }).click();
  expect((await download).suggestedFilename()).toBe(`homy-tax-${year}.pdf`);

  // In French, the notice too.
  const fr = await signedIn(browser, owner, { language: "fr" });
  await fr.goto("/money/taxes");
  await expect(fr.getByRole("note")).toHaveText(
    "À titre indicatif. Vérifiez chaque montant et les règles en vigueur avant toute déclaration.",
  );
});
