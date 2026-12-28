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
const heading = (page: Page, name: string) => page.getByRole("heading", { level: 1, name });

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
  await expect(heading(page, "Naxos")).toBeVisible();
  await expect(albumPicker(page)).toBeFocused();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: Naxos");

  // Esc changes nothing, and an unknown name says so.
  await page.keyboard.press("Enter");
  await expect(list(page).locator("[data-checked=true]")).toContainText("Naxos");
  await page.keyboard.type("zzz");
  await expect(page.getByText("No album with this name.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(heading(page, "Naxos")).toBeVisible();
  await pickAlbum(page, "All photos");
  await expect(heading(page, "Photos")).toBeVisible();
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
  await expect(heading(page, "Grèce")).toBeInViewport();
  await expect(heading(page, "Grèce")).toBeFocused();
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
  await expect(heading(page, "Winter")).toBeVisible();
});

test("no picker before the first album", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByText("No photos yet")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Album: / })).toHaveCount(0);
});
