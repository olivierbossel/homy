import { api, household, type Member, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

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

/** The space lens under the household switcher. */
const lens = (page: Page) => page.getByRole("button", { name: /^Spaces:/ });
/** The focus chip of a scoped view (a budget, net worth). */
const focusChip = (page: Page) => page.getByRole("button", { name: /^Focus:/ });

/** Show or hide one space from the lens, then close it. */
async function toggleSpace(page: Page, name: string) {
  await lens(page).click();
  await page.getByRole("menuitemcheckbox", { name }).click();
  await page.keyboard.press("Escape");
}

/** Make `name` the focus space, from the chip of a scoped view or from the lens. */
async function focusOn(page: Page, name: string, from = focusChip(page)) {
  await from.click();
  await page.getByRole("menuitem", { name: /^Focus/ }).click();
  await page.getByRole("menuitemradio", { name }).click();
}

test("the parents keep a budget of their own, hidden from Léa", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  await spend(mom, "family", "Joint", -300);

  // Mom creates "Parents" from the budget's focus chip, Dad in it, and focuses on it.
  const page = await signedIn(browser, mom);
  await page.goto("/money/budget");
  await expect(focusChip(page)).toHaveText(/Family/);
  await focusChip(page).click();
  await page.getByRole("menuitem", { name: "New space…" }).click();
  const dialog = page.getByRole("dialog", { name: "New space" });
  await dialog.getByLabel("Name").fill("Parents");
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();

  // Its account spends 5; Mom plans 400 for groceries in it.
  const spaces = (await api("GET", "/api/spaces", mom.token)).json;
  const parents = spaces.find((s: { name?: string }) => s.name === "Parents");
  await spend(mom, parents.id, "Parents' account", -500);
  await page.reload();
  await focusOn(page, "Parents");
  await expect(focusChip(page)).toHaveText(/Parents/);
  await page.getByRole("button", { name: "Groceries", exact: true }).click();
  const plan = page.getByRole("dialog", { name: "Groceries" });
  await plan.getByLabel("Monthly amount (CHF)").fill("400");
  await plan.getByRole("button", { name: "Save" }).click();
  await expect(plan).toBeHidden();
  const row = page.getByRole("button", { name: /^Groceries/ });
  await expect(row).toContainText("CHF 5.00 / CHF 400.00");

  // The focus is the member's, on every page and device: the overview follows it too.
  await page.goto("/money");
  await expect(focusChip(page)).toHaveText(/Parents/);

  // The Family budget is another one: only the Joint account, nothing planned.
  await page.goto("/money/budget");
  await focusOn(page, "Family");
  await expect(page.getByText("CHF 3.00").first()).toBeVisible();
  await expect(page.getByText("CHF 400.00")).toHaveCount(0);

  // Dad sees the same Parents budget.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  await focusOn(dadPage, "Parents");
  await expect(dadPage.getByRole("button", { name: /^Groceries/ })).toContainText(
    "CHF 5.00 / CHF 400.00",
  );

  // Léa doesn't know it exists.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/money/budget");
  await lens(leaPage).click();
  await expect(leaPage.getByRole("menuitemcheckbox", { name: "Family" })).toBeVisible();
  await expect(leaPage.getByRole("menuitemcheckbox", { name: "Parents" })).toHaveCount(0);
});

test("hiding a space takes it out of every app, and a reader only looks", async ({ browser }) => {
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
  const now = new Date();
  const noon = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12);
  const event = await api("POST", "/api/events", mom.token, {
    title: "Dinner for two",
    starts_at: noon.toISOString(),
    ends_at: new Date(noon.getTime() + 2 * 3600_000).toISOString(),
    tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
    space: space.id,
  });
  expect(event.status, JSON.stringify(event.json)).toBe(201);

  // Accounts are a merged list: both, each with its space.
  const page = await signedIn(browser, mom);
  await page.goto("/money/accounts");
  await expect(page.getByText("Joint").first()).toBeVisible();
  await expect(page.getByText("Parents' savings").first()).toBeVisible();
  await expect(lens(page)).toHaveText(/All spaces/);

  // Mom hides Parents in the sidebar: its account, its event and its Today card go.
  await toggleSpace(page, "Parents");
  await expect(lens(page)).toHaveText(/2 spaces/);
  await expect(page.getByText("Parents' savings")).toHaveCount(0);
  await expect(page.getByText("Joint").first()).toBeVisible();
  await expect(page.getByText("1 space hidden")).toBeVisible();
  await page.goto("/calendar");
  await expect(page.getByText("1 space hidden")).toBeVisible();
  await expect(page.getByText("Dinner for two")).toHaveCount(0);
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Calendar" }).first()).toBeVisible();
  await expect(page.getByText("Dinner for two")).toHaveCount(0);

  // "Show all" brings everything back.
  await page.goto("/calendar");
  await page.getByRole("button", { name: "Show all spaces" }).click();
  await expect(page.getByText("Dinner for two").filter({ visible: true }).first()).toBeVisible();
  await expect(lens(page)).toHaveText(/All spaces/);

  // Dad only reads Parents: its budget says so.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  await focusOn(dadPage, "Parents");
  await expect(dadPage.getByText("You can only look at this space’s budget.")).toBeVisible();
});

