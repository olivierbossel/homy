import { api, household, PASSWORD, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

const nav = (page: Page) => page.getByRole("navigation", { name: "Modules" });
const text = (name: string, body: string) => ({ name, type: "text/plain", bytes: body });
const isoDay = (offset: number) => {
  const d = new Date();
  d.setDate(d.getDate() + offset);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** A guest joins with an invite the owner makes through the API. */
async function guestOf(owner: { token: string }, lastDay: string | null) {
  const inv = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
    profile: "guest",
    access_until: lastDay,
  });
  expect(inv.status, JSON.stringify(inv.json)).toBe(201);
  const r = await api("POST", "/api/auth/register", undefined, {
    email: `guest-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@e2e.test`,
    name: "Mamie Rose",
    password: PASSWORD,
    invite_code: inv.json.code,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return { token: r.json.token, id: r.json.user.id, email: r.json.user.email, name: "Mamie Rose" };
}

test("the owner invites a guest until a date", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/members");
  await page.getByRole("combobox", { name: "Joins as" }).click();
  await page.getByRole("option", { name: "Guest" }).click();
  await page.getByLabel("Last day").fill(isoDay(7));
  await page.getByRole("button", { name: "Invite someone" }).click();
  await expect(page.getByText(/Share this code/)).toBeVisible();
  const code = (await page.locator("code").first().textContent())?.trim() ?? "";

  const r = await api("POST", "/api/auth/register", undefined, {
    email: `rose-${Date.now()}@e2e.test`,
    name: "Rose Keller",
    password: PASSWORD,
    invite_code: code,
  });
  expect(r.status).toBe(201);
  const policy = await api(
    "GET",
    `/api/households/current/members/${r.json.user.id}/policy`,
    owner.token,
  );
  expect(policy.json.profile).toBe("guest");
  expect(policy.json.access_until).toBe(isoDay(7));

  // The member list says until when.
  await page.reload();
  const row = page.getByRole("listitem").filter({ hasText: "Rose Keller" });
  await expect(row.getByText(/^Guest until /)).toBeVisible();
});

test("a guest sees the Family calendar and lists, nothing else", async ({ browser }) => {
  const { owner } = await household();
  const guest = await guestOf(owner, isoDay(3));
  const day = isoDay(1);
  await api("POST", "/api/events", owner.token, {
    title: "Pick up Léo at school",
    starts_at: `${day}T15:30:00Z`,
    ends_at: `${day}T16:00:00Z`,
    all_day: false,
    space: "family",
  });
  await api("POST", "/api/shopping/lists", owner.token, { name: "Groceries", space: "family" });

  const page = await signedIn(browser, guest);
  await page.goto("/");
  await expect(nav(page).getByRole("link", { name: "Calendar" })).toBeVisible();
  await expect(nav(page).getByRole("link", { name: "Shopping" })).toBeVisible();
  for (const name of ["Inbox", "Money", "Documents", "Photos", "Contacts"])
    await expect(nav(page).getByRole("link", { name })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "To review" })).toHaveCount(0);

  // No Inbox: its URL goes back to Today.
  await page.goto("/inbox");
  await expect(page).toHaveURL(/\/$/);

  await page.goto("/calendar");
  // The month cell is narrow: the title is there even when only the time shows.
  await expect(page.getByText("Pick up Léo at school").first()).toBeAttached();
  await page.goto("/shopping");
  await expect(page.getByText("Groceries").first()).toBeVisible();
});

