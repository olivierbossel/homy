import { expect, type Locator, type Page, test } from "@playwright/test";
import { API_URL, api, household, IMAP_PORT, PASSWORD, signedIn } from "./helpers";

const address = () =>
  `me-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@mail.test`;

/** Open "Connect an account" → "Other server" and fill it for the e2e fake IMAP server. */
async function otherServer(page: Page, email: string, password: string): Promise<Locator> {
  await page.getByRole("button", { name: "Connect an account" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /^Other server/ }).click();
  // Mail only: no CalDAV or CardDAV server in this test.
  for (const name of [/^Calendars/, /^Contacts/]) {
    const box = dialog.getByRole("checkbox", { name });
    if ((await box.count()) > 0 && (await box.isChecked())) await box.click();
  }
  await expect(dialog.getByRole("checkbox", { name: /^Mail/ })).toBeChecked();
  await dialog.getByLabel("Email address or login").fill(email);
  await dialog.getByLabel("Password", { exact: true }).fill(password);
  await dialog.getByLabel("IMAP server").fill("127.0.0.1");
  await dialog.getByLabel("Port").fill(String(IMAP_PORT));
  return dialog;
}

test("a member connects a mail server once; it feeds their addresses and stays theirs", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const email = address();
  const page = await signedIn(browser, ana);
  await page.goto("/settings/connections");
  await expect(page.getByText("No account connected yet.")).toBeVisible();

  // A wrong password is refused and nothing is saved.
  let dialog = await otherServer(page, email, "wrong");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(/refused the login/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("connection")).toHaveCount(0);

  dialog = await otherServer(page, email, "app-pass");
  await dialog.getByRole("radio", { name: /^Read Search/ }).check();
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();
  const row = page.getByTestId("connection");
  await expect(row).toContainText(email);
  await expect(row).toContainText("Other server · Connected");
  await expect(row).toContainText("Assistant: Read");

  // The address shows on the Email page, where its monitors live.
  await page.goto("/settings/email");
  await expect(page.getByTestId("mailbox")).toContainText(email);

  // Its actions, from the context menu: the assistant no longer reads it.
  await page.getByRole("link", { name: "Connected accounts" }).last().click();
  await expect(page).toHaveURL(/\/settings\/connections$/);
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Services and access" }).click();
  dialog = page.getByRole("dialog");
  await dialog.getByRole("radio", { name: /^Nothing/ }).check();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(row).not.toContainText("Assistant:");
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Check now" }).click();
  await expect(page.getByText(`Checking ${email}`)).toBeVisible();

  // The owner sees none of it.
  const mine = await api("GET", "/api/connections", ana.token);
  expect(mine.json).toHaveLength(1);
  const id = mine.json[0].id;
  expect((await api("GET", `/api/connections/${id}`, owner.token)).status).toBe(404);
  expect((await api("DELETE", `/api/connections/${id}`, owner.token)).status).toBe(404);
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/settings/connections");
  await expect(ownerPage.getByText("No account connected yet.")).toBeVisible();
  await expect(ownerPage.getByText(email)).toHaveCount(0);

  // Disconnect from the "…" menu: the address leaves Homy too.
  page.once("dialog", (d) => d.accept());
  await row.getByRole("button", { name: `Actions for ${email}` }).click();
  await page.getByRole("menuitem", { name: "Disconnect" }).click();
  await expect(page.getByTestId("connection")).toHaveCount(0);
  await page.goto("/settings/email");
  await expect(page.getByTestId("mailbox")).toHaveCount(0);
});

test("a member connects Proton Mail through Proton Mail Bridge", async ({ browser }) => {
  const { members } = await household([{ name: "Lia Keller" }]);
  const email = address();
  const page = await signedIn(browser, members[0]);
  await page.goto("/settings/connections");
  await page.getByRole("button", { name: "Connect an account" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /^Proton Mail/ }).click();

  // Bridge's own password, with where to get it; the servers are Bridge's on this machine.
  await expect(dialog.getByText(/Proton Mail Bridge/)).toBeVisible();
  await expect(dialog.getByRole("link", { name: "Set up Bridge" })).toHaveAttribute(
    "href",
    /proton\.me\/support/,
  );
  await dialog.getByLabel("Email address or login").fill(email);
  await dialog.getByLabel("Bridge password").fill("app-pass");
  await dialog.getByRole("button", { name: "Servers" }).click();
  await expect(dialog.getByLabel("IMAP server")).toHaveValue("127.0.0.1");
  await expect(dialog.getByLabel("Port")).toHaveValue("1143");
  // Bridge on another port (here the e2e fake IMAP server).
  await dialog.getByLabel("Port").fill(String(IMAP_PORT));
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();
  await expect(page.getByTestId("connection")).toContainText("Proton Mail · Connected");
});

