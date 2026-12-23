import { expect, type Locator, type Page, test } from "@playwright/test";
import { api, household, pngOf, signedIn, upload } from "./helpers";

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
  await longPress(page.getByRole("listitem").getByText("Eggs", { exact: true }));
  await menu(page).getByRole("menuitem", { name: "Remove" }).click();
  await expect(page.getByText("“Eggs” removed")).toBeVisible();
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

test("files: right click a photo to compress it or show it in Photos", async ({ browser }) => {
  const { owner } = await household();
  const r = await upload(
    "/api/photos",
    owner.token,
    { name: "garden.png", type: "image/png", bytes: gradient() },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const id = r.json.id as string;
  const now = new Date();
  const month = String(now.getUTCMonth() + 1).padStart(2, "0");

  const page = await signedIn(browser, owner);
  await page.goto(`/files?path=shared/Photos/${now.getUTCFullYear()}/${month}`);
  const row = page
    .getByTestId("files-list")
    .getByRole("listitem")
    .filter({ hasText: "garden.png" });
  await row.click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Compress" }).click();
  await page.getByRole("button", { name: "Compress and replace" }).click();
  await expect
    .poll(async () => (await api("GET", `/api/photos/${id}`, owner.token)).json.compressed, {
      timeout: 30_000,
    })
    .toBe(true);

  // Keyboard users get the same actions from the row's "…" button.
  await page.getByRole("button", { name: "Actions for garden.png" }).click();
  await page.getByRole("menuitem", { name: "Show in Photos" }).click();
  await expect(page).toHaveURL(/\/photos/);
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.getByRole("button", { name: "Download" })).toBeVisible();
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

test("inbox: right click to delete an item", async ({ browser }) => {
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
  await menu(page).getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByText("Inbox zero")).toBeVisible();
});
