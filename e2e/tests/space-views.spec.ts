import {
  addFiles,
  api,
  household,
  type Member,
  signedIn,
  spaceSelector,
  switchSpace,
  toggleSpace,
} from "./helpers";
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

test("the selector names the selected spaces, and works with the keyboard alone", async ({
  browser,
}) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  await api("POST", "/api/shopping/lists", mom.token, { name: "Presents", space: "mine" });
  await api("POST", "/api/shopping/lists", mom.token, { name: "Groceries", space: "family" });
  const parents = (
    await api("POST", "/api/spaces", mom.token, {
      name: "Parents",
      members: [{ user_id: dad.id }],
    })
  ).json;
  for (const name of ["Wine", "Cinema"])
    await api("POST", "/api/shopping/lists", mom.token, { name, space: parents.id });

  // Dad was added to Parents: Mine and Family are what he sees until he selects it.
  const page = await signedIn(browser, dad);
  await page.goto("/shopping");
  const main = page.getByRole("main");
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family");
  await expect(spaceSelector(page)).toContainText("Mine");
  await expect(spaceSelector(page)).toContainText("Family");
  await expect(main.getByRole("heading", { name: "Groceries" })).toBeVisible();
  await expect(main.getByText("Wine")).toHaveCount(0);

  await spaceSelector(page).focus();
  await page.keyboard.press("Enter");
  const option = (name: RegExp) => page.getByRole("menuitemcheckbox", { name });
  await expect(page.getByRole("menuitemcheckbox")).toHaveCount(3);
  await expect(option(/^Mine/)).toBeFocused();
  await expect(option(/^Parents/)).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("ArrowDown");
  await expect(option(/^Family/)).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(option(/^Parents/)).toBeFocused();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(option(/^Parents/)).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await expect(spaceSelector(page)).toBeFocused();
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family, Parents");
  await expect(spaceSelector(page)).toContainText("Parents");
  const wine = main.getByRole("button", { name: /^Wine/ });
  await expect(wine.locator("[data-space-icon]")).toBeVisible();

  // A selection without any list says so.
  await toggleSpace(page, "Family");
  await toggleSpace(page, "Parents");
  await expect(main.getByText(/No shopping list in the spaces you show/)).toBeVisible();
  await toggleSpace(page, "Parents");

  // With one space left there is nothing to tell apart, and that space can't be taken out.
  await toggleSpace(page, "Mine");
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Parents");
  await expect(wine.getByRole("img", { name: /^Parents/ })).toBeAttached();
  await expect(main.locator("[data-space-icon]")).toHaveCount(0);
  await spaceSelector(page).click();
  await option(/^Parents/).click({ modifiers: ["ControlOrMeta"] });
  await expect(option(/^Parents/)).toHaveAttribute("aria-checked", "true");
  await page.getByRole("menuitem", { name: "Select all" }).click();
  await expect(option(/^Mine/)).toHaveAttribute("aria-checked", "true");
  await expect(page.getByRole("menuitem", { name: "Select all" })).toHaveCount(0);
});