test("a member syncs an address book of a CardDAV account both ways", async ({ browser }) => {
  // Bea's household on the same server plays the CardDAV account.
  const bea = (await household()).owner;
  const secret = (await api("POST", "/api/contacts/app-passwords", bea.token, { name: "Kellers" }))
    .json.secret;
  const beaBooks = (await api("GET", "/api/contact-books", bea.token)).json;
  const beaBook = beaBooks.find((b: { is_default: boolean }) => b.is_default).id;
  await api("POST", "/api/contacts", bea.token, { name: "Ana Remote", address_book_id: beaBook });
  const beaNames = async () =>
    (await api("GET", `/api/contacts?address_book_id=${beaBook}`, bea.token)).json
      .map((c: { name: string }) => c.name)
      .sort();

  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/settings/connections");
  await page.getByRole("button", { name: "Connect an account" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /^Other server/ }).click();
  for (const s of [/^Mail/, /^Calendars/]) {
    const box = dialog.getByRole("checkbox", { name: s });
    if (await box.isChecked()) await box.click();
  }
  await expect(dialog.getByRole("checkbox", { name: /^Contacts/ })).toBeChecked();
  await dialog.getByLabel("Email address or login").fill(bea.email);
  await dialog.getByLabel("Password", { exact: true }).fill(secret);
  await dialog.getByLabel("CardDAV address").fill(`${API_URL}/dav/`);
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();

  // Then its address books, one by one.
  const picker = page.getByRole("dialog", { name: "Add address books" });
  await expect(picker.getByTestId("remote-book").first()).toBeVisible();
  const row = picker.getByTestId("remote-book").filter({ hasText: /./ }).first();
  await row.getByRole("button", { name: /^Add:/ }).click();
  await expect(page.getByText(/is in Contacts$/)).toBeVisible();
  await expect(row).toContainText("Added");
  await picker.getByRole("button", { name: "Done" }).click();

  const books = (await api("GET", "/api/contact-books", owner.token)).json;
  const synced = books.find((b: { source: string }) => b.source === "carddav");
  expect(synced, JSON.stringify(books)).toBeTruthy();
  const mine = (await api("GET", `/api/contacts?address_book_id=${synced.id}`, owner.token)).json;
  expect(mine.map((c: { name: string }) => c.name)).toEqual(["Ana Remote"]);

  // An edit in Homy reaches the account when the member checks it, from the context menu.
  await api("PATCH", `/api/contacts/${mine[0].id}`, owner.token, { name: "Ana Edited" });
  const account = page.getByTestId("connection");
  await expect(account).toContainText("Contacts");
  await account.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Check now" }).click();
  await expect.poll(beaNames).toEqual(["Ana Edited"]);

  // The address books stay one gesture away.
  await account.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Address books" }).click();
  await expect(page.getByRole("dialog", { name: "Add address books" })).toContainText("Added");
});

test("the page says when it's loading or can't reach the server, and tries again", async ({
  browser,
}) => {
  const { members } = await household([{ name: "Noé Keller" }]);
  const page = await signedIn(browser, members[0]);
  // The server is slow, then fails: a placeholder, then the error with a way to try again.
  let release: () => void = () => {};
  const answered = new Promise<void>((r) => {
    release = r;
  });
  await page.route("**/api/connections/providers", async (route) => {
    await answered;
    await route.fulfill({
      status: 500,
      contentType: "application/json",
      body: JSON.stringify({ error: { code: "internal", message: "the server stopped" } }),
    });
  });
  await page.goto("/settings/connections");
  await expect(page.locator('[aria-busy="true"]')).toBeVisible();
  await expect(page.getByRole("button", { name: "Connect an account" })).toHaveCount(0);
  release();
  const error = page.getByTestId("connections-error");
  await expect(error).toContainText("Couldn't load your connected accounts.");
  await expect(page.getByText("No account connected yet.")).toHaveCount(0);

  await page.unroute("**/api/connections/providers");
  await error.getByRole("button", { name: "Try again" }).click();
  await expect(error).toBeHidden();
  await expect(page.getByText("No account connected yet.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Connect an account" })).toBeVisible();
});

test("a guest can't connect accounts", async ({ browser }) => {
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
  const guest = {
    token: r.json.token,
    id: r.json.user.id,
    email: r.json.user.email,
    name: "Mamie",
  };
  expect((await api("GET", "/api/connections/providers", guest.token)).json).toEqual([]);
  const tried = await api("POST", "/api/connections", guest.token, {
    provider: "other",
    account: "rose@mail.test",
    password: "app-pass",
    services: ["mail"],
    servers: { imap: { host: "127.0.0.1", port: IMAP_PORT, tls: false } },
  });
  expect(tried.status).toBe(403);

  const page = await signedIn(browser, guest);
  await page.goto("/settings/preferences");
  await expect(page.getByRole("link", { name: "Preferences" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Connected accounts" })).toHaveCount(0);
  await page.goto("/settings/connections");
  await expect(page).toHaveURL(/\/settings\/preferences$/);
});
