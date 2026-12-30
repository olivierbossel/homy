import { ADMIN_EMAIL, API_URL, admin, aiUse, api, household, PASSWORD, signedIn } from "./helpers";
import { expect, test } from "./test";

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
  // It opens on Logs when something went wrong lately, as other tests do on purpose.
  await page.getByRole("tab", { name: "Households" }).click();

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

test("the address keeps the tab the admin chose", async ({ browser }) => {
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin?tab=logs");
  await expect(page.getByRole("tab", { name: "Logs" })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("tab", { name: "Households" }).click();
  await expect(page).toHaveURL(/tab=households/);
  await page.reload();
  await expect(page.getByRole("tab", { name: "Households" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("the admin sees the server's version and database", async ({ browser }) => {
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Settings" }).click();
  const about = page.getByTestId("instance-about");
  await expect(about.getByRole("heading", { name: "This server" })).toBeVisible();
  const { json } = await api("GET", "/api/instance/about", adminToken);
  await expect(about.getByTestId("about-version")).toHaveText(json.version);
  // The e2e API runs on the development Postgres.
  await expect(about.getByTestId("about-database")).toHaveText("Your own PostgreSQL");
  await expect(about).toContainText(String(json.latest_schema_version));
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
  expect((await api("GET", "/api/instance/about", owner.token)).status).toBe(403);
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
  await member.getByRole("button", { name: owner.name }).click();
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

test("the admin downloads a model, a household uses it, and deleting it goes back to simple", async ({
  browser,
}) => {
  // Start from a clean slate if an earlier run left the model downloaded.
  await api("DELETE", "/api/instance/models/tiny-clip", adminToken);

  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Models" }).click();
  const row = page.getByRole("listitem").filter({ hasText: "Tiny CLIP" });
  await expect(row).toContainText("Photo search");
  await expect(page.getByRole("listitem").filter({ hasText: "Tiny faces" })).toContainText(
    "Non-commercial use only",
  );
  await row.getByRole("button", { name: "Download" }).click();
  await expect(row).toContainText("Downloaded");
  // What it can still do is in its menu, here with the keyboard.
  const menu = row.getByRole("button", { name: "Actions for Tiny CLIP" });
  await menu.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Test" }).press("Enter");
  await expect(page.getByText(/Tiny CLIP ran in \d+ ms/)).toBeVisible();

  // The admin's own household picks it for photos.
  await page.goto("/household/ai");
  const vision = aiUse(page, "Visual analysis").model;
  await vision.click();
  const picker = page.getByRole("dialog", { name: "Model · Visual analysis" });
  const clip = picker.getByRole("radio", { name: "Tiny CLIP" });
  await clip.click();
  await picker.getByRole("button", { name: "Use it", exact: true }).click();
  await expect(vision).toContainText("Tiny CLIP · on this server");
  // It can't find faces.
  await expect(aiUse(page, "Faces").row).not.toContainText("Tiny CLIP");

  await page.goto("/admin");
  await page.getByRole("tab", { name: "Models" }).click();
  await expect(row).toContainText("Used by one household");
  await menu.click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete Tiny CLIP?" });
  await expect(dialog).toContainText("One household uses it");
  await dialog.getByRole("button", { name: "Delete" }).click();
  await expect(row.getByRole("button", { name: "Download" })).toBeVisible();

  await page.goto("/household/ai");
  await expect(vision).toContainText("Tiny tags · on this server · recommended");

  // Picking a model that isn't on the server downloads it, here with the keyboard.
  await vision.focus();
  await page.keyboard.press("Enter");
  await expect(clip).toContainText("download");
  // The model in use has the focus of the list; the arrows go to the others.
  await picker.getByRole("radio", { name: "Tiny tags" }).focus();
  await page.keyboard.press("ArrowDown");
  await expect(clip).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(clip).toBeChecked();
  await picker.getByRole("button", { name: /^Download .* and use it$/ }).focus();
  await page.keyboard.press("Enter");
  await expect(picker).toBeHidden();
  await expect(vision).toContainText("Tiny CLIP · on this server");
  await api("DELETE", "/api/instance/models/tiny-clip", adminToken);
});

test("only installation admins see Models", async () => {
  const { owner } = await household();
  const r = await api("GET", "/api/instance/models", owner.token);
  expect(r.status).toBe(403);
});

test("the admin chooses the connected services and sets up Google; members then see it", async ({
  browser,
}) => {
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Settings" }).click();
  const panel = page.locator("section", {
    has: page.getByRole("heading", { name: "Connected services" }),
  });
  await expect(panel.getByTestId("redirect-uri")).toHaveText(
    /\/api\/connections\/oauth\/callback$/,
  );
  const google = panel.getByRole("form", { name: "Google" });
  await expect(google).toContainText("Not set up");
  await google.getByLabel("Client id").fill("e2e-client.apps.googleusercontent.com");
  await google.getByLabel("Client secret").fill("e2e-secret");
  await google.getByRole("button", { name: "Save" }).click();
  await expect(google).toContainText("Set up · e2e-client.apps.googleusercontent.com");
  // The secret is never sent back.
  const settings = await api("GET", "/api/instance/connections", adminToken);
  expect(JSON.stringify(settings.json)).not.toContain("e2e-secret");

  // iCloud is offered for mail only, Fastmail not at all.
  const icloud = panel.getByTestId("provider-icloud");
  for (const service of ["Calendars", "Contacts"]) {
    await icloud.getByRole("checkbox", { name: service }).click();
    await expect(icloud.getByRole("checkbox", { name: service })).not.toBeChecked();
  }
  await panel.getByRole("switch", { name: "Offered: Fastmail" }).click();
  await expect(panel.getByRole("switch", { name: "Offered: Fastmail" })).not.toBeChecked();

  // A member can't change any of it, and sees what the admin chose.
  const { owner } = await household();
  const r = await api("PUT", "/api/instance/connections/google/client", owner.token, {
    client_id: "x",
    client_secret: "y",
  });
  expect(r.status).toBe(403);
  expect(
    (await api("PUT", "/api/instance/connections/fastmail", owner.token, { enabled: true })).status,
  ).toBe(403);
  const member = await signedIn(browser, owner);
  await member.goto("/settings/connections");
  await member.getByRole("button", { name: "Connect an account" }).click();
  const dialog = member.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: /^Google/ })).toBeVisible();
  await expect(dialog.getByRole("button", { name: /^Microsoft/ })).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: /^Fastmail/ })).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: /^iCloud/ })).toHaveText(/Mail$/);
  await dialog.getByRole("button", { name: /^Google/ }).click();
  await expect(dialog.getByRole("button", { name: "Sign in with Google" })).toBeVisible();

  // Put everything back.
  await panel.getByRole("switch", { name: "Offered: Fastmail" }).click();
  await expect(panel.getByRole("switch", { name: "Offered: Fastmail" })).toBeChecked();
  for (const service of ["Calendars", "Contacts"]) {
    await icloud.getByRole("checkbox", { name: service }).click();
    await expect(icloud.getByRole("checkbox", { name: service })).toBeChecked();
  }
  await google.getByRole("button", { name: "Remove" }).click();
  await expect(google).toContainText("Not set up");
});