test("a click switches space, and ⌘ or Ctrl adds or removes one", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  await api("POST", "/api/spaces", mom.token, {
    name: "Parents",
    members: [{ user_id: members[0].id }],
  });
  const page = await signedIn(browser, mom);
  await page.goto("/shopping");
  const menu = page.getByRole("menu");
  const option = (name: RegExp) => page.getByRole("menuitemcheckbox", { name });
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family, Parents");

  // The menu says how it works; a click leaves only that space, and closes it.
  await spaceSelector(page).click();
  await expect(menu).toHaveAccessibleDescription(
    /^Click a space to switch to it\. (⌘|Ctrl)\+click to add or remove one\.$/,
  );
  await option(/^Family/).click();
  await expect(menu).toHaveCount(0);
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Family");
  await switchSpace(page, /^Mine/);
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine");
  // Picking the space already shown changes nothing.
  await switchSpace(page, /^Mine/);
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine");

  // With the key held the menu stays open, to add and remove several; quicker than the server
  // saves them, none is lost.
  await page.route("**/api/spaces/view", async (route) => {
    if (route.request().method() === "PUT") await new Promise((r) => setTimeout(r, 400));
    await route.continue();
  });
  await spaceSelector(page).click();
  await option(/^Family/).click({ modifiers: ["ControlOrMeta"] });
  await option(/^Parents/).click({ modifiers: ["ControlOrMeta"] });
  await option(/^Mine/).click({ modifiers: ["ControlOrMeta"] });
  await expect(menu).toBeVisible();
  await expect(option(/^Mine/)).toHaveAttribute("aria-checked", "false");
  await expect(option(/^Family/)).toHaveAttribute("aria-checked", "true");
  await expect(option(/^Parents/)).toHaveAttribute("aria-checked", "true");
  await expect
    .poll(async () => (await api("GET", "/api/spaces/view", mom.token)).json.selected.length)
    .toBe(2);
  await expect(option(/^Parents/)).toHaveAttribute("aria-checked", "true");

  // Enter switches, like a click.
  await option(/^Parents/).focus();
  await page.keyboard.press("Enter");
  await expect(menu).toHaveCount(0);
  await expect(spaceSelector(page)).toBeFocused();
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Parents");
});

test("on a touch screen a tap switches space, and a long press adds or removes one @mobile", async ({
  browser,
}) => {
  const { owner: mom } = await household([{ name: "Marc Keller" }]);
  const page = await signedIn(browser, mom, {
    viewport: { width: 390, height: 844 },
    touch: true,
  });
  await page.goto("/");
  await page.getByRole("button", { name: "More" }).tap();
  const menu = page.getByRole("menu");
  const option = (name: RegExp) => page.getByRole("menuitemcheckbox", { name });

  await spaceSelector(page).tap();
  await expect(menu).toHaveAccessibleDescription(
    "Tap a space to switch to it. Press and hold to add or remove one.",
  );
  await option(/^Family/).tap();
  await expect(menu).toHaveCount(0);
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Family");

  // A real finger, held down: the menu stays open and lifting it doesn't switch.
  await spaceSelector(page).tap();
  const box = await option(/^Mine/).boundingBox();
  if (!box) throw new Error("Mine isn't in the menu");
  const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  const touch = await page.context().newCDPSession(page);
  await touch.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [at] });
  await expect(option(/^Mine/)).toHaveAttribute("aria-checked", "true");
  await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await expect(option(/^Family/)).toHaveAttribute("aria-checked", "true");
  await expect(menu).toBeVisible();

  // The next tap switches again.
  await option(/^Mine/).tap();
  await expect(menu).toHaveCount(0);
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine");
});

test("the budget adds up the selected spaces, and changes one at a time", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  await spend(mom, "family", "Joint", -300);

  // Mom creates "Parents" from the selector, Dad in it: it is selected at once.
  const page = await signedIn(browser, mom);
  await page.goto("/money/budget");
  await spaceSelector(page).click();
  await page.getByRole("menuitem", { name: "New space…" }).click();
  const dialog = page.getByRole("dialog", { name: "New space" });
  await dialog.getByLabel("Name").fill("Parents");
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family, Parents");

  // Its account spends 5; Mom plans 400 for groceries in it, then 100 in the Family's.
  const spaces = (await api("GET", "/api/spaces", mom.token)).json;
  const parents = spaces.find((s: { name?: string }) => s.name === "Parents");
  await spend(mom, parents.id, "Parents' account", -500);
  await page.reload();
  await page.getByRole("button", { name: "Groceries", exact: true }).click();
  const plan = page.getByRole("dialog", { name: "Groceries" });
  const amount = plan.getByLabel("Monthly amount (CHF)");
  const budgetOf = plan.getByRole("combobox", { name: "Budget of" });
  await expect(budgetOf).toHaveText("Mine");
  await budgetOf.click();
  await page.getByRole("option", { name: "Parents" }).click();
  await amount.fill("400");
  await plan.getByRole("button", { name: "Save" }).click();
  await expect(plan).toBeHidden();
  const row = page.getByRole("main").getByRole("button", { name: /^Groceries/ });
  await expect(row).toContainText("CHF 8.00 / CHF 400.00");
  await expect(row.locator("[data-space-icon]")).toHaveCount(2);

  // It opens on the space that plans it; another space has its own amount.
  await row.click();
  await expect(budgetOf).toHaveText("Parents");
  await expect(amount).toHaveValue("400.00");
  await budgetOf.click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(amount).not.toHaveValue("400.00");
  await amount.fill("100");
  await plan.getByRole("button", { name: "Save" }).click();
  await expect(plan).toBeHidden();
  await expect(row).toContainText("CHF 8.00 / CHF 500.00");

  // The selection is hers on every page and device; without Parents, only the Family's is left.
  await toggleSpace(page, "Parents");
  await expect(row).toContainText("CHF 3.00 / CHF 100.00");
  await page.goto("/money");
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family");
  await expect(page.getByText("Parents' account")).toHaveCount(0);

  // Dad sees the same Parents budget once he selects it.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  const dadRow = dadPage.getByRole("main").getByRole("button", { name: /^Groceries/ });
  await expect(dadRow).toContainText("CHF 3.00 / CHF 100.00");
  await toggleSpace(dadPage, "Parents");
  await expect(dadRow).toContainText("CHF 8.00 / CHF 500.00");

  // Léa doesn't know it exists.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/money/budget");
  await spaceSelector(leaPage).click();
  await expect(leaPage.getByRole("menuitemcheckbox", { name: "Family" })).toBeVisible();
  await expect(leaPage.getByRole("menuitemcheckbox", { name: "Parents" })).toHaveCount(0);
});

