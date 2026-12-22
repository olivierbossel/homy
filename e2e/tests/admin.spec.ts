import { expect, test } from "@playwright/test";
import { ADMIN_EMAIL, API_URL, admin, api, household, PASSWORD, signedIn } from "./helpers";

// Runs in its own project, after every other test: these settings are global.
test.describe.configure({ mode: "serial" });

let adminToken: string;
const adminMember = () => ({ token: adminToken, id: "", email: ADMIN_EMAIL, name: "Ida Admin" });

test.beforeAll(async () => {
  adminToken = await admin();
});

test.afterAll(async () => {
  await api("PATCH", "/api/instance/settings", adminToken, {
    signup: "open",
    household_creation: "anyone",
  });
});

test("the admin sees households and users, and deletes a household", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const name = `Keller ${Date.now().toString(36)}`;
  await api("PATCH", "/api/households/current", owner.token, { name });

  const page = await signedIn(browser, adminMember());
  await page.goto("/");
  await page.getByRole("button", { name: /Ida Admin/ }).click();
  await page.getByRole("menuitem", { name: "Installation" }).click();
  await expect(page.getByRole("heading", { name: "Installation" })).toBeVisible();

  const row = page.getByRole("row").filter({ hasText: name });
  await expect(row).toContainText(owner.email);
  await expect(row.getByRole("cell").nth(2)).toHaveText("2");

  await page.getByRole("tab", { name: "Users" }).click();
  const ana = page.getByRole("row").filter({ hasText: members[0].email });
  await expect(
    ana.getByRole("switch", { name: "Ana Keller administers the installation" }),
  ).not.toBeChecked();

  await page.getByRole("tab", { name: "Households" }).click();
  await row.getByRole("button", { name: `Delete ${name}` }).click();
  const dialog = page.getByRole("dialog", { name: `Delete “${name}”?` });
  await dialog.getByLabel(`Type “${name}” to confirm`).fill(name);
  await dialog.getByRole("button", { name: "Delete household" }).click();
  await expect(page.getByText(`“${name}” was deleted`)).toBeVisible();
  await expect(page.getByRole("row").filter({ hasText: name })).toHaveCount(0);
  expect((await api("GET", "/api/me", owner.token)).json.current_household_id).toBeNull();
});

test("a member has no Installation entry and no access", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("button", { name: /Nora Keller/ }).click();
  await expect(page.getByRole("menuitem", { name: "Settings" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Installation" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.goto("/admin");
  await expect(page).toHaveURL(/\/$/);
  expect((await api("GET", "/api/instance/users", owner.token)).status).toBe(403);
});

test("the admin limits signup and household creation", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Settings" }).click();

  await page.getByRole("combobox", { name: "Who can create a household" }).click();
  await page.getByRole("option", { name: "Only admins" }).click();
  await expect(page.getByText("Saved").first()).toBeVisible();
  await page.getByRole("combobox", { name: "Who can create an account" }).click();
  await page.getByRole("option", { name: "Only people with an invite code" }).click();
  await expect.poll(async () => (await api("GET", "/api/health")).json.signup).toBe("invite_only");

  // A member can only join households now.
  const member = await signedIn(browser, owner);
  await member.goto("/");
  await member.getByRole("button", { name: /Keller.*Owner$/ }).click();
  await expect(member.getByRole("menuitem", { name: "Join with a code…" })).toBeVisible();
  await expect(member.getByRole("menuitem", { name: "New household…" })).toHaveCount(0);

  // The register screen asks for a code and doesn't offer a household of one's own.
  const ctx = await browser.newContext();
  await ctx.addInitScript((serverUrl) => {
    localStorage.setItem("homy.session", JSON.stringify({ serverUrl, token: null }));
    localStorage.setItem("homy.language", "en");
  }, API_URL);
  const visitor = await ctx.newPage();
  await visitor.goto("/register");
  await expect(visitor.getByText(/This server is invite only/)).toBeVisible();
  await expect(visitor.getByLabel("Household name")).toHaveCount(0);
  await visitor.getByLabel("Your name").fill("Max");
  await visitor.getByLabel("Email").fill(`max-${Date.now()}@e2e.test`);
  await visitor.getByLabel("Password").fill(PASSWORD);
  await visitor.getByRole("button", { name: "Create account" }).click();
  await expect(visitor.getByText("Required")).toBeVisible();

  // Back to open.
  await page.getByRole("combobox", { name: "Who can create an account" }).click();
  await page.getByRole("option", { name: "Anyone with the server's address" }).click();
  await page.getByRole("combobox", { name: "Who can create a household" }).click();
  await page.getByRole("option", { name: "Anyone signed in" }).click();
  await expect.poll(async () => (await api("GET", "/api/health")).json.signup).toBe("open");
});
