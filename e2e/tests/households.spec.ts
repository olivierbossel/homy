import { API_URL, api, household, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

/** The household switcher at the top of the nav (or in the mobile "More" sheet). */
const switcher = (page: Page, name: string) =>
  page.getByRole("button", { name: new RegExp(`${name}.*(Owner|Admin|Member)$`) });

/** Which household the app shows, when there is no switcher: a member of only one has none. */
const inHousehold = async (page: Page, name: string) => {
  await page.goto("/household/general");
  await expect(page.getByText(`These apply to everyone in ${name}.`)).toBeVisible();
  await expect(switcher(page, name)).toHaveCount(0);
};

const currentHousehold = async (token: string) =>
  (await api("GET", "/api/me", token)).json.current_household_id as string;

const text = (name: string, body: string) => ({ name, type: "text/plain", bytes: body });

test("an owner creates a second household and switches between the two", async ({ browser }) => {
  const { owner } = await household();
  await upload("/api/documents", owner.token, text("Lease.txt", "lease"), { space: "family" });

  const page = await signedIn(browser, owner);
  await page.goto("/");
  // One household: nothing to switch between. A new one is made from the account's menu.
  await expect(page.getByRole("button", { name: /^Spaces shown/ })).toBeVisible();
  await expect(switcher(page, "Keller")).toHaveCount(0);
  await page.getByRole("button", { name: owner.name }).click();
  await page.getByRole("menuitem", { name: "New household…" }).click();
  const dialog = page.getByRole("dialog", { name: "New household" });
  await dialog.getByLabel("Name").fill("Chalet");
  await dialog.getByRole("button", { name: "Create household" }).click();

  // A new household starts with its app picker, and it's the one that opens from now on.
  await expect(page.getByRole("heading", { name: "Choose your apps" })).toBeVisible();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(switcher(page, "Chalet")).toBeVisible();
  await page.goto("/documents");
  await expect(page.getByRole("heading", { name: "Documents" })).toBeVisible();
  await expect(page.getByText("Lease")).toHaveCount(0);

  await switcher(page, "Chalet").click();
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem", { name: /Keller/ })).toBeVisible();
  await menu.getByRole("menuitem", { name: /Keller/ }).click();
  await expect(switcher(page, "Keller")).toBeVisible();
  await expect(page.getByText("Lease")).toBeVisible();

  // The last one used opens next time.
  await expect
    .poll(async () => {
      const me = (await api("GET", "/api/me", owner.token)).json;
      return me.households.find((h: { id: string }) => h.id === me.current_household_id).name;
    })
    .toBe("Keller");
});

test("a member joins a second household with a code, then leaves it", async ({ browser }) => {
  const { owner } = await household();
  const { owner: sam } = await household();
  await api("PATCH", "/api/households/current", sam.token, { name: "Sam's flat" });
  const invite = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
  });

  const page = await signedIn(browser, sam);
  await page.goto("/");
  await page.getByRole("button", { name: sam.name }).click();
  await page.getByRole("menuitem", { name: "Join with a code…" }).click();
  const dialog = page.getByRole("dialog", { name: "Join a household" });
  await dialog.getByLabel("Invite code").fill(invite.json.code);
  await dialog.getByRole("button", { name: "Join" }).click();
  await expect(page.getByText("You joined “Keller”")).toBeVisible();
  await expect(switcher(page, "Keller")).toBeVisible();

  // The owner can't leave: they're its only owner.
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/household/general");
  const ownerDanger = ownerPage.getByRole("region", { name: "Danger zone" });
  await expect(ownerDanger.getByText(/You're its only owner/)).toBeVisible();
  await expect(ownerDanger.getByRole("button", { name: "Leave household" })).toBeDisabled();

  await page.goto("/household/general");
  const danger = page.getByRole("region", { name: "Danger zone" });
  await expect(danger.getByRole("button", { name: "Delete household" })).toHaveCount(0);
  await danger.getByRole("button", { name: "Leave household" }).click();
  const confirm = page.getByRole("dialog", { name: "Leave “Keller”?" });
  await confirm.getByRole("button", { name: "Leave household" }).click();
  await expect(page.getByText("You left “Keller”")).toBeVisible();
  await inHousehold(page, "Sam's flat");

  const members = await api("GET", "/api/households/current/members", owner.token);
  expect(members.json.map((m: { user_id: string }) => m.user_id)).not.toContain(sam.id);
});

test("the owner deletes a household; a member left with none can join another", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const keller = await currentHousehold(owner.token);
  const chalet = await api("POST", "/api/households", owner.token, { name: "Chalet" });
  expect(chalet.status).toBe(201);
  await api("PUT", "/api/households/current/apps", owner.token, { enabled: ["documents"] });
  await api("POST", `/api/households/${keller}/use`, owner.token);

  const anaPage = await signedIn(browser, ana);
  await inHousehold(anaPage, "Keller");

  const page = await signedIn(browser, owner);
  await page.goto("/household/general");
  await page
    .getByRole("region", { name: "Danger zone" })
    .getByRole("button", { name: "Delete household" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Delete this household" });
  const submit = dialog.getByRole("button", { name: "Delete household" });
  await dialog.getByLabel("Type “Keller” to confirm").fill("keller");
  await expect(submit).toBeDisabled();
  await dialog.getByLabel("Type “Keller” to confirm").fill("Keller");
  await submit.click();
  await expect(page.getByText("“Keller” was deleted")).toBeVisible();
  await inHousehold(page, "Chalet");

  // Ana was only in Keller: she's offered to create or join one.
  await anaPage.reload();
  await expect(anaPage.getByRole("heading", { name: "You're not in a household" })).toBeVisible();
  const invite = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
  });
  await anaPage.getByRole("button", { name: "Join a household" }).click();
  const join = anaPage.getByRole("dialog", { name: "Join a household" });
  await join.getByLabel("Invite code").fill(invite.json.code);
  await join.getByRole("button", { name: "Join" }).click();
  await expect(anaPage.getByRole("button", { name: /^Spaces shown/ })).toBeVisible();
  await inHousehold(anaPage, "Chalet");
});

