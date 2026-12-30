import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { admin, api, household, pngOf, STORAGE_ROOTS, signedIn, upload } from "./helpers";
import { addPhoto, analysed, BLUE, ORANGE, openPhotos, useFaces } from "./photo-helpers";
import { expect, type Locator, type Page, test } from "./test";

/** The menu a right click or a long press opened. */
const menu = (page: Page) => page.getByRole("menu");

/** Hold a finger on an item, as a touch screen does, until its menu opens. */
async function longPress(target: Locator) {
  const box = await target.boundingBox();
  if (!box) throw new Error("nothing to press");
  const at = {
    bubbles: true,
    pointerType: "touch",
    isPrimary: true,
    button: 0,
    clientX: box.x + box.width / 2,
    clientY: box.y + box.height / 2,
  };
  await target.dispatchEvent("pointerdown", at);
  await target.page().waitForTimeout(900);
  await target.dispatchEvent("pointerup", at);
}

/** A gradient PNG: compresses well, so a JPEG of it is smaller. */
const gradient = () => pngOf(900, 600, (x, y) => [Math.round(x * 255), Math.round(y * 255), 128]);

async function addItems(page: Page, text: string) {
  await page.getByRole("textbox", { name: "Add" }).fill(text);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("textbox", { name: "Add" })).toHaveValue("");
}

test("shopping items: right click to tick, move to an aisle and remove", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await addItems(page, "milk, bread");
  const milk = page.getByRole("listitem").filter({ hasText: "milk" });

  await milk.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Put in the basket" }).click();
  await expect(page.getByRole("heading", { name: /In the basket/ })).toBeVisible();

  const bread = page.getByRole("listitem").filter({ hasText: "bread" });
  await bread.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Aisle" }).hover();
  await page.getByRole("menuitem", { name: "Frozen" }).click();
  await expect(page.getByRole("heading", { name: "Frozen" })).toBeVisible();

  await bread.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Remove" }).click();
  await expect(page.getByText("“Bread” removed")).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "bread" })).toHaveCount(0);

  // The same actions without a mouse: the "…" button.
  await page.getByRole("button", { name: "Actions for Milk" }).click();
  await page.getByRole("menuitem", { name: "Back on the list" }).click();
  await expect(page.getByRole("heading", { name: /In the basket/ })).toHaveCount(0);
});

test("a long press on a phone opens an item's menu @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await addItems(page, "eggs");
  const eggs = page.getByLabel("Eggs", { exact: true });
  await longPress(eggs);
  // The click that ends the long press doesn't also tick the item.
  await eggs.dispatchEvent("click");
  await expect(menu(page)).toBeVisible();
  await expect(eggs).toHaveAttribute("aria-pressed", "false");
  await menu(page).getByRole("menuitem", { name: "Remove" }).click();
  await expect(page.getByText("“Eggs” removed")).toBeVisible();
});

