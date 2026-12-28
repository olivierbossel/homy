import { API_URL, api, household } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

const PASSWORD = "correct horse battery";
const unique = () => `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;

/** A fresh browser with no session, pointed at the e2e server through the Connect screen. */
async function connected(browser: Browser): Promise<Page> {
  // A server where nobody has an account opens the account form instead (setup.spec.ts).
  await household();
  const ctx = await browser.newContext();
  await ctx.addInitScript(() => localStorage.setItem("homy.language", "en"));
  const page = await ctx.newPage();
  await page.goto("/connect");
  await page.getByRole("button", { name: /^I have a Homy server/ }).click();
  await page.getByLabel("Address or pairing code").fill(API_URL);
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByRole("button", { name: "Yes, connect" }).click();
  await expect(page.getByText("Welcome back")).toBeVisible();
  return page;
}

const nav = (page: Page) => page.getByRole("navigation", { name: "Modules" });
const greeting = /Good (morning|afternoon|evening)/;

test("a new owner signs up, picks apps, signs out and back in", async ({ browser }) => {
  const email = `new-${unique()}@e2e.test`;
  const page = await connected(browser);

  await page.getByRole("link", { name: "New here? Create an account" }).click();
  await expect(page.getByText("Create your account")).toBeVisible();
  // The form says what is wrong before anything is sent.
  await page.getByRole("button", { name: "Create account" }).click();
  await expect(page.getByLabel("Your name")).toHaveAttribute("aria-invalid", "true");

  await page.getByLabel("Your name").fill("Mia Brunner");
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByLabel("Household name").fill("Brunner");
  await page.getByRole("button", { name: "Create account" }).click();

  // First run: everything is preselected; the owner turns Money off.
  await expect(page.getByRole("heading", { name: "Choose your apps" })).toBeVisible();
  const invoices = page.getByRole("switch", { name: /^Money/ });
  await expect(invoices).toBeChecked();
  await invoices.click();
  await expect(invoices).not.toBeChecked();
  await page.getByRole("button", { name: "Continue" }).click();

  await expect(page.getByRole("heading", { name: greeting })).toBeVisible();
  await expect(nav(page).getByRole("link", { name: "Calendar" })).toBeVisible();
  await expect(nav(page).getByRole("link", { name: "Money" })).toHaveCount(0);

  // Sign out from the user menu, then back in.
  await page.getByRole("button", { name: "Mia Brunner" }).click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page.getByText("Welcome back")).toBeVisible();

  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill("wrong password!");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByLabel("Email")).toBeVisible();
  await expect(page.getByRole("heading", { name: greeting })).toHaveCount(0);

  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  // The app picker is done once: straight to Today with the same apps.
  await expect(page.getByRole("heading", { name: greeting })).toBeVisible();
  await expect(nav(page).getByRole("link", { name: "Money" })).toHaveCount(0);
});

test("a member joins the household with an invite code", async ({ browser }) => {
  const { owner } = await household();
  const ownerCtx = await browser.newContext();
  await ownerCtx.addInitScript(
    ([serverUrl, token]) => {
      localStorage.setItem("homy.session", JSON.stringify({ serverUrl, token, householdId: null }));
      localStorage.setItem("homy.language", "en");
    },
    [API_URL, owner.token],
  );
  const ownerPage = await ownerCtx.newPage();
  await ownerPage.goto("/household/members");
  await ownerPage.getByRole("button", { name: "Invite someone" }).click();
  await expect(ownerPage.getByText(/Share this code/)).toBeVisible();
  const code = (await ownerPage.locator("code").first().textContent())?.trim() ?? "";
  expect(code).not.toBe("");

  const email = `joiner-${unique()}@e2e.test`;
  const page = await connected(browser);
  await page.getByRole("link", { name: "New here? Create an account" }).click();
  await page.getByLabel("Your name").fill("Tom Keller");
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByLabel("Invite code (optional)").fill(code);
  await page.getByRole("button", { name: "Create account" }).click();

  // A member does not get the app picker: straight into the owner's household.
  await expect(page.getByRole("heading", { name: greeting })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Choose your apps" })).toHaveCount(0);

  await ownerPage.reload();
  await expect(ownerPage.getByText(email)).toBeVisible();

  // The code works once.
  const again = await api("POST", "/api/auth/register", undefined, {
    email: `again-${unique()}@e2e.test`,
    name: "Someone Else",
    password: PASSWORD,
    invite_code: code,
  });
  expect(again.status).toBeGreaterThanOrEqual(400);
});

test("the sign-in screen fits a phone @mobile", async ({ page }) => {
  await page.addInitScript((serverUrl) => {
    localStorage.setItem(
      "homy.session",
      JSON.stringify({ serverUrl, token: null, householdId: null }),
    );
    localStorage.setItem("homy.language", "en");
  }, API_URL);
  await page.goto("/login");
  await expect(page.getByText("Welcome back")).toBeVisible();
  const signIn = page.getByRole("button", { name: "Sign in" });
  await expect(signIn).toBeInViewport();
  const { scroll, width } = await page.evaluate(() => ({
    scroll: document.documentElement.scrollWidth,
    width: window.innerWidth,
  }));
  expect(scroll).toBeLessThanOrEqual(width);
});
