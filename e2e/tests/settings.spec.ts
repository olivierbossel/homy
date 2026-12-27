import { api, household, PASSWORD, pageOption, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const mine = (page: Page) => page.getByRole("navigation", { name: "Settings", exact: true });
const ours = (page: Page) => page.getByRole("navigation", { name: "Household settings" });

/** `household()` names every household Keller. */
const householdName = async (_token: string) => "Keller";

test("my settings and the household's are two pages, each with its apps", async ({ browser }) => {
  const { owner } = await household([], ["money", "documents", "photos", "calendar"]);
  const name = await householdName(owner.token);
  const page = await signedIn(browser, owner);
  await page.goto("/");

  // The household's settings have their own entry at the bottom of the menu.
  await page.getByRole("link", { name: "Household settings" }).click();
  await expect(page).toHaveURL(/\/household\/general$/);
  await expect(page.getByRole("heading", { level: 1, name: "Household settings" })).toBeVisible();
  await expect(page.getByText(`These apply to everyone in ${name}.`)).toBeVisible();
  await expect(page.getByLabel("Name")).toHaveValue(name);
  for (const s of ["General", "Members", "Apps", "Channels", "AI", "Categories", "Storage"])
    await expect(ours(page).getByRole("link", { name: s, exact: true })).toBeVisible();
  await expect(ours(page).getByRole("link", { name: "Photos" })).toBeVisible();
  await expect(mine(page)).toHaveCount(0);

  // My own settings hold nothing of the household's.
  await page.goto("/settings");
  await expect(page).toHaveURL(/\/settings\/preferences$/);
  await expect(page.getByRole("heading", { level: 1, name: "Settings" })).toBeVisible();
  await expect(page.getByText("Only you see and change these.")).toBeVisible();
  for (const s of [
    "Preferences",
    "Digest",
    "Usage",
    "Connected accounts",
    "Messaging",
    "Agent & API tokens",
  ])
    await expect(mine(page).getByRole("link", { name: s, exact: true })).toBeVisible();
  // Addresses are connected accounts: there is no Email section.
  await expect(mine(page).getByRole("link", { name: "Email", exact: true })).toHaveCount(0);
  for (const s of ["Members", "Storage", "AI"])
    await expect(mine(page).getByRole("link", { name: s, exact: true })).toHaveCount(0);
  await expect(mine(page).getByRole("link", { name: "Photos" })).toBeVisible();
});

test("a plain member sees a minimal household page", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }], ["documents", "photos"]);
  const name = await householdName(owner.token);
  const page = await signedIn(browser, members[0]);
  await page.goto("/household");
  await expect(page).toHaveURL(/\/household\/general$/);

  await expect(ours(page).getByRole("link")).toHaveText(["General", "Members"]);
  // The name is read, not edited, and the member can still leave.
  await expect(page.getByLabel("Name")).toHaveCount(0);
  await expect(page.getByText(name, { exact: true }).last()).toBeVisible();
  await expect(page.getByText("Only the owner and admins can change this.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Leave household" })).toBeVisible();

  // Pages they may not see send them back to General.
  for (const s of ["apps", "ai", "storage", "channels", "photos"]) {
    await page.goto(`/household/${s}`);
    await expect(page).toHaveURL(/\/household\/general$/);
  }
  // Their own app preferences are still theirs.
  await page.goto("/settings/photos");
  await expect(page.getByRole("heading", { level: 2, name: "Photos", exact: true })).toBeVisible();
  await expect(page.getByRole("link", { name: /settings for the whole household/ })).toHaveCount(0);
});

test("a guest has no Email section and the member's household page", async ({ browser }) => {
  const { owner } = await household([], ["documents", "calendar"]);
  const inv = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
    profile: "guest",
    access_until: null,
  });
  expect(inv.status, JSON.stringify(inv.json)).toBe(201);
  const r = await api("POST", "/api/auth/register", undefined, {
    email: `guest-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@e2e.test`,
    name: "Mamie Rose",
    password: PASSWORD,
    invite_code: inv.json.code,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const page = await signedIn(browser, {
    token: r.json.token,
    id: r.json.user.id,
    email: r.json.user.email,
    name: "Mamie Rose",
  });

  await page.goto("/settings/preferences");
  await expect(mine(page).getByRole("link", { name: "Preferences" })).toBeVisible();
  // The household switcher says Guest, not Member.
  const switcher = page.getByRole("button", { name: /Keller/ }).first();
  await expect(switcher).toContainText("Guest");
  await expect(switcher).not.toContainText("Member");
  await expect(mine(page).getByRole("link", { name: "Connected accounts" })).toHaveCount(0);
  await expect(mine(page).getByRole("link", { name: "Agent & API tokens" })).toBeVisible();
  await page.goto("/settings/email");
  await expect(page).toHaveURL(/\/settings\/preferences$/);

  await page.goto("/household");
  await expect(ours(page).getByRole("link")).toHaveText(["General", "Members"]);
});

test("an admin manages the household but not its storage", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const r = await api("PATCH", `/api/households/current/members/${ana.id}`, owner.token, {
    role: "admin",
  });
  expect(r.status).toBe(204);
  const page = await signedIn(browser, ana);
  await page.goto("/household/general");
  for (const s of ["Apps", "Channels", "AI"])
    await expect(ours(page).getByRole("link", { name: s, exact: true })).toBeVisible();
  await expect(ours(page).getByRole("link", { name: "Storage" })).toHaveCount(0);
});

