import {
  addFiles,
  api,
  household,
  type Member,
  png,
  showDetails,
  signedIn,
  spaceSelector,
  switchSpace,
  toggleSpace,
  upload,
} from "./helpers";
import { expect, test } from "./test";

/** A shared space with everyone given, made by `by`. */
async function space(by: Member, name: string, others: { user_id: string; role?: string }[]) {
  const r = await api("POST", "/api/spaces", by.token, {
    name,
    icon: "home",
    members: others,
  });
  expect(r.status).toBe(201);
  return r.json as { id: string };
}

const badge = (icon: string) => `[data-space-badge="${icon}"]`;

const mark = (icon: string) => `[data-space-icon="${icon}"]`;

const photo = (name: string, rgb: [number, number, number]) => ({
  name,
  type: "image/png",
  bytes: png(64, 48, rgb),
});

test("a space's icon is chosen by its editors and seen by everyone", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  const parents = await space(mom, "Parents", [
    { user_id: dad.id },
    { user_id: lea.id, role: "read" },
  ]);
  await api("POST", "/api/shopping/lists", mom.token, { name: "Gifts", space: parents.id });

  // Dad changes it with the keyboard alone.
  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/settings/spaces");
  await dadPage.getByRole("button", { name: "Change the icon of Parents" }).focus();
  await dadPage.keyboard.press("Enter");
  const dialog = dadPage.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Home" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await dialog.getByRole("button", { name: "Gift" }).focus();
  await dadPage.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Save" }).focus();
  await dadPage.keyboard.press("Enter");
  await expect(dadPage.getByText("Icon changed")).toBeVisible();
  // His own space has no icon, and Family's is not his to change.
  await expect(dadPage.getByRole("button", { name: "Change the icon of Mine" })).toHaveCount(0);
  await expect(dadPage.getByRole("button", { name: "Change the icon of Family" })).toHaveCount(0);

  // Léa only looks at the space: she sees the new look, in Settings and on its items.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/settings/spaces");
  await expect(leaPage.getByText(/You can only look at this space/)).toBeVisible();
  await expect(leaPage.getByRole("button", { name: "Change the icon of Parents" })).toHaveCount(0);
  await expect(leaPage.getByRole("main").locator(badge("gift"))).toBeVisible();
  await leaPage.goto("/shopping");
  await toggleSpace(leaPage, "Parents");
  await expect(leaPage.getByRole("main").locator(mark("gift")).first()).toBeVisible();

  // Mom, the owner, changes Family's from its context menu.
  const momPage = await signedIn(browser, mom);
  await momPage.goto("/settings/spaces");
  await momPage
    .getByRole("listitem")
    .filter({ hasText: "Everyone in the household" })
    .click({ button: "right" });
  await momPage.getByRole("menuitem", { name: "Change icon" }).click();
  await momPage.getByRole("dialog").getByRole("button", { name: "Home", exact: true }).click();
  await momPage.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(momPage.getByText("Icon changed")).toBeVisible();
  await expect(momPage.getByRole("main").locator(badge("home"))).toBeVisible();
});

