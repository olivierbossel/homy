import { api, household, png, signedIn } from "./helpers";
import {
  addPhoto,
  analysed,
  BLUE,
  ORANGE,
  openPhotoSettings,
  openPhotos,
  useFaces,
} from "./photo-helpers";
import { expect, type Locator, type Page, test } from "./test";

const photoInput = 'input[type=file][accept*="image/jpeg"]';

async function choose(page: Page, sheet: Locator, label: string, option: string) {
  await sheet.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
  await expect(page.getByText("Your Photos preferences are saved")).toBeVisible();
}

test("my display choices stay: thumbnail size, grouping by year", async ({ browser }) => {
  const { owner } = await household();
  await addPhoto(owner, "a.png", ORANGE);
  await addPhoto(owner, "b.png", BLUE);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  const year = String(new Date().getFullYear());

  const sheet = await openPhotoSettings(page);
  await choose(page, sheet, "Thumbnail size", "Large");
  await choose(page, sheet, "Group by", "Year");
  await openPhotos(page);

  await expect(page.getByRole("heading", { level: 2, name: year })).toBeVisible();
  await page.reload();
  await expect(page.getByRole("heading", { level: 2, name: year })).toBeVisible();
  const again = await openPhotoSettings(page);
  await expect(again.getByRole("combobox", { name: "Thumbnail size" })).toHaveText("Large");
});

test("a slideshow goes through the photos, and pauses", async ({ browser }) => {
  const { owner } = await household();
  await addPhoto(owner, "a.png", ORANGE);
  await addPhoto(owner, "b.png", BLUE);
  const page = await signedIn(browser, owner);
  await openPhotos(page);

  const sheet = await openPhotoSettings(page);
  const seconds = sheet.getByRole("spinbutton", { name: "Each photo for" });
  await seconds.fill("2");
  await seconds.press("Enter");
  await expect(page.getByText("Your Photos preferences are saved")).toBeVisible();
  await openPhotos(page);

  await page.getByRole("button", { name: "Slideshow" }).click();
  const show = page.getByRole("dialog", { name: "Slideshow" });
  await expect(show.getByText("1 of 2")).toBeVisible();
  // It moves on by itself after two seconds.
  await expect(show.getByText("2 of 2")).toBeVisible({ timeout: 5_000 });
  await show.getByRole("button", { name: "Pause" }).click();
  await show.getByRole("button", { name: "Next" }).click();
  await expect(show.getByText("1 of 2")).toBeVisible();
  await page.waitForTimeout(2_500);
  await expect(show.getByText("1 of 2")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(show).toBeHidden();
});

test("my photos are mine unless I say otherwise", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const page = await signedIn(browser, ana);
  await openPhotos(page);
  await page.locator(photoInput).setInputFiles({
    name: "mine.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(320, 240)),
  });
  await expect(page.getByText("1 photo added")).toBeVisible();
  const r = await api("GET", "/api/photos", owner.token);
  expect(r.json.items.map((p: { filename: string }) => p.filename)).not.toContain("mine.png");
  const mine = await api("GET", "/api/photos", ana.token);
  expect(mine.json.items[0].filename).toBe("mine.png");

  const sheet = await openPhotoSettings(page);
  await expect(sheet.getByRole("combobox", { name: "Save my photos to" })).toHaveText(
    "Household default (My photos)",
  );
  await choose(page, sheet, "Save my photos to", "Family photos");
  await openPhotos(page);
  await page.locator(photoInput).setInputFiles({
    name: "ours.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(320, 240, BLUE)),
  });
  await expect(page.getByText("1 photo added")).toBeVisible();
  const seen = await api("GET", "/api/photos", owner.token);
  expect(seen.json.items.map((p: { filename: string }) => p.filename)).toEqual(["ours.png"]);

  // The household's own default says the same.
  const ownerPage = await signedIn(browser, owner);
  const shared = await openPhotoSettings(ownerPage, "Household");
  await expect(shared.getByRole("combobox", { name: "New photos go to" })).toHaveText(
    "The member's own space",
  );
});

test("a member says who they are, then keeps out of face recognition", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await useFaces(owner);
  await addPhoto(owner, "ana-1.png", ORANGE);
  await addPhoto(owner, "ana-2.png", ORANGE);
  await addPhoto(owner, "tom-1.png", BLUE);
  await addPhoto(owner, "tom-2.png", BLUE);
  await analysed(owner);
  const people = (await api("GET", "/api/photos/people", owner.token)).json;
  expect(people).toHaveLength(2);

  const page = await signedIn(browser, ana);
  await openPhotos(page);
  const sheet = await openPhotoSettings(page);
  await expect(
    sheet.getByRole("switch", { name: "Keep me out of face recognition" }),
  ).toBeDisabled();
  await sheet.getByRole("combobox", { name: "This is me" }).click();
  await page.getByRole("option", { name: "Someone, 2 photos" }).first().click();
  await expect(page.getByText("Your Photos preferences are saved")).toBeVisible();
  await sheet.getByRole("switch", { name: "Keep me out of face recognition" }).click();
  await expect(
    sheet.getByRole("switch", { name: "Keep me out of face recognition" }),
  ).toBeChecked();
  await expect(sheet.getByRole("combobox", { name: "This is me" })).toHaveText("You (kept out)");
  await openPhotos(page);

  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByRole("button", { name: "Add a name" })).toHaveCount(1);
  expect((await api("GET", "/api/photos/people", owner.token)).json).toHaveLength(1);
});