test("old tab links land on the new pages", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, owner);
  for (const [tab, path] of [
    ["email", "settings/connections"],
    ["account", "settings/preferences"],
    ["tokens", "settings/tokens"],
    ["household", "household/general"],
    ["members", "household/members"],
    ["ai", "household/ai"],
    ["channels", "household/channels"],
  ]) {
    await page.goto(`/settings?tab=${tab}`);
    await expect(page).toHaveURL(new RegExp(`/${path}$`));
  }
  // A member's Channels are their own chats.
  const ana = await signedIn(browser, members[0]);
  await ana.goto("/settings?tab=channels");
  await expect(ana).toHaveURL(/\/settings\/messaging$/);
});

/** My settings, open in the drawer over an app. */
const drawer = (page: Page, section: string) =>
  page.getByRole("dialog", { name: `Settings · ${section}` });

test("an app's Options menu opens my preferences beside the app, linked to the household's", async ({
  browser,
}) => {
  const { owner } = await household([], ["photos"]);
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await pageOption(page, "Photos settings");
  await expect(drawer(page, "Photos")).toBeVisible();
  // The address is the section's own page; Back closes the drawer, on the app.
  await expect(page).toHaveURL(/\/settings\/photos$/);
  await page.goBack();
  await expect(drawer(page, "Photos")).toBeHidden();
  await expect(page).toHaveURL(/\/photos$/);
  await expect(page.getByRole("heading", { level: 1, name: "Photos" })).toBeVisible();

  // The household's settings are a page, and so are mine from there.
  await pageOption(page, "Photos settings");
  await page.getByRole("link", { name: "Photos settings for the whole household" }).click();
  await expect(page).toHaveURL(/\/household\/photos$/);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByText("Analysis", { exact: true }).first()).toBeVisible();
  await page.getByRole("link", { name: "Your own Photos preferences" }).click();
  await expect(page).toHaveURL(/\/settings\/photos$/);
  await expect(mine(page)).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // `?open=settings` on the app opens the drawer too, and closing it stays on the app.
  await page.goto("/photos?open=settings");
  await expect(drawer(page, "Photos")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page).toHaveURL(/\/photos$/);
});

test("with the keyboard, a setting changes the app behind the drawer", async ({ browser }) => {
  const { owner } = await household([], ["documents"]);
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  // Behind an open drawer the page is hidden from the accessibility tree, not from sight.
  const tree = page.locator('nav[aria-label="Folders"]');
  await expect(tree).toBeVisible();

  const options = page.getByRole("button", { name: "Options", exact: true });
  const openSettings = async () => {
    await page.keyboard.press("Enter");
    await expect(page.getByRole("menuitem").first()).toBeFocused();
    await page.keyboard.press("End");
    await expect(page.getByRole("menuitem", { name: "Documents settings" })).toBeFocused();
    await page.keyboard.press("Enter");
  };
  await options.focus();
  await openSettings();
  const settings = drawer(page, "Documents");
  await expect(settings).toBeVisible();
  await expect(tree).toBeVisible();
  const toggle = settings.getByRole("switch", { name: "Show the folder tree" });
  for (let i = 0; i < 15 && !(await toggle.evaluate((el) => el === document.activeElement)); i++)
    await page.keyboard.press("Tab");
  await page.keyboard.press("Space");
  await expect(tree).toHaveCount(0);
  await expect(settings).toBeVisible();

  // Reloading keeps the drawer over the app; closing gives focus back to the page.
  await page.keyboard.press("Escape");
  await expect(settings).toBeHidden();
  await expect(options).toBeFocused();
  await openSettings();
  await expect(settings).toBeVisible();
  await page.reload();
  await expect(settings).toBeVisible();
  await settings.getByRole("button", { name: "Close" }).click();
  await expect(settings).toBeHidden();
  await expect(page).toHaveURL(/\/documents$/);
});

test("on a phone, an app's Options menu opens my preferences over it @mobile", async ({
  browser,
}) => {
  const { owner } = await household([], ["calendar"]);
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 839 } });
  await page.goto("/calendar");
  await pageOption(page, "Calendar settings");
  await expect(drawer(page, "Calendar")).toBeVisible();
  await page.goBack();
  await expect(drawer(page, "Calendar")).toBeHidden();
  await expect(page).toHaveURL(/\/calendar$/);
});

test("on a phone, each settings page is a list that opens its sections @mobile", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 839 } });
  await page.goto("/");
  await page.getByRole("button", { name: /^More/ }).click();
  await page.getByRole("link", { name: "Household settings" }).click();
  await expect(page).toHaveURL(/\/household$/);
  await ours(page).getByRole("link", { name: "Members" }).click();
  await expect(page).toHaveURL(/\/household\/members$/);
  await expect(ours(page)).toBeHidden();
  await page.getByRole("link", { name: "Household settings" }).first().click();
  await expect(page).toHaveURL(/\/household$/);

  await page.goto("/settings");
  await mine(page).getByRole("link", { name: "Connected accounts" }).click();
  await expect(page).toHaveURL(/\/settings\/connections$/);
  await expect(mine(page)).toBeHidden();
});