test("a new space is made with the icon picked for it", async ({ browser }) => {
  const { owner } = await household([{ name: "Marc Keller" }]);
  const page = await signedIn(browser, owner);
  await page.goto("/settings/spaces");
  await page.getByRole("button", { name: "New space" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill("Holidays");
  // It starts on one no other space has.
  await expect(dialog.getByRole("button", { name: "Heart" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await dialog.getByRole("button", { name: "Trips" }).click();
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();
  await expect(page.getByRole("main").locator(badge("plane"))).toBeVisible();
});

test("a photo wears the icon of its space, unless it is mine", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const parents = await space(mom, "Parents", [{ user_id: members[0].id }]);
  for (const [name, rgb, where] of [
    ["family.png", [220, 140, 60], "family"],
    ["mine.png", [60, 140, 220], "mine"],
    ["parents.png", [60, 220, 140], parents.id],
  ] as const) {
    const r = await upload("/api/photos", mom.token, photo(name, [...rgb]), { space: where });
    expect(r.status).toBe(201);
  }
  const page = await signedIn(browser, mom);
  await page.goto("/photos");
  const tile = (name: RegExp) =>
    page.locator("button[data-arrow-item]").and(page.getByRole("button", { name }));
  await expect(tile(/Family · Everyone in the household/)).toBeVisible();
  await expect(tile(/Mine · Only you/)).toBeVisible();
  const shared = tile(/Parents · Shared with/);
  // One space at a time, a photo has no icon.
  await switchSpace(page, "Parents");
  await expect(tile(/Mine · Only you/)).toHaveCount(0);
  await expect(shared).toBeVisible();
  await expect(shared.locator("[data-space-icon]")).toHaveCount(0);
  await toggleSpace(page, "Mine");
  await toggleSpace(page, "Family");
  await expect(shared.locator(mark("home"))).toBeVisible();
  await expect(tile(/^.*Family · Everyone/).locator(mark("users"))).toBeVisible();
  // The space's name comes with hover or focus; mine has nothing.
  await expect(tile(/Mine · Only you/).locator("[data-space-icon]")).toHaveCount(0);
  await expect(shared.getByText("Parents", { exact: true })).toBeHidden();
  await shared.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(shared).toBeFocused();
  await expect(shared.getByText("Parents", { exact: true })).toBeVisible();

  // The tile's menu opens the card of the space.
  await shared.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Space: Parents" }).click();
  await expect(page.getByRole("dialog", { name: "Parents" })).toContainText("Marc Keller");
  await page.keyboard.press("Escape");

  // Full screen: it says Parents, never Private, and moves to any space from the mark.
  await shared.click();
  const box = page.getByRole("dialog");
  await expect(box.getByText("Private")).toHaveCount(0);
  await showDetails(page);
  await box.getByRole("button", { name: /^Parents · Shared with/ }).focus();
  await page.keyboard.press("Enter");
  const card = page.getByRole("dialog", { name: "Parents" });
  await card.getByRole("button", { name: "Move or share…" }).focus();
  await page.keyboard.press("Enter");
  const share = page.getByRole("dialog", { name: /Who can see/ });
  await share.getByRole("button", { name: /Only me/ }).click();
  await share.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Now visible to you")).toBeVisible();
  // Now it is mine: no icon, and it still can be shared, with the keyboard.
  await expect(box.getByRole("img", { name: /^Mine · Only you/ })).toBeAttached();
  await expect(box.locator("[data-space-icon]")).toHaveCount(0);
  await box.getByRole("button", { name: /shar/i }).focus();
  await page.keyboard.press("Enter");
  await expect(share).toBeVisible();
});

test("an upload says where it goes, and goes where it says", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const parents = await space(mom, "Parents", [{ user_id: members[0].id }]);
  const page = await signedIn(browser, mom);

  await page.goto("/photos");
  await addFiles(
    page,
    { name: "beach.png", mimeType: "image/png", buffer: Buffer.from(png(64, 48, [10, 90, 200])) },
    "Parents",
  );
  await expect(page.getByText("Added to Parents")).toBeVisible();
  await expect
    .poll(async () => (await api("GET", "/api/photos", mom.token)).json.items?.[0]?.space_id)
    .toBe(parents.id);

  await page.goto("/documents");
  await addFiles(
    page,
    { name: "Will.txt", mimeType: "text/plain", buffer: Buffer.from("our will") },
    "Parents",
  );
  await expect(page.getByRole("img", { name: /^Parents · Shared with/ })).toBeVisible();

  // Forms say it too, and follow the space picked.
  await page.goto("/shopping");
  await page.getByRole("button", { name: "New list" }).first().click();
  const form = page.getByRole("dialog");
  await expect(form.locator("[data-adding-to]")).toContainText("Adding to");
  await form.getByRole("button", { name: "Mine", exact: true }).click();
  await expect(form.locator("[data-adding-to]")).toContainText("Mine · Only you can see it.");
  await form.getByRole("button", { name: "Parents" }).click();
  await expect(form.locator("[data-adding-to]")).toContainText("Parents · Shared with");
});

test("every app marks its items with their space", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const parents = await space(mom, "Parents", [{ user_id: members[0].id }]);
  const post = async (path: string, body: object) => {
    const r = await api("POST", path, mom.token, body);
    expect(r.status, `${path}: ${JSON.stringify(r.json)}`).toBeLessThan(300);
    return r.json;
  };
  // One item of Parents and one of my own in each app.
  for (const [names, at] of [
    [["Wine", "Notary", "Magazine", "Joint", "Sailing", "Will", "Zoé Martin"], parents.id],
    [["Tools", "Dentist", "Gym", "Salary", "Bike", "Diploma", "Paul Favre"], "mine"],
  ] as const) {
    const [list, payee, subscription, account, goal, document, contact] = names;
    await post("/api/shopping/lists", { name: list, space: at });
    await post("/api/invoices", { payee, amount_minor: 5000, space: at });
    await post("/api/subscriptions", {
      name: subscription,
      amount_minor: 900,
      interval: "month",
      space: at,
    });
    await post("/api/accounts", { name: account, kind: "checking", space: at });
    await post("/api/money/goals", { name: goal, target_minor: 100000, space: at });
    await post("/api/contacts", { name: contact, space: at });
    await upload(
      "/api/documents",
      mom.token,
      { name: `${document}.txt`, type: "text/plain", bytes: `our ${document}` },
      { space: at },
    );
  }

  const page = await signedIn(browser, mom);
  const main = page.getByRole("main");
  const apps = [
    ["/shopping", "Wine", "Tools"],
    ["/invoices", "Notary", "Dentist"],
    ["/subscriptions", "Magazine", "Gym"],
    ["/money/accounts", "Joint", "Salary"],
    ["/money/goals", "Sailing", "Bike"],
    ["/documents", "Will", "Diploma"],
    ["/contacts", "Zoé Martin", "Paul Favre"],
  ] as const;
  for (const [path, theirs, mine] of apps) {
    await page.goto(path);
    // The mark is beside the title, in the same element (a tab holds both itself).
    const beside = (title: string) =>
      main
        .getByText(title, { exact: true })
        .last()
        .locator("xpath=self::button | self::*[not(self::button)]/..");
    await expect(beside(theirs), path).toBeVisible();
    await expect(beside(theirs).getByLabel(/^Parents/), path).toBeVisible();
    await expect(beside(theirs).locator(mark("home")), path).toBeVisible();
    await expect(beside(mine), path).toBeVisible();
    await expect(beside(mine).getByLabel(/^Mine · Only you/), path).toBeAttached();
    await expect(beside(mine).locator("[data-space-icon]"), path).toHaveCount(0);
  }

  // Files: a space's folder is its icon; mine is a plain folder.
  await page.goto("/files");
  await expect(main.locator(mark("users")).first()).toBeVisible();
  await expect(main.locator(mark("home")).first()).toBeAttached();

  // Parents alone: no app has an icon left, and a screen reader still hears the space.
  await switchSpace(page, "Parents");
  await expect(main.getByText("Parents", { exact: true }).first()).toBeVisible();
  await expect(main.locator("[data-space-icon]")).toHaveCount(0);
  for (const [path, theirs, mine] of apps) {
    await page.goto(path);
    await expect(main.getByText(theirs, { exact: true }).last(), path).toBeVisible();
    await expect(main.getByText(mine, { exact: true }), path).toHaveCount(0);
    await expect(main.getByLabel(/^Parents · Shared with/).first(), path).toBeAttached();
    await expect(main.locator("[data-space-icon]"), path).toHaveCount(0);
  }
});

test("the mark's card shows one space only, in every app @mobile", async ({
  browser,
  isMobile,
}) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const parents = await space(mom, "Parents", [{ user_id: members[0].id }]);
  await api("POST", "/api/shopping/lists", mom.token, { name: "Groceries", space: "family" });
  await api("POST", "/api/shopping/lists", mom.token, { name: "Wine", space: parents.id });
  const page = await signedIn(browser, mom);
  await page.goto("/shopping");
  await page.getByRole("button", { name: /^Wine/ }).click();
  await page.getByRole("button", { name: /^Parents · Shared with/ }).click();
  await page.getByRole("button", { name: "Show only this space" }).click();
  await expect(page.getByText("Groceries")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Wine" })).toBeVisible();
  await expect(spaceSelector(page)).toHaveCount(isMobile ? 0 : 1);
  // Alone it has no mark; another space is picked in the selector.
  await expect(page.getByRole("button", { name: /^Parents · Shared with/ })).toHaveCount(0);
  await expect(page.getByRole("main").locator("[data-space-icon]")).toHaveCount(0);
  if (isMobile) await page.getByRole("button", { name: "More" }).click();
  await switchSpace(page, "Family");
  if (isMobile) await page.keyboard.press("Escape");
  await expect(page.getByRole("heading", { name: "Groceries" })).toBeVisible();
});
