import {
  addFiles,
  api,
  household,
  type Member,
  png,
  signedIn,
  spaceSelector,
  toggleSpace,
  upload,
} from "./helpers";
import { expect, test } from "./test";

/** A shared space with everyone given, made by `by`. */
async function space(by: Member, name: string, others: { user_id: string; role?: string }[]) {
  const r = await api("POST", "/api/spaces", by.token, {
    name,
    color: "green",
    icon: "home",
    members: others,
  });
  expect(r.status).toBe(201);
  return r.json as { id: string };
}

const badge = (color: string, icon: string) => `[data-space-badge="${color} ${icon}"]`;

const dot = (color: string) => `[data-space-dot="${color}"]`;

const photo = (name: string, rgb: [number, number, number]) => ({
  name,
  type: "image/png",
  bytes: png(64, 48, rgb),
});

test("a space's color and icon are chosen by its editors and seen by everyone", async ({
  browser,
}) => {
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
  await dadPage.getByRole("button", { name: "Change the color and icon of Parents" }).focus();
  await dadPage.keyboard.press("Enter");
  const dialog = dadPage.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Green" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await dialog.getByRole("button", { name: "Pink" }).focus();
  await dadPage.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Gift" }).focus();
  await dadPage.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Save" }).focus();
  await dadPage.keyboard.press("Enter");
  await expect(dadPage.getByText("Color and icon changed")).toBeVisible();
  // His own space is his to change; Family is not.
  await expect(
    dadPage.getByRole("button", { name: "Change the color and icon of Mine" }),
  ).toBeVisible();
  await expect(
    dadPage.getByRole("button", { name: "Change the color and icon of Family" }),
  ).toHaveCount(0);

  // Léa only looks at the space: she sees the new look, in Settings and on its items.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/settings/spaces");
  await expect(leaPage.getByText(/You can only look at this space/)).toBeVisible();
  await expect(
    leaPage.getByRole("button", { name: "Change the color and icon of Parents" }),
  ).toHaveCount(0);
  await expect(leaPage.getByRole("main").locator(badge("pink", "gift"))).toBeVisible();
  await leaPage.goto("/shopping");
  await toggleSpace(leaPage, "Parents");
  await expect(leaPage.getByRole("main").locator(dot("pink")).first()).toBeVisible();

  // Mom, the owner, changes Family's from its context menu.
  const momPage = await signedIn(browser, mom);
  await momPage.goto("/settings/spaces");
  await momPage
    .getByRole("listitem")
    .filter({ hasText: "Everyone in the household" })
    .click({ button: "right" });
  await momPage.getByRole("menuitem", { name: "Change color and icon" }).click();
  await momPage.getByRole("dialog").getByRole("button", { name: "Home", exact: true }).click();
  await momPage.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(momPage.getByText("Color and icon changed")).toBeVisible();
  await expect(momPage.getByRole("main").locator(badge("blue", "home"))).toBeVisible();
});

test("a new space is made with the look picked for it", async ({ browser }) => {
  const { owner } = await household([{ name: "Marc Keller" }]);
  const page = await signedIn(browser, owner);
  await page.goto("/settings/spaces");
  await page.getByRole("button", { name: "New space" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill("Holidays");
  await dialog.getByRole("button", { name: "Amber" }).click();
  await dialog.getByRole("button", { name: "Trips" }).click();
  await dialog.getByLabel("Marc Keller").check();
  await dialog.getByRole("button", { name: "New space" }).click();
  await expect(page.getByText("Space created")).toBeVisible();
  await expect(page.getByRole("main").locator(badge("amber", "plane"))).toBeVisible();
});

test("a photo wears the dot of its space", async ({ browser }) => {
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
  await expect(shared.locator(dot("green"))).toBeVisible();
  await expect(tile(/^.*Family · Everyone/).locator(dot("blue"))).toBeVisible();
  // Mine too, and its name comes with hover or focus.
  const mine = tile(/Mine · Only you/);
  await expect(mine.locator("[data-space-dot]")).toBeVisible();
  await expect(mine.getByText("Mine", { exact: true })).toBeHidden();
  await mine.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(mine).toBeFocused();
  await expect(mine.getByText("Mine", { exact: true })).toBeVisible();

  // The tile's menu opens the card of the space.
  await shared.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Space: Parents" }).click();
  await expect(page.getByRole("dialog", { name: "Parents" })).toContainText("Marc Keller");
  await page.keyboard.press("Escape");

  // Full screen: it says Parents, never Private, and moves to any space from the mark.
  await shared.click();
  const box = page.getByRole("dialog");
  await expect(box.getByText("Private")).toHaveCount(0);
  await box.getByRole("button", { name: /^Parents · Shared with/ }).focus();
  await page.keyboard.press("Enter");
  const card = page.getByRole("dialog", { name: "Parents" });
  await card.getByRole("button", { name: "Move or share…" }).focus();
  await page.keyboard.press("Enter");
  const share = page.getByRole("dialog", { name: /Who can see/ });
  await share.getByRole("button", { name: /Only me/ }).click();
  await share.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Now visible to you")).toBeVisible();
  await expect(box.getByRole("button", { name: /^Mine · Only you/ })).toBeVisible();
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
  await post("/api/shopping/lists", { name: "Wine", space: parents.id });
  await post("/api/invoices", { payee: "Notary", amount_minor: 5000, space: parents.id });
  await post("/api/subscriptions", {
    name: "Magazine",
    amount_minor: 900,
    interval: "month",
    space: parents.id,
  });
  await post("/api/accounts", { name: "Joint", kind: "checking", space: parents.id });
  await post("/api/contacts", { name: "Zoé Martin", space: "family" });
  await post("/api/money/goals", { name: "Sailing", target_minor: 100000, space: parents.id });
  await upload(
    "/api/documents",
    mom.token,
    { name: "Will.txt", type: "text/plain", bytes: "our will" },
    { space: parents.id },
  );
  await upload("/api/inbox", mom.token, { name: "Slip.txt", type: "text/plain", bytes: "slip" });

  const page = await signedIn(browser, mom);
  const main = page.getByRole("main");
  for (const [path, item, name] of [
    ["/shopping", "Wine", /^Parents/],
    ["/invoices", "Notary", /^Parents/],
    ["/subscriptions", "Magazine", /^Parents/],
    ["/money/accounts", "Joint", /^Parents/],
    ["/money/goals", "Sailing", /^Parents/],
    ["/documents", "Will", /^Parents/],
    ["/inbox", "Slip", /^Mine/],
  ] as const) {
    await page.goto(path);
    await expect(main.getByText(item).first(), path).toBeVisible();
    await expect(
      main.locator("[data-space-mark]").and(page.getByLabel(name)).first(),
      path,
    ).toBeVisible();
  }

  // Contacts and events show their book's or calendar's color instead; the space is still read out.
  await page.goto("/contacts");
  await expect(main.getByRole("button", { name: /^Zoé Martin.*Family/ }).first()).toBeVisible();
  await expect(main.locator("[data-space-dot]")).toHaveCount(0);

  // Files: a space's folder wears its badge, and so does the path inside it.
  await page.goto("/files");
  await expect(main.locator(badge("blue", "users")).first()).toBeVisible();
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
  // And back to Mine and Family.
  await page.getByRole("button", { name: /^Parents · Shared with/ }).click();
  await page.getByRole("button", { name: "Show Mine and Family" }).click();
  await expect(page.getByRole("heading", { name: "Groceries" })).toBeVisible();
});