test("hiding Family hides its calendars, events, address books and contacts", async ({
  browser,
}) => {
  const { owner: mom } = await household([{ name: "Marc Keller" }]);
  const now = new Date();
  const noon = (day: number) => new Date(now.getFullYear(), now.getMonth(), day, 12);
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
  for (const [title, space, day] of [
    ["School play", "family", 15],
    ["Dentist", "mine", 16],
  ] as const) {
    const r = await api("POST", "/api/events", mom.token, {
      title,
      starts_at: noon(day).toISOString(),
      ends_at: new Date(noon(day).getTime() + 3600_000).toISOString(),
      tz,
      space,
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  const contact = await api("POST", "/api/contacts", mom.token, {
    name: "Plumber Rossi",
    space: "family",
  });
  expect(contact.status, JSON.stringify(contact.json)).toBe(201);
  const calendarRow = (page: Page, name: string) =>
    page.getByTestId("calendar-row").filter({ hasText: new RegExp(`^${name}`) });
  // The month grid's day cells, by their full date ("Tuesday, December 15, 2026").
  const day = (page: Page, n: number) =>
    page.getByRole("button", { name: noon(n).toLocaleDateString("en", { dateStyle: "full" }) });
  const bookRow = (page: Page, name: string) =>
    page.getByTestId("book-row").filter({ hasText: new RegExp(`^${name}`) });

  const page = await signedIn(browser, mom);
  await page.goto("/calendar");
  await expect(calendarRow(page, "Family")).toBeVisible();
  await expect(day(page, 15)).toContainText("School play");

  await toggleSpace(page, "Family");
  await expect(calendarRow(page, "Family")).toHaveCount(0);
  await expect(day(page, 15)).not.toContainText("School play");
  await expect(day(page, 16)).toContainText("Dentist");

  await page.goto("/contacts");
  await expect(bookRow(page, "Family")).toHaveCount(0);
  await expect(page.getByText("Plumber Rossi")).toHaveCount(0);

  // Showing every space brings them back.
  await toggleSpace(page, "Family");
  await expect(page.getByText("Plumber Rossi").first()).toBeVisible();
  await page.goto("/calendar");
  await expect(calendarRow(page, "Family")).toBeVisible();
});

test("new items go to the focus space", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  const space = (
    await api("POST", "/api/spaces", mom.token, {
      name: "Parents",
      members: [{ user_id: dad.id }],
    })
  ).json;

  const page = await signedIn(browser, mom);
  await page.goto("/documents");
  await focusOn(page, "Parents", lens(page));
  await page.locator('input[type="file"]:not([capture])').setInputFiles({
    name: "notary.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("Notary appointment"),
  });
  await expect(page.getByText("Added to Parents")).toBeVisible();
  const docs = (await api("GET", "/api/documents", mom.token)).json;
  const list = Array.isArray(docs) ? docs : docs.items;
  expect(list.find((d: { title: string }) => d.title.startsWith("notary")).space_id).toBe(space.id);
});

test("a child's lens lists only the spaces they see", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léo Keller", child: true },
  ]);
  const [dad, leo] = members;
  await api("POST", "/api/spaces", mom.token, {
    name: "Parents",
    members: [{ user_id: dad.id }],
  });
  const page = await signedIn(browser, leo);
  await page.goto("/");
  await lens(page).click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Family" })).toBeVisible();
  await expect(page.getByRole("menuitemcheckbox", { name: "Mine" })).toBeVisible();
  await expect(page.getByRole("menuitemcheckbox")).toHaveCount(2);
});

test("on a phone the lens is in the More sheet @mobile", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  await api("POST", "/api/spaces", mom.token, {
    name: "Parents",
    members: [{ user_id: dad.id }],
  });
  const page = await signedIn(browser, mom, { viewport: { width: 390, height: 844 } });
  await page.goto("/");
  await page.getByRole("button", { name: "More" }).click();
  await toggleSpace(page, "Parents");
  await expect(lens(page)).toHaveText(/2 spaces/);
  // Saved on the server (the menu shows the change before the save ends).
  await expect
    .poll(async () => (await api("GET", "/api/spaces/view", mom.token)).json.hidden.length)
    .toBe(1);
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
