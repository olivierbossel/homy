import { sideways, smallControls } from "./comfort";
import {
  albumPicker,
  api,
  household,
  type Member,
  pickAlbum,
  png,
  signedIn,
  upload,
} from "./helpers";
import { expect, type Page, test } from "./test";

const bar = (page: Page) => page.getByTestId("page-bar");
const list = (page: Page) => page.getByRole("listbox", { name: "Albums" });
const field = (page: Page) => page.getByRole("combobox", { name: "Search albums" });
const shows = (page: Page, name: string) =>
  expect(albumPicker(page)).toHaveAccessibleName(`Album: ${name}`);
const title = (page: Page) => page.getByRole("heading", { level: 1, name: "Photos" });

async function album(member: Member, name: string, parent_id?: string) {
  const r = await api("POST", "/api/albums", member.token, { name, space: "mine", parent_id });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json.id as string;
}

/** Twenty trips, and Naxos inside Grèce. */
async function trips(owner: Member) {
  for (let i = 1; i <= 20; i++) await album(owner, `Trip ${String(i).padStart(2, "0")}`);
  await album(owner, "Naxos", await album(owner, "Grèce"));
}

async function openPhotos(page: Page) {
  await page.goto("/photos");
  await expect(albumPicker(page)).toBeVisible();
}

/** Down a page long enough for the bar, whatever it holds. */
async function scrollDown(page: Page) {
  await page.addStyleTag({ content: "main { min-height: 400vh }" });
  await page.evaluate(() => window.scrollTo({ top: 900, behavior: "instant" }));
  await expect(bar(page)).toBeInViewport({ ratio: 1 });
}

test("a member finds an album by a few letters, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  await trips(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);

  await albumPicker(page).focus();
  await page.keyboard.press("Enter");
  await expect(field(page)).toBeFocused();
  await expect(list(page).getByRole("option")).toHaveCount(23);
  await page.keyboard.type("gre");
  await expect(list(page).getByRole("option")).toHaveCount(2);
  // An album inside another says which one.
  await expect(list(page).getByRole("option", { name: /^Naxos/ })).toContainText("Grèce");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await shows(page, "Naxos");
  await expect(albumPicker(page)).toBeFocused();

  // Esc changes nothing, and an unknown name says so.
  await page.keyboard.press("Enter");
  await expect(list(page).locator("[data-checked=true]")).toContainText("Naxos");
  await page.keyboard.type("zzz");
  await expect(page.getByText("No album with this name.")).toBeVisible();
  await page.keyboard.press("Escape");
  await shows(page, "Naxos");
  await pickAlbum(page, "All photos");
  await shows(page, "All photos");
});

test("the bar changes album from the middle of the page @mobile", async ({ browser }) => {
  const { owner } = await household();
  await trips(owner);
  const file = { name: "garden.png", type: "image/png", bytes: png(320, 240) };
  expect((await upload("/api/photos", owner.token, file)).status).toBe(201);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  await scrollDown(page);

  await bar(page)
    .getByRole("button", { name: /^Album: All photos/ })
    .click();
  await expect(list(page)).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
  await list(page)
    .getByRole("option", { name: /^Grèce/ })
    .click();
  await shows(page, "Grèce");
  await expect(title(page)).toBeInViewport();
  await expect(title(page)).toBeFocused();
  await expect(bar(page)).toHaveCount(0);

  await scrollDown(page);
  await expect(bar(page).getByRole("button", { name: /^Album: Grèce/ })).toBeVisible();
});

test("an album's menu is a right click away in the list", async ({ browser }) => {
  const { owner } = await household();
  await album(owner, "Trips");
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await albumPicker(page).click();
  await list(page)
    .getByRole("option", { name: /^Trips/ })
    .click({ button: "right" });
  await page.getByRole("menuitem", { name: "Edit album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edit album" });
  await expect(list(page)).toHaveCount(0);
  await expect(dialog.getByLabel("Album name")).toBeFocused();
  await dialog.getByLabel("Album name").fill("Journeys");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toHaveCount(0);

  // And a new one from its foot.
  await albumPicker(page).click();
  await expect(list(page).getByRole("option", { name: /^Journeys/ })).toBeVisible();
  await page.getByRole("button", { name: "New album" }).click();
  await page.getByLabel("Album name").fill("Winter");
  await page.getByRole("button", { name: "Create" }).click();
  await shows(page, "Winter");
});

test("the open album is in the address: back, reload and a bookmark lead to it", async ({
  browser,
}) => {
  const { owner } = await household();
  const greece = await album(owner, "Grèce");
  const naxos = await album(owner, "Naxos", greece);
  const page = await signedIn(browser, owner);
  await openPhotos(page);

  await pickAlbum(page, "Grèce");
  await expect(page).toHaveURL(new RegExp(`/photos/${greece}$`));
  await pickAlbum(page, "Naxos");
  await expect(page).toHaveURL(new RegExp(`/photos/${naxos}$`));
  await page.goBack();
  await shows(page, "Grèce");
  await page.goBack();
  await shows(page, "All photos");
  await page.goForward();
  await shows(page, "Grèce");
  await page.reload();
  await shows(page, "Grèce");

  // From another page, back to the album.
  await page.getByRole("link", { name: "Calendar" }).first().click();
  await expect(page).toHaveURL(/calendar/);
  await page.goBack();
  await shows(page, "Grèce");

  // My settings open over the album, and leave it there.
  await page.goto(`/photos?album=${naxos}&open=settings`);
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await shows(page, "Naxos");
  await expect(page).toHaveURL(new RegExp(`/photos/${naxos}$`));

  // An older link moves to the album's address.
  await page.goto(`/photos?album=${greece}`);
  await shows(page, "Grèce");
  await expect(page).toHaveURL(new RegExp(`/photos/${greece}$`));

  // A deleted album leads to all photos, and says so.
  expect((await api("DELETE", `/api/albums/${naxos}`, owner.token)).status).toBeLessThan(300);
  await page.goto(`/photos/${naxos}`);
  await expect(page.getByText("This album isn't there any more", { exact: false })).toBeVisible();
  await shows(page, "All photos");
  await expect(page).toHaveURL(/\/photos$/);
});

test("no picker before the first album", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByText("No photos yet")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Album: / })).toHaveCount(0);
});

test("the picker is beside the title, level with the page's actions", async ({ browser }) => {
  const { owner } = await household();
  await album(owner, "Trips");
  const page = await signedIn(browser, owner, { viewport: { width: 1280, height: 800 } });
  await openPhotos(page);
  await pickAlbum(page, "Trips");
  await shows(page, "Trips");
  const [name, picker, add] = await Promise.all(
    [title(page), albumPicker(page), page.getByRole("button", { name: "Add photos" }).first()].map(
      (l) => l.boundingBox(),
    ),
  );
  if (!name || !picker || !add) throw new Error("not shown");
  expect(picker.x).toBeGreaterThan(name.x + name.width);
  expect(picker.x - (name.x + name.width)).toBeLessThan(80);
  expect(picker.y + picker.height / 2).toBeCloseTo(add.y + add.height / 2, 0);
});