test("a stored household the user is no longer in falls back to another one", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.context().addInitScript(
    ([serverUrl, token]) => {
      localStorage.setItem(
        "homy.session",
        JSON.stringify({ serverUrl, token, householdId: "0190a000-0000-7000-8000-000000000000" }),
      );
    },
    [API_URL, owner.token],
  );
  await inHousehold(page, "Keller");
  await expect(page.getByText("You no longer have access to this household")).toHaveCount(0);
});

test("switching households on a phone", async ({ browser }) => {
  const { owner } = await household();
  await api("POST", "/api/households", owner.token, { name: "Chalet" });
  const chalet = await currentHousehold(owner.token);
  await api("PUT", "/api/households/current/apps", owner.token, { enabled: ["documents"] });
  expect(chalet).toBeTruthy();

  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/");
  await page.getByRole("button", { name: "More" }).click();
  await switcher(page, "Chalet").click();
  await page.getByRole("menuitem", { name: /Keller/ }).click();
  await expect(switcher(page, "Keller")).toBeVisible();
  await expect(page.getByRole("link", { name: "Money" })).toBeVisible();
});

test("the first open waits for the household, then loads the page once", async ({ browser }) => {
  const { owner } = await household();
  await upload("/api/inbox", owner.token, {
    name: "flyer.txt",
    type: "text/plain",
    bytes: "A flyer",
  });
  // Signed in, no household chosen on this device yet: the server says which one opens.
  const page = await signedIn(browser, owner);
  const without: string[] = [];
  page.on("request", (r) => {
    const path = new URL(r.url()).pathname;
    if (/^\/api\/(inbox|spaces|households\/current)/.test(path) && r.method() === "GET")
      if (!r.headers()["x-household-id"]) without.push(path);
  });
  await page.route("**/api/me", async (route) => {
    await new Promise((r) => setTimeout(r, 1500));
    await route.continue();
  });
  await page.goto("/inbox");
  const flyer = page.getByRole("listitem").filter({ hasText: "flyer.txt" });
  await flyer.click({ button: "right" });
  const menu = page.getByRole("menu");
  await expect(menu).toBeVisible();
  // Nothing loads again behind the menu, which would close it.
  await page.waitForTimeout(2000);
  await expect(menu).toBeVisible();
  expect(without).toEqual([]);
});