test("taking a space out takes it out of every app, and a reader only looks", async ({
  browser,
}) => {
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
  await expect(spaceSelector(page)).toHaveAccessibleName(/Parents/);

  // Mom unselects Parents in the sidebar: its account, its event and its Today card go.
  await toggleSpace(page, "Parents");
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family");
  await expect(page.getByText("Parents' savings")).toHaveCount(0);
  await expect(page.getByText("Joint").first()).toBeVisible();
  await page.goto("/calendar");
  await expect(page.getByText("Dinner for two")).toHaveCount(0);
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Calendar" }).first()).toBeVisible();
  await expect(page.getByText("Dinner for two")).toHaveCount(0);

  // "Select all" brings everything back.
  await page.goto("/calendar");
  await spaceSelector(page).click();
  await page.getByRole("menuitem", { name: "Select all" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByText("Dinner for two").filter({ visible: true }).first()).toBeVisible();

  // Dad only reads Parents: its budget says so.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/money/budget");
  await toggleSpace(dadPage, "Parents");
  await toggleSpace(dadPage, "Mine");
  await toggleSpace(dadPage, "Family");
  await expect(dadPage.getByText("You can only look at the budget of these spaces.")).toBeVisible();
});

test("taking Family out hides its calendars, events, address books and contacts", async ({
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

test("new items stay mine whatever is selected", async ({ browser }) => {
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
  await toggleSpace(page, "Family");
  await addFiles(page, {
    name: "notary.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("Notary appointment"),
  });
  await expect(page.getByText("Added to Mine")).toBeVisible();
  const docs = (await api("GET", "/api/documents", mom.token)).json;
  const list = Array.isArray(docs) ? docs : docs.items;
  expect(list.find((d: { title: string }) => d.title.startsWith("notary")).space_id).not.toBe(
    space.id,
  );
});

test("a child's selector lists only the spaces they see", async ({ browser }) => {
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
  await spaceSelector(page).click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Family" })).toBeVisible();
  await expect(page.getByRole("menuitemcheckbox", { name: "Mine" })).toBeVisible();
  await expect(page.getByRole("menuitemcheckbox")).toHaveCount(2);
});

test("on a phone the selector is in the More sheet @mobile", async ({ browser }) => {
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
  await expect(spaceSelector(page)).toHaveAccessibleName("Spaces shown: Mine, Family");
  // Saved on the server (the menu shows the change before the save ends).
  await expect
    .poll(async () => (await api("GET", "/api/spaces/view", mom.token)).json.selected.length)
    .toBe(2);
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
  await expect(page.getByRole("main").getByText("Parents")).toBeVisible();
});