test("a click right after a right-click menu closes still counts", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await addItems(page, "milk");
  const milk = page.getByLabel("Milk", { exact: true });
  await milk.click({ button: "right" });
  await expect(menu(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(menu(page)).toHaveCount(0);
  // At once, as a quick member does: not swallowed as the end of a long press.
  await milk.click();
  await expect(page.getByRole("heading", { name: /In the basket/ })).toBeVisible();
});

test("photos: right click to move, delete and compress one; members can't compress", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  const add = async (name: string) => {
    const r = await upload(
      "/api/photos",
      owner.token,
      { name, type: "image/png", bytes: gradient() },
      { space: "family" },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
    return r.json.id as string;
  };
  const keep = await add("keep.png");
  await add("drop.png");

  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  const thumbs = page.getByRole("button", { name: /^Added/ });
  await expect(thumbs).toHaveCount(2);

  // Delete one, after confirming.
  await thumbs.first().click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(thumbs).toHaveCount(1);

  // Compress the other, though the household stores originals.
  await thumbs.first().click({ button: "right" });
  await expect(menu(page).getByRole("menuitem", { name: "Make private" })).toBeVisible();
  await menu(page).getByRole("menuitem", { name: "Compress" }).click();
  const confirm = page.getByRole("dialog", { name: /Compress “keep\.png”\?/ });
  await expect(confirm).toContainText("can't be brought back");
  await confirm.getByRole("button", { name: "Compress and replace" }).click();
  await expect(page.getByText("Compressing in the background")).toBeVisible();
  await expect
    .poll(async () => (await api("GET", `/api/photos/${keep}`, owner.token)).json.compressed, {
      timeout: 30_000,
    })
    .toBe(true);

  // A member gets the photo's menu, without Compress.
  const theirs = await signedIn(browser, ana);
  await theirs.goto("/photos");
  await theirs
    .getByRole("button", { name: /^Added/ })
    .first()
    .click({ button: "right" });
  await expect(menu(theirs).getByRole("menuitem", { name: "Download" })).toBeVisible();
  await expect(menu(theirs).getByRole("menuitem", { name: "Compress" })).toHaveCount(0);
});

test("files: the same actions by right click and from the pane's menu", async ({ browser }) => {
  const { owner } = await household();
  const r = await upload(
    "/api/files/upload",
    owner.token,
    { name: "plan.txt", type: "text/plain", bytes: "the plan" },
    { path: "shared/Files", relative: "plan.txt" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  const pane = page.getByTestId("files-pane-1");
  const file = pane.getByRole("option", { name: /^plan\.txt/ });
  await file.click({ button: "right" });
  await expect(menu(page).getByRole("menuitem", { name: "Rename" })).toBeVisible();
  await expect(menu(page).getByRole("menuitem", { name: "Move to Trash" })).toBeVisible();
  await page.keyboard.press("Escape");

  // Keyboard users get the same actions from the pane's "…" button, for the selection.
  await expect(file).toHaveAttribute("aria-selected", "true");
  await page
    .getByRole("region", { name: "First pane" })
    .getByRole("button", { name: "1 selected" })
    .click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await page.getByRole("textbox", { name: "New name" }).fill("garden.txt");
  await page.keyboard.press("Enter");
  await expect(pane.getByRole("option", { name: /^garden\.txt/ })).toBeVisible();
});

test("contacts: right click to favourite and delete", async ({ browser }) => {
  const { owner } = await household();
  expect(
    (await api("POST", "/api/contacts", owner.token, { name: "Garage Moser", phones: ["+41 21"] }))
      .status,
  ).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  const garage = page.getByRole("listitem").filter({ hasText: "Garage Moser" });
  await garage.click({ button: "right" });
  await expect(menu(page).getByRole("menuitem", { name: "Call" })).toBeVisible();
  await menu(page).getByRole("menuitem", { name: "Favourite" }).click();
  await page.getByRole("button", { name: "Favourites" }).click();
  await expect(garage).toBeVisible();
  await garage.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(garage).toHaveCount(0);
});

test("chores: right click to mark one done", async ({ browser }) => {
  const { owner } = await household();
  expect(
    (await api("POST", "/api/chores", owner.token, { title: "Water plants", repeats: "daily" }))
      .status,
  ).toBeLessThan(300);
  const page = await signedIn(browser, owner);
  await page.goto("/chores");
  const chore = page.getByRole("listitem").filter({ hasText: "Water plants" });
  await chore.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Done" }).click();
  await expect(page.getByRole("button", { name: "Mark “Water plants” done" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("rewards: right click to count one more, and to remove it", async ({ browser }) => {
  const { owner } = await household();
  const made = await api("POST", "/api/rewards", owner.token, {
    kind: "challenge",
    title: "Read 5 books",
    target: 5,
    user_id: owner.id,
    reward: { prize: "A new bookshelf" },
  });
  expect(made.status, JSON.stringify(made.json)).toBeLessThan(300);
  const page = await signedIn(browser, owner);
  await page.goto("/rewards");
  const reward = page.getByRole("listitem").filter({ hasText: "Read 5 books" });
  await reward.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "One more" }).click();
  await expect(reward).toContainText("1 of 5");
  await reward.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Remove reward" }).click();
  await expect(reward).toHaveCount(0);
});

test("todo: right click a task to complete it, and a list to rename it", async ({ browser }) => {
  const { owner } = await household();
  const list = await api("POST", "/api/todo/lists", owner.token, { name: "Garden" });
  await api("POST", `/api/todo/lists/${list.json.id}/tasks`, owner.token, {
    tasks: [{ title: "Mow the lawn" }],
  });
  const page = await signedIn(browser, owner);
  await page.goto("/todo");
  await page.getByRole("listitem").filter({ hasText: "Mow the lawn" }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Complete" }).click();
  await expect(page.getByText("“Mow the lawn” completed")).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "Mow the lawn" })).toHaveCount(0);

  await page.getByRole("button", { name: /^Garden/ }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Rename list" }).click();
  await page.getByLabel("List name").fill("Balcony");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("button", { name: /^Balcony/ })).toBeVisible();
});

test("inbox: right click to reject an item", async ({ browser }) => {
  const { owner } = await household();
  await upload("/api/inbox", owner.token, {
    name: "flyer.png",
    type: "image/png",
    bytes: gradient(),
  });
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  const flyer = page.getByRole("listitem").filter({ hasText: "flyer.png" });
  await flyer.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Reject" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Reject" }).click();
  await expect(page.getByText("Inbox zero")).toBeVisible();
});

test("photos: right click a person to name and hide them", async ({ browser }) => {
  const { owner } = await household();
  await useFaces(owner);
  await addPhoto(owner, "lea-1.png", ORANGE);
  await addPhoto(owner, "lea-2.png", ORANGE);
  await addPhoto(owner, "tom-1.png", BLUE);
  await addPhoto(owner, "tom-2.png", BLUE);
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByRole("button", { name: "Someone, 2 photos" })).toHaveCount(2);
  await page.getByRole("button", { name: "Someone, 2 photos" }).first().click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Name this person" }).click();
  const dialog = page.getByRole("dialog", { name: "Name this person" });
  await dialog.getByLabel("Name").fill("Léa");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Named Léa")).toBeVisible();

  await page.getByRole("button", { name: "Léa, 2 photos" }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Hide from People" }).click();
  await expect(page.getByText("Hidden from People")).toBeVisible();
  await expect(page.getByRole("button", { name: "Léa, 2 photos" })).toHaveCount(0);
});

test("photos: right click a duplicate to keep only that one", async ({ browser }) => {
  const { owner } = await household();
  const scene = (x: number, y: number): [number, number, number] =>
    x < 0.5 ? [230, 200 - 100 * y, 120] : [40, 60 + 80 * y, 90];
  for (const [name, w, h] of [
    ["big.png", 240, 180],
    ["small.png", 120, 90],
  ] as const) {
    const r = await upload(
      "/api/photos",
      owner.token,
      { name, type: "image/png", bytes: pngOf(w, h, scene) },
      { space: "family" },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Duplicates" }).click();
  const copies = page.getByRole("listitem").getByRole("listitem");
  await expect(copies).toHaveCount(2);
  await copies.filter({ hasNotText: "Best" }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Keep only this one" }).click();
  await expect(page.getByText("1 duplicate deleted")).toBeVisible();
  const left = (await api("GET", "/api/photos", owner.token)).json.items.map(
    (p: { filename: string }) => p.filename,
  );
  expect(left).toEqual(["small.png"]);
});

test("settings: right click a member, a phone and a storage", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await api("POST", "/api/devices", owner.token, { name: "Nora's iPhone", platform: "ios" });
  await api("PATCH", `/api/instance/users/${owner.id}`, await admin(), { is_admin: true });
  const page = await signedIn(browser, owner);

  // Members: remove one.
  await page.goto("/household/members");
  await page.getByText(ana.email).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Remove" }).click();
  await expect(page.getByText(ana.email)).toHaveCount(0);
  // Nothing to do on yourself: no menu.
  await page
    .getByRole("listitem")
    .filter({ hasText: owner.email })
    .getByText(owner.email)
    .click({ button: "right" });
  await expect(menu(page)).toHaveCount(0);

  // Phones: forget one, after confirming.
  await page.goto("/settings/devices");
  await page.getByText("Nora's iPhone").click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Forget" }).click();
  await page
    .getByRole("dialog", { name: "Forget Nora's iPhone?" })
    .getByRole("button", { name: "Forget" })
    .click();
  await expect(page.getByText("Device forgotten")).toBeVisible();

  // Storage: test it, then remove it.
  const dir = join(STORAGE_ROOTS, `menu-${Date.now().toString(36)}`);
  mkdirSync(dir, { recursive: true });
  const r = await api("POST", "/api/storage/locations", owner.token, {
    name: "Attic disk",
    settings: { kind: "folder", path: dir },
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  await page.goto("/household/storage");
  await page.getByText("Attic disk", { exact: true }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Test now" }).click();
  await expect(page.getByTestId("storage-status")).toHaveText("Connected");
  await page.getByText("Attic disk", { exact: true }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Remove" }).click();
  await page
    .getByRole("dialog", { name: "Remove “Attic disk”?" })
    .getByRole("button", { name: "Remove" })
    .click();
  await expect(page.getByText("Attic disk", { exact: true })).toHaveCount(0);
});

test("photos: right click an event to make it an album", async ({ browser }) => {
  const { owner } = await household();
  for (const [i, rgb] of [ORANGE, BLUE, [90, 200, 90] as [number, number, number]].entries())
    await addPhoto(owner, `party-${i}.png`, rgb);
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Events" }).click();
  await page.getByRole("button", { name: /3 photos/ }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Make an album" }).click();
  await expect(page.getByText(/Album “.+” created/)).toBeVisible();
  await expect(page.getByText("3 photos", { exact: true })).toBeVisible();
  const albums = (await api("GET", "/api/albums", owner.token)).json;
  expect(albums).toHaveLength(1);
  expect(albums[0].photo_count).toBe(3);
});
