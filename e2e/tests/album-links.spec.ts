import { execFileSync } from "node:child_process";
import { readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { sideways, smallControls, withoutPointer } from "./comfort";
import {
  albumPicker,
  api,
  household,
  type Member,
  pickAlbum,
  png,
  shareByLink,
  signedIn,
  toggleSpace,
  upload,
} from "./helpers";
import { BLUE, ORANGE } from "./photo-helpers";
import { type Browser, expect, type Page, test } from "./test";

async function album(member: Member, name: string, more: object = {}) {
  const r = await api("POST", "/api/albums", member.token, { name, space: "family", ...more });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json.id as string;
}

async function photoIn(member: Member, albumId: string, name: string, bytes = png(200, 150)) {
  const type = name.endsWith(".mp4") ? "video/mp4" : "image/png";
  const r = await upload("/api/photos", member.token, { name, type, bytes }, { space: "family" });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const add = await api("POST", `/api/albums/${albumId}/photos`, member.token, {
    photo_ids: [r.json.id],
  });
  expect(add.status, JSON.stringify(add.json)).toBeLessThan(300);
  return r.json.id as string;
}

async function link(member: Member, albumId: string, more: object = {}) {
  const r = await api("POST", "/api/files/shares", member.token, { album_id: albumId, ...more });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json as { id: string; token: string };
}

/** Someone with no account. */
const visitor = async (browser: Browser, more: object = {}) =>
  (await browser.newContext(more)).newPage();

const thumbs = (page: Page) => page.getByRole("button", { name: /^Taken / });
const shareWindow = (page: Page, name: string) =>
  page.getByRole("dialog", { name: `Share “${name}”` });

/** A 2-second test clip made with ffmpeg, or `null` without it. */
function clip(): Uint8Array<ArrayBuffer> | null {
  const out = join(tmpdir(), `homy-e2e-link-${Date.now().toString(36)}.mp4`);
  const source = "testsrc=size=320x240:rate=10:duration=2";
  try {
    execFileSync("ffmpeg", [
      ...["-v", "error", "-y", "-f", "lavfi", "-i", source],
      ...["-c:v", "libx264", "-pix_fmt", "yuv420p", out],
    ]);
    return new Uint8Array(readFileSync(out));
  } catch {
    return null;
  } finally {
    rmSync(out, { force: true });
  }
}

test("share an album with a password, with the keyboard, and browse it as a visitor", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  const wedding = await album(owner, "Wedding");
  const dinner = await album(owner, "Dinner", { parent_id: wedding });
  await photoIn(owner, wedding, "one.png", png(200, 150, ORANGE));
  await photoIn(owner, wedding, "two.png", png(200, 150, BLUE));
  await photoIn(owner, dinner, "three.png", png(200, 150, [90, 200, 90]));
  await photoIn(owner, await album(owner, "Secret"), "hidden.png", png(200, 150, [9, 9, 9]));

  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await pickAlbum(page, "Wedding");
  await page.locator("main").getByRole("button", { name: "Actions for Wedding" }).last().focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Share…" })).toBeVisible();
  await page.keyboard.type("Share");
  await expect(page.getByRole("menuitem", { name: "Share…" })).toBeFocused();
  await page.keyboard.press("Enter");
  // From one way of sharing to another, with the arrows.
  await expect(page.getByRole("tab", { name: "In Homy" })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("tab", { name: "In Homy" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("tab", { name: "By link" })).toBeFocused();
  await page.keyboard.press("Enter");
  const dialog = shareWindow(page, "Wedding");
  await expect(dialog.getByTestId("link-reach")).toContainText("It shows 3 photos.");
  await expect(dialog.getByTestId("link-reach")).toContainText("1 album inside it");
  await expect(dialog.getByRole("switch", { name: "Remove location" })).not.toBeChecked();
  await expect(dialog.getByRole("switch", { name: "Let visitors add photos" })).not.toBeChecked();
  await dialog.getByLabel("Password").focus();
  await page.keyboard.type("cake4all");
  await page.keyboard.press("Enter");
  await expect(dialog.getByTestId("share-links").getByText("Active")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  const { token } = (await api("GET", "/api/files/shares", owner.token)).json[0];

  const guest = await visitor(browser);
  await guest.goto(`/s/${token}`);
  await guest.getByLabel("Password").fill("wrong");
  await guest.getByRole("button", { name: "Open" }).click();
  await expect(guest.getByText("That's not the password.")).toBeVisible();
  await guest.getByLabel("Password").fill("cake4all");
  await guest.keyboard.press("Enter");
  await expect(guest.getByRole("heading", { level: 1, name: "Wedding" })).toBeVisible();
  await expect(thumbs(guest)).toHaveCount(2);
  await expect(guest.getByRole("button", { name: "Add photos" })).toHaveCount(0);
  expect(await smallControls(guest)).toEqual([]);
  expect(await withoutPointer(guest)).toEqual([]);

  // The viewer, with the keyboard: next, no further, close, and the focus on the photo.
  await thumbs(guest).first().focus();
  await guest.keyboard.press("Enter");
  const viewer = guest.getByRole("dialog");
  await expect(viewer.getByRole("button", { name: "Next photo" })).toBeVisible();
  await guest.keyboard.press("ArrowRight");
  await expect(viewer.getByRole("button", { name: "Next photo" })).toHaveCount(0);
  await expect(
    viewer.getByTestId("photo-frame").getByRole("img", { includeHidden: true }).last(),
  ).toBeVisible();
  await guest.keyboard.press("Escape");
  await expect(viewer).toHaveCount(0);
  await expect(thumbs(guest).nth(1)).toBeFocused();
  await guest.keyboard.press("Enter");
  const download = guest.waitForEvent("download");
  await viewer.getByRole("button", { name: "Download" }).click();
  expect((await download).suggestedFilename()).toMatch(/\.png$/);
  await viewer.getByRole("button", { name: "Close" }).click();
  await expect(viewer).toHaveCount(0);

  // Right click a photo.
  await thumbs(guest).first().click({ button: "right" });
  await expect(guest.getByRole("menuitem", { name: "Download" })).toBeVisible();
  await guest.keyboard.press("Escape");

  // A sub-album; Back stays in the link.
  await guest.getByRole("button", { name: /^Dinner/ }).click();
  await expect(guest.getByRole("heading", { level: 1, name: "Dinner" })).toBeVisible();
  await expect(thumbs(guest)).toHaveCount(1);
  await guest.goBack();
  await expect(guest.getByRole("heading", { level: 1, name: "Wedding" })).toBeVisible();
  const zip = guest.waitForEvent("download");
  await guest.getByRole("link", { name: "Download as ZIP" }).click();
  expect((await zip).suggestedFilename()).toBe("Wedding.zip");

  // Stopped from the Shared page, which leads back to the album.
  await page.goto("/shared");
  const row = page.getByTestId("shared-links").getByRole("listitem").first();
  await row.getByRole("button", { name: "More for Wedding" }).click();
  await page.getByRole("menuitem", { name: "Show in Photos" }).click();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: Wedding");
  await page.goto("/shared");
  await row.getByRole("button", { name: "Stop" }).click();
  await expect(row).toHaveCount(0);
  await guest.reload();
  await expect(guest.getByText("This link doesn't work")).toBeVisible();
});

test("a visitor adds a photo, a member accepts it, then closes the link to photos", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  const party = await album(owner, "Party");
  await photoIn(owner, party, "one.png");
  const { token } = await link(owner, party, { allow_uploads: true, password: "cake4all" });

  // On a phone.
  const guest = await visitor(browser, { viewport: { width: 390, height: 844 }, hasTouch: true });
  await guest.goto(`/s/${token}`);
  await guest.getByLabel("Password").fill("cake4all");
  await guest.getByRole("button", { name: "Open" }).click();
  await expect(thumbs(guest)).toHaveCount(1);
  expect(await sideways(guest)).toBe(0);
  expect(await smallControls(guest)).toEqual([]);
  await guest.getByRole("button", { name: "Add photos" }).click();
  const add = guest.getByRole("dialog", { name: "Add photos to “Party”" });
  await add.getByLabel("Your name (optional)").fill("Marc");
  await add.locator('input[type="file"]').setInputFiles([
    { name: "a.png", mimeType: "image/png", buffer: Buffer.from(png(120, 90, BLUE)) },
    { name: "b.png", mimeType: "image/png", buffer: Buffer.from(png(120, 90, ORANGE)) },
    { name: "broken.png", mimeType: "image/png", buffer: Buffer.from("not a picture") },
  ]);
  expect(await smallControls(guest)).toEqual([]);
  await add.getByRole("button", { name: "Send 3 files" }).click();
  await expect(add.getByText("2 files sent.")).toBeVisible();
  await expect(add.getByText("1 file couldn't be sent:")).toBeVisible();
  await expect(add.getByText(/^broken\.png:/)).toBeVisible();
  await add.getByRole("button", { name: "Done" }).click();
  // Not in the album yet.
  await guest.reload();
  await expect(thumbs(guest)).toHaveCount(1);

  // The Inbox says so, in one entry, and the album offers both.
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await page
    .getByRole("button", { name: /2 photos for Party/ })
    .first()
    .click();
  await expect(page.getByRole("button", { name: "Accept b.png" })).toBeVisible();
  await page.goto("/photos");
  await pickAlbum(page, "Party");
  const waiting = page.getByTestId("visitor-photos");
  await expect(waiting.getByText("From Marc")).toHaveCount(2);
  expect(await smallControls(page)).toEqual([]);
  await waiting.getByRole("button", { name: "Accept a.png" }).click();
  await expect(waiting.getByText("From Marc")).toHaveCount(1);
  await waiting.getByText("From Marc").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Decline" }).click();
  const ask = page.getByRole("dialog", { name: "Delete this photo for good?" });
  await ask.getByRole("button", { name: "Decline" }).click();
  await expect(waiting).toHaveCount(0);
  await expect
    .poll(async () => (await api("GET", `/api/photos?album_id=${party}`, owner.token)).json.total)
    .toBe(2);
  await guest.reload();
  await expect(thumbs(guest)).toHaveCount(2);

  // The same link, without photos from visitors.
  await page.locator("main").getByRole("button", { name: "Actions for Party" }).last().click();
  await shareByLink(page);
  const dialog = shareWindow(page, "Party");
  await dialog.getByRole("button", { name: "Change" }).click();
  await dialog.getByRole("switch", { name: "Let visitors add photos" }).click();
  await dialog.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByText("Link changed. Its address is the same.")).toBeVisible();
  await guest.reload();
  // Its password didn't change either.
  await expect(thumbs(guest)).toHaveCount(2);
  await expect(guest.getByRole("button", { name: "Add photos" })).toHaveCount(0);
});

test("a visitor plays a video", async ({ browser }) => {
  const video = clip();
  test.skip(!video, "needs ffmpeg");
  if (!video) return;
  const { owner } = await household();
  const id = await album(owner, "Clips");
  await photoIn(owner, id, "walk.mp4", video);
  const { token } = await link(owner, id, { strip_location: true, allow_download: false });
  const guest = await visitor(browser);
  await guest.goto(`/s/${token}`);
  await expect(guest.getByRole("link", { name: "Download as ZIP" })).toHaveCount(0);
  await thumbs(guest).first().click();
  const playing = guest.getByRole("dialog").locator("video");
  await expect
    .poll(() => playing.evaluate((v: HTMLVideoElement) => v.readyState), { timeout: 15_000 })
    .toBeGreaterThanOrEqual(2);
  await expect(guest.getByRole("dialog").getByRole("button", { name: "Download" })).toHaveCount(0);
  await guest.getByRole("dialog").getByRole("button", { name: "Close" }).click();
  await expect(playing).toHaveCount(0);
});

test("who can only view an album can't let visitors add to it; a child's link waits", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Leo", child: true }, { name: "Ana" }]);
  const [leo, ana] = members;
  if (!leo || !ana) throw new Error("no member");
  const id = await album(owner, "Lake");
  await photoIn(owner, id, "one.png");
  const kid = await signedIn(browser, leo);
  await kid.goto("/photos");
  await pickAlbum(kid, "Lake");
  await kid.locator("main").getByRole("button", { name: "Actions for Lake" }).last().click();
  await shareByLink(kid);
  await shareWindow(kid, "Lake").getByRole("button", { name: "Create and copy link" }).click();
  await expect(shareWindow(kid, "Lake").getByText("Waiting for approval")).toBeVisible();

  const read = await api("POST", "/api/spaces", owner.token, {
    name: "Albums to look at",
    members: [{ user_id: ana.id, role: "read" }],
  });
  expect(read.status, JSON.stringify(read.json)).toBeLessThan(300);
  const only = await album(owner, "Look", { space: read.json.id });
  await photoIn(owner, only, "two.png");
  const page = await signedIn(browser, ana);
  await page.goto("/photos");
  await toggleSpace(page, "Albums to look at");
  await page.keyboard.press("Escape");
  await pickAlbum(page, "Look");
  await page.locator("main").getByRole("button", { name: "Actions for Look" }).last().click();
  await shareByLink(page);
  const dialog = shareWindow(page, "Look");
  await expect(dialog.getByRole("switch", { name: "Allow downloads" })).toBeVisible();
  await expect(dialog.getByRole("switch", { name: "Let visitors add photos" })).toHaveCount(0);
});
