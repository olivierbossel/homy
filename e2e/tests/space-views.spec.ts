import { expect, type Page, test } from "@playwright/test";
import { api, household, type Member, signedIn } from "./helpers";

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** An account in `space` that spent `amount_minor` on groceries today. */
async function spend(member: Member, space: string, name: string, amount_minor: number) {
  const account = await api("POST", "/api/accounts", member.token, { name, space });
  expect(account.status, JSON.stringify(account.json)).toBe(201);
  const categories = (await api("GET", "/api/categories", member.token)).json;
  const groceries = categories.find((c: { key: string }) => c.key === "groceries");
  const tx = await api("POST", "/api/transactions", member.token, {
    account_id: account.json.id,
    booked_on: today(),
    amount_minor,
    payee: "Coop",
    category_id: groceries.id,
  });
  expect(tx.status, JSON.stringify(tx.json)).toBe(201);
}

/** The space selector of a scoped view. */
const spaceSelect = (page: Page) => page.getByRole("combobox", { name: "Space" });

async function pickSpace(page: Page, name: string) {
  await spaceSelect(page).click();
  await page.getByRole("option", { name }).click();
}

test("the parents keep a budget of their own, hidden from Léa", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  await spend(mom, "family", "Joint", -300);

  // Mom creates "Parents" from the budget's space selector, Dad in it.
  const page = await signedIn(browser, mom);
  await page.goto("/money/budget");
  await expect(spaceSelect(page)).toHaveText(/Family/);
  await pickSpace(page, "New space…");
  const dialog = page.getByRole("dialog", { name: "New space" });
  await dialog.getByLabel("Name").fill("Parents");
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();
  await expect(spaceSelect(page)).toHaveText(/Parents/);

  // Its account spends 5; Mom plans 400 for groceries in it.
  const spaces = (await api("GET", "/api/spaces", mom.token)).json;
  const parents = spaces.find((s: { name?: string }) => s.name === "Parents");
  await spend(mom, parents.id, "Parents' account", -500);
  await page.reload();
  await pickSpace(page, "Parents");
  await page.getByRole("button", { name: "Groceries", exact: true }).click();
  const plan = page.getByRole("dialog", { name: "Groceries" });
  await plan.getByLabel("Monthly amount (CHF)").fill("400");
  await plan.getByRole("button", { name: "Save" }).click();
  await expect(plan).toBeHidden();
  const row = page.getByRole("button", { name: /^Groceries/ });
  await expect(row).toContainText("CHF 5.00 / CHF 400.00");

  // The Family budget is another one: only the Joint account, nothing planned.
  await pickSpace(page, "Family");
  await expect(page.getByText("CHF 3.00").first()).toBeVisible();
  await expect(page.getByText("CHF 400.00")).toHaveCount(0);

  // Dad sees the same Parents budget.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  await pickSpace(dadPage, "Parents");
  await expect(dadPage.getByRole("button", { name: /^Groceries/ })).toContainText(
    "CHF 5.00 / CHF 400.00",
  );

  // Léa doesn't know it exists.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/money/budget");
  await spaceSelect(leaPage).click();
  await expect(leaPage.getByRole("option", { name: "Family" })).toBeVisible();
  await expect(leaPage.getByRole("option", { name: "Parents" })).toHaveCount(0);
});

test("accounts in several spaces can be filtered, and a reader only looks", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  const space = (
    await api("POST", "/api/spaces", mom.token, {
      name: "Parents",
      members: [{ user_id: dad.id, role: "read" }],
    })
  ).json;
  await spend(mom, "family", "Joint", -300);
  await spend(mom, space.id, "Parents' savings", -500);

  // Accounts are a merged list: both, each with its space, and tabs to filter.
  const page = await signedIn(browser, mom);
  await page.goto("/money/accounts");
  await expect(page.getByText("Joint").first()).toBeVisible();
  await expect(page.getByText("Parents' savings").first()).toBeVisible();
  await page.getByRole("tab", { name: "Parents" }).click();
  await expect(page.getByText("Joint")).toHaveCount(0);
  await expect(page.getByText("Parents' savings").first()).toBeVisible();

  // Dad only reads Parents: its budget says so.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  await pickSpace(dadPage, "Parents");
  await expect(dadPage.getByText("You can only look at this space’s budget.")).toBeVisible();
});

test("a space is created up front in Settings", async ({ browser }) => {
  const { owner: mom } = await household([{ name: "Marc Keller" }, { name: "Léa Keller" }]);
  const page = await signedIn(browser, mom);
  await page.goto("/settings/spaces");
  await expect(page.getByText("No shared spaces yet.", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "New space" }).click();
  const dialog = page.getByRole("dialog", { name: "New space" });
  // Nobody picked yet: it can't be created.
  await dialog.getByLabel("Name").fill("Parents");
  await expect(dialog.getByRole("button", { name: "New space" })).toBeDisabled();
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("combobox", { name: "What Marc Keller may do" }).click();
  await page.getByRole("option", { name: "Can only look" }).click();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();
  await expect(page.getByText("Parents")).toBeVisible();
});