test("after the last day, a guest is shown that access ended", async ({ browser }) => {
  const { owner } = await household();
  const guest = await guestOf(owner, isoDay(2));
  const page = await signedIn(browser, guest);
  await page.goto("/");
  await expect(nav(page).getByRole("link", { name: "Calendar" })).toBeVisible();

  // The owner moves the last day to yesterday from the member sheet.
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/household/members");
  await ownerPage
    .getByRole("listitem")
    .filter({ hasText: "Mamie Rose" })
    .getByRole("button", { name: "Manage" })
    .click();
  const sheet = ownerPage.getByRole("dialog", { name: "Mamie Rose" });
  await expect(sheet.getByRole("button", { name: "Guest" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(sheet.getByRole("heading", { name: "Storage" })).toHaveCount(0);
  await sheet.getByLabel("Last day").fill(isoDay(-1));
  await sheet.getByLabel("Last day").blur();
  await expect.poll(async () => (await api("GET", "/api/me", guest.token)).status).toBe(403);

  await page.reload();
  await expect(page.getByRole("heading", { name: "Your guest access has ended" })).toBeVisible();
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login/);
});

test("a child's Family uploads wait for a parent", async ({ browser }) => {
  const { owner, members } = await household([
    { name: "Léo Keller", child: true },
    { name: "Ana Keller" },
  ]);
  const [leo, ana] = members;
  const drawing = await upload("/api/documents", leo.token, text("Dragon drawing.txt", "rawr"), {
    space: "family",
  });
  expect(drawing.json.awaiting_approval).toBe(true);
  await upload("/api/documents", leo.token, text("Secret diary.txt", "shh"), { space: "family" });

  // Léo sees both as waiting.
  const leoPage = await signedIn(browser, leo);
  await leoPage.goto("/documents");
  const row = leoPage.getByRole("button", { name: /Dragon drawing/ });
  await expect(row.getByText("Waiting for approval")).toBeVisible();

  // Nora decides in the Inbox, from Today.
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: /Dragon drawing/ }).click();
  const waiting = page.getByRole("listitem").filter({ hasText: "Dragon drawing" });
  await expect(waiting.getByText(/Léo Keller asks to share/)).toBeVisible();
  await waiting.getByRole("button", { name: "Share: Dragon drawing" }).click();
  await expect(page.getByText("Shared", { exact: true })).toBeVisible();
  await expect(waiting).toHaveCount(0);
  await page.getByRole("button", { name: "Keep private: Secret diary" }).click();
  const ask = page.getByRole("dialog", { name: "Keep “Secret diary” private?" });
  await ask.getByRole("button", { name: "Keep private" }).click();
  await expect(page.getByText("Kept private to Léo Keller")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();

  // Ana sees the shared one only.
  const docs = await api("GET", "/api/documents", ana.token);
  expect(docs.json.items.map((d: { title: string }) => d.title)).toEqual(["Dragon drawing"]);
  await leoPage.reload();
  await expect(leoPage.getByText("Waiting for approval")).toHaveCount(0);
});

test("the owner can let a child share without approval", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo Keller", child: true }]);
  const [leo] = members;
  const page = await signedIn(browser, owner);
  await page.goto("/household/members");
  await page
    .getByRole("listitem")
    .filter({ hasText: "Léo Keller" })
    .getByRole("button", { name: "Manage" })
    .click();
  const sheet = page.getByRole("dialog", { name: "Léo Keller" });
  const approval = sheet.getByRole("switch", { name: /Uploads to Family need your OK/ });
  await expect(approval).toBeChecked();
  await approval.click();
  await expect(approval).not.toBeChecked();
  await expect
    .poll(
      async () =>
        (await api("GET", `/api/households/current/members/${leo.id}/policy`, owner.token)).json
          .uploads_need_approval,
    )
    .toBe(false);

  const r = await upload("/api/documents", leo.token, text("Poem.txt", "roses"), {
    space: "family",
  });
  expect(r.json.awaiting_approval).toBe(false);
  const family = (await api("GET", "/api/spaces", leo.token)).json.find(
    (s: { kind: string }) => s.kind === "family",
  );
  expect(r.json.space_id).toBe(family.id);
});

test("a guest's phone dock has no scan button @mobile", async ({ browser }) => {
  const { owner } = await household();
  const guest = await guestOf(owner, null);
  const page = await signedIn(browser, guest, { viewport: { width: 412, height: 839 } });
  await page.goto("/");
  const dock = page.getByRole("navigation", { name: "Modules" }).last();
  await expect(dock.getByRole("link", { name: "Calendar" })).toBeVisible();
  await expect(dock.getByRole("link", { name: "Inbox" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Take a photo" })).toHaveCount(0);
});
