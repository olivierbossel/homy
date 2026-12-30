import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  addFiles,
  admin,
  albumPicker,
  api,
  household,
  pageOption,
  pickAlbum,
  png,
  STORAGE_ROOTS,
  showDetails,
  signedIn,
  toggleSpace,
  upload,
} from "./helpers";
import { expect, test } from "./test";

const fixture = (path: string) => readFileSync(new URL(path, import.meta.url));
/** A 96×64 HEIC, as an iPhone makes them. */
const HEIC = fixture("../../server/crates/homy-core/fixtures/sample.heic");

/** A small JPEG whose EXIF says it was taken at `date` ("YYYY:MM:DD HH:MM:SS"). */
function jpegTakenAt(date: string): Buffer {
  const tiff = Buffer.alloc(64);
  tiff.write("MM\0*", 0, "latin1");
  tiff.writeUInt32BE(8, 4);
  // IFD0: one entry, the pointer to the Exif IFD at 26.
  tiff.writeUInt16BE(1, 8);
  tiff.writeUInt16BE(0x8769, 10);
  tiff.writeUInt16BE(4, 12);
  tiff.writeUInt32BE(1, 14);
  tiff.writeUInt32BE(26, 18);
  // Exif IFD: DateTimeOriginal, 20 ASCII bytes at 44.
  tiff.writeUInt16BE(1, 26);
  tiff.writeUInt16BE(0x9003, 28);
  tiff.writeUInt16BE(2, 30);
  tiff.writeUInt32BE(20, 32);
  tiff.writeUInt32BE(44, 36);
  tiff.write(`${date}\0`, 44, "latin1");
  const body = Buffer.concat([Buffer.from("Exif\0\0", "latin1"), tiff]);
  const app1 = Buffer.alloc(4);
  app1.writeUInt16BE(0xffe1, 0);
  app1.writeUInt16BE(body.length + 2, 2);
  const jpeg = fixture("../fixtures/tiny.jpg");
  return Buffer.concat([jpeg.subarray(0, 2), app1, body, jpeg.subarray(2)]);
}

test("add a photo, make it private and put it in an album", async ({ browser }) => {
  const { owner } = await household();
  // This household's photos start in the Family space.
  const settings = (await api("GET", "/api/photos/settings", owner.token)).json;
  expect(settings.default_space).toBe("mine");
  const saved = await api("PUT", "/api/photos/settings", owner.token, {
    ...settings,
    default_space: "family",
  });
  expect(saved.status, JSON.stringify(saved.json)).toBe(200);
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByText("No photos yet")).toBeVisible();

  await addFiles(page, {
    name: "garden.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(320, 240)),
  });
  await expect(page.getByText("1 photo added")).toBeVisible();
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  const thumb = page.getByRole("button", { name: /^Added / });
  await expect(thumb.locator("img")).toBeVisible();

  // The lightbox: make it private, then close.
  await thumb.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.locator("img")).toBeVisible();
  await showDetails(page);
  await expect(dialog.getByText("320 × 240")).toBeVisible();
  await dialog.getByRole("button", { name: "Share…" }).click();
  const share = page.getByRole("dialog", { name: /^Share “/ });
  await share.getByRole("button", { name: /Only me/ }).click();
  await share.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Now visible to you")).toBeVisible();
  await expect(share).toHaveCount(0);
  // Mine shows nothing; a screen reader still hears it.
  await expect(dialog.getByRole("img", { name: /^Mine · Only you/ })).toBeAttached();
  await expect(dialog.locator("[data-space-icon]")).toHaveCount(0);
  await page.keyboard.press("Escape");
  // Only Mine selected: the photo is there; only Family: it isn't.
  await toggleSpace(page, "Family");
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  await toggleSpace(page, "Family");
  await toggleSpace(page, "Mine");
  await expect(page.getByText("1 photo", { exact: true })).toHaveCount(0);
  await toggleSpace(page, "Mine");

  // A new album, then the photo added to it from the selection.
  await pageOption(page, "New album");
  await page.getByLabel("Album name").fill("Summer");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: Summer");
  await expect(page.getByText("No photos here.")).toBeVisible();
  await pickAlbum(page, "All photos");
  await page.getByRole("button", { name: "Select" }).click();
  await page.getByRole("button", { name: /^Added / }).click();
  await expect(page.getByText("1 selected")).toBeVisible();
  await page.getByRole("button", { name: "Add to album" }).click();
  await page.getByRole("menuitem", { name: "Summer" }).click();
  await expect(page.getByText("Added to Summer")).toBeVisible();
  await pickAlbum(page, "Summer");
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
});

test("private photos stay with their owner; guardians see a child's", async ({ browser }) => {
  const { owner, members } = await household([
    { name: "Ana Keller" },
    { name: "Léo Keller", child: true },
  ]);
  const [ana, leo] = members;
  const file = (name: string) => ({ name, type: "image/png", bytes: png() });
  expect(
    (await upload("/api/photos", owner.token, file("family.png"), { space: "family" })).status,
  ).toBe(201);
  expect((await upload("/api/photos", ana.token, file("ana.png"), { space: "mine" })).status).toBe(
    201,
  );
  expect((await upload("/api/photos", leo.token, file("leo.png"), { space: "mine" })).status).toBe(
    201,
  );

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/photos");
  await expect(anaPage.getByText("2 photos")).toBeVisible();

  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/photos");
  // Family, and Léo's (supervised) once selected; never Ana's.
  await expect(ownerPage.getByText("1 photo", { exact: true })).toBeVisible();
  await toggleSpace(ownerPage, /Léo/);
  await expect(ownerPage.getByText("2 photos")).toBeVisible();
});

test("a photo from the inbox is saved to Photos", async ({ browser }) => {
  const { owner } = await household();
  const sent = await upload("/api/inbox", owner.token, {
    name: "beach.png",
    type: "image/png",
    bytes: png(),
  });
  expect(sent.status).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  // Nothing could be read in it: a picture is taken for a photo.
  await page.getByRole("button", { name: "Accept: beach.png" }).click();
  await expect(page.getByText("Saved to Photos")).toBeVisible();
  await page.goto("/photos");
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  const r = await api("GET", "/api/photos", owner.token);
  expect(r.json.total).toBe(1);
});

test("Photos turned off for a child disappears from their navigation", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo Keller", child: true }]);
  const [leo] = members;
  await api("PATCH", `/api/households/current/members/${leo.id}/policy`, owner.token, {
    disabled_apps: ["money", "photos"],
  });
  const page = await signedIn(browser, leo);
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Calendar" }).first()).toBeVisible();
  await expect(page.getByRole("link", { name: "Photos" })).toHaveCount(0);
});

test("photo grid on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  for (const n of [1, 2, 3, 4])
    await upload("/api/photos", owner.token, {
      name: `p${n}.png`,
      type: "image/png",
      bytes: png(40 + n, 40),
    });
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/photos");
  await expect(page.getByText("4 photos")).toBeVisible();
  const scroll = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(scroll).toBeLessThanOrEqual(390);
});

test("an iPhone HEIC photo is shown, and downloads as the original", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  // Browsers often give HEIC files no type.
  await addFiles(page, {
    name: "IMG_0001.HEIC",
    mimeType: "",
    buffer: HEIC,
  });
  await expect(page.getByText("1 photo added")).toBeVisible();
  const thumb = page.getByRole("button", { name: /^Added / });
  await expect(thumb.locator("img")).toBeVisible();
  await thumb.click();
  const dialog = page.getByRole("dialog");
  await showDetails(page);
  await expect(dialog.getByText("96 × 64")).toBeVisible();
  // The browser can show it: the server sends a JPEG.
  await expect
    .poll(() => dialog.locator("img").evaluate((i: HTMLImageElement) => i.naturalWidth))
    .toBe(96);
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog.getByRole("button", { name: "Download" }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("IMG_0001.HEIC");
});

test("Today shows photos taken on this day in earlier years", async ({ browser }) => {
  const { owner } = await household();
  const now = new Date();
  const md = `${String(now.getMonth() + 1).padStart(2, "0")}:${String(now.getDate()).padStart(2, "0")}`;
  const year = now.getFullYear();
  for (const [name, date] of [
    ["birthday.jpg", `${year - 2}:${md} 12:00:00`],
    ["recent.jpg", `${year}:01:01 12:00:00`],
  ]) {
    const r = await upload("/api/photos", owner.token, {
      name,
      type: "image/jpeg",
      bytes: jpegTakenAt(date),
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  // Memories are photos whose thumbnail is made.
  await expect
    .poll(async () =>
      (await api("GET", "/api/photos", owner.token)).json.items.map(
        (p: { status: string }) => p.status,
      ),
    )
    .toEqual(["ready", "ready"]);
  const page = await signedIn(browser, owner);
  await page.goto("/");
  const memories = page.getByRole("region", { name: "On this day" });
  await expect(memories.getByText("2 years ago")).toBeVisible();
  const link = memories.getByRole("link", { name: "2 years ago: birthday.jpg" });
  await expect(link.locator("img")).toBeVisible({ timeout: 15_000 });
  await expect(memories.getByRole("link")).toHaveCount(1);

  // It opens the photo in the timeline.
  await link.click();
  await expect(page).toHaveURL(/\/photos$/);
  await expect(page.getByRole("dialog").getByText("birthday.jpg")).toBeVisible();
});

test("thumbnails still load after switching spaces", async ({ browser }) => {
  const { owner } = await household();
  for (const [name, space] of [
    ["mine.png", "mine"],
    ["ours-1.png", "family"],
    ["ours-2.png", "family"],
  ]) {
    const r = await upload(
      "/api/photos",
      owner.token,
      { name, type: "image/png", bytes: png(120, 80) },
      { space },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  const loaded = () =>
    page
      .getByRole("button", { name: /^Added / })
      .locator("img")
      .evaluateAll((imgs) =>
        imgs.map(
          (i) => (i as HTMLImageElement).complete && (i as HTMLImageElement).naturalWidth > 0,
        ),
      );
  await expect.poll(loaded, { timeout: 15_000 }).toEqual([true, true, true]);
  await toggleSpace(page, "Family");
  await expect.poll(loaded).toEqual([true]);
  // Back to all spaces: the family photos come back from the cache and must still show.
  await toggleSpace(page, "Family");
  await expect.poll(loaded).toEqual([true, true, true]);
});

test("nest albums and file photos into them by date", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  // Photos go to a folder storage, so the album folders can be checked.
  const adminToken = await admin();
  await api("PATCH", `/api/instance/users/${owner.id}`, adminToken, { is_admin: true });
  const dir = join(STORAGE_ROOTS, `albums-${Date.now().toString(36)}`);
  mkdirSync(dir, { recursive: true });
  const nas = await api("POST", "/api/storage/locations", owner.token, {
    name: "NAS",
    settings: { kind: "folder", path: dir },
  });
  expect(nas.status, JSON.stringify(nas.json)).toBe(201);
  const routed = await api("PUT", "/api/storage/routes", owner.token, {
    routes: [{ target: "photos", location_id: nas.json.id }],
    move_existing: false,
  });
  expect(routed.status).toBe(200);
  const sent = await upload(
    "/api/photos",
    owner.token,
    { name: "tram.jpg", type: "image/jpeg", bytes: jpegTakenAt("2025:05:12 10:00:00") },
    { space: "family" },
  );
  expect(sent.status).toBe(201);
  // Ana's private album never shows to others.
  await api("POST", "/api/albums", ana.token, { name: "Ana's secret", space: "mine" });

  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByRole("button", { name: /^Taken / })).toBeVisible();

  // Trips, then Lisbon inside it.
  await pageOption(page, "New album");
  await page.getByLabel("Album name").fill("Trips");
  await page.getByRole("button", { name: "Family", exact: true }).click();
  await page.getByRole("button", { name: "Create" }).click();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: Trips");
  await page.getByRole("button", { name: "Actions for Trips" }).click();
  await page.getByRole("menuitem", { name: "New sub-album" }).click();
  const dialog = page.getByRole("dialog", { name: "New sub-album" });
  await expect(dialog.getByLabel("In album")).toHaveText("Trips");
  await dialog.getByLabel("Album name").fill("Lisbon");
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: Lisbon");
  await albumPicker(page).click();
  await expect(page.getByRole("option", { name: /^Lisbon/ })).toBeVisible();
  await expect(page.getByRole("option", { name: /Ana's secret/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  const path = page.getByRole("navigation", { name: "Album path" });
  await path.getByRole("button", { name: "Trips" }).click();
  await expect(page.getByRole("region", { name: "Sub-albums" }).getByText("Lisbon")).toBeVisible();

  // The photo, filed into Trips by year and month.
  await pickAlbum(page, "All photos");
  await page.getByRole("button", { name: "Select" }).click();
  await page.getByRole("button", { name: /^Taken / }).click();
  await page.getByRole("button", { name: "Move to album" }).click();
  const move = page.getByRole("dialog", { name: "Move 1 photo" });
  await move.getByLabel("Album", { exact: true }).click();
  await page.getByRole("option", { name: "Trips", exact: true }).click();
  await move.getByLabel("Sort into sub-albums by date").click();
  await page.getByRole("option", { name: "By year, then month", exact: true }).click();
  await expect(move.getByText(/^Goes to: Trips › \d{4} › \d{2}$/)).toBeVisible();
  await move.getByRole("button", { name: "Move", exact: true }).click();
  await expect(page.getByText("1 photo moved")).toBeVisible();

  // Trips › 2025 › 05 holds it, in the app and on the storage.
  await pickAlbum(page, "Trips");
  const subs = page.getByRole("region", { name: "Sub-albums" });
  await subs.getByRole("button", { name: /^2025/ }).click();
  await subs.getByRole("button", { name: /^05/ }).click();
  await expect(albumPicker(page)).toHaveAccessibleName("Album: 05");
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: /^Taken / }).click();
  await showDetails(page);
  await expect(page.getByRole("dialog").getByText(/Trips › 2025 › 05/)).toBeVisible();
  await expect
    .poll(() => existsSync(join(dir, "Homy/shared/Photos/Trips/2025/05/tram.jpg")), {
      timeout: 30_000,
    })
    .toBe(true);

  // Ana sees her own album.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/photos");
  await pickAlbum(anaPage, "Ana's secret");
  await expect(albumPicker(anaPage)).toHaveAccessibleName("Album: Ana's secret");
});

/** A 2-second test clip made with ffmpeg, or `null` without it. */
function clip(ext: "mp4" | "mov"): Buffer | null {
  const out = join(tmpdir(), `homy-e2e-${Date.now().toString(36)}.${ext}`);
  try {
    execFileSync("ffmpeg", [
      "-v",
      "error",
      "-y",
      "-f",
      "lavfi",
      "-i",
      "testsrc=size=320x240:rate=10:duration=2",
      "-c:v",
      "libx264",
      "-pix_fmt",
      "yuv420p",
      out,
    ]);
    return readFileSync(out);
  } catch {
    return null;
  } finally {
    rmSync(out, { force: true });
  }
}

test("add a video and a Live Photo", async ({ browser }) => {
  const video = clip("mp4");
  const motion = clip("mov");
  test.skip(!video || !motion, "needs ffmpeg");
  if (!video || !motion) return;
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");

  // A video, and a Live Photo exported as a still and a .MOV with the same name.
  await addFiles(page, [
    { name: "walk.mp4", mimeType: "video/mp4", buffer: video },
    { name: "IMG_0042.png", mimeType: "image/png", buffer: Buffer.from(png(320, 240)) },
    { name: "IMG_0042.MOV", mimeType: "video/quicktime", buffer: motion },
  ]);
  await expect(page.getByText("2 photos added")).toBeVisible();
  const walk = page.getByRole("button", { name: /video, 0:02, Mine/ });
  await expect(walk.locator("img")).toBeVisible({ timeout: 20_000 });
  const live = page.getByRole("button", { name: /Live Photo, Mine/ });
  await expect(live).toBeVisible();

  // The lightbox plays the video from a signed link that answers byte ranges.
  await walk.click();
  const player = page.getByRole("dialog").locator("video");
  await expect(player).toBeVisible();
  const src = await player.getAttribute("src");
  expect(src).toMatch(/\/api\/photos\/.+\/video\?h=/);
  const part = await page.request.get(src ?? "", { headers: { range: "bytes=0-99" } });
  expect(part.status()).toBe(206);
  expect((await part.body()).length).toBe(100);
  await page.keyboard.press("Escape");

  // The Live Photo shows its still, with its motion one press away.
  await live.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Play the Live Photo" })).toBeEnabled({
    timeout: 20_000,
  });
  await expect(dialog.locator("video")).toHaveAttribute("src", /\/video\?h=/);
  const r = await api("GET", "/api/photos", owner.token);
  expect(r.json.items.map((p: { kind: string }) => p.kind).sort()).toEqual(["live", "video"]);
});

test("Cmd+click starts selecting, Shift+click takes the photos in between", async ({ browser }) => {
  const { owner } = await household();
  for (let i = 0; i < 6; i++)
    await upload(
      "/api/photos",
      owner.token,
      { name: `p${i}.png`, type: "image/png", bytes: png(200, 150, [40 * i, 90, 200 - 30 * i]) },
      { space: "mine" },
    );
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  const photos = page.locator("main li button[data-arrow-item]");
  const pressed = page.locator("main li button[data-arrow-item][aria-pressed=true]");
  await expect(photos).toHaveCount(6);

  await photos.nth(4).click({ modifiers: ["ControlOrMeta"] });
  await expect(page.getByText("1 selected")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // Backwards, then another one apart: what was picked stays.
  await photos.nth(2).click({ modifiers: ["Shift"] });
  await expect(page.getByText("3 selected")).toBeVisible();
  await photos.nth(0).click();
  await expect(page.getByText("4 selected")).toBeVisible();
  await expect(photos.nth(1)).toHaveAttribute("aria-pressed", "false");
  await photos.nth(1).click({ modifiers: ["Shift"] });
  await expect(page.getByText("5 selected")).toBeVisible();

  // Shift+click again moves the end of the range: what is past it goes, earlier picks stay.
  await page.keyboard.press("Escape");
  await photos.nth(5).click({ modifiers: ["ControlOrMeta"] });
  await photos.nth(0).click();
  await photos.nth(4).click({ modifiers: ["Shift"] });
  await expect(page.getByText("6 selected")).toBeVisible();
  await photos.nth(2).click({ modifiers: ["Shift"] });
  await expect(page.getByText("4 selected")).toBeVisible();
  await expect(photos.nth(3)).toHaveAttribute("aria-pressed", "false");
  await expect(photos.nth(5)).toHaveAttribute("aria-pressed", "true");

  // Esc leaves, and a click opens again.
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Select", exact: true })).toBeVisible();
  await expect(pressed).toHaveCount(0);

  // The same with the keyboard alone.
  await photos.nth(1).focus();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByText("1 selected")).toBeVisible();
  await photos.nth(3).focus();
  await page.keyboard.press("Shift+Space");
  await expect(page.getByText("3 selected")).toBeVisible();
  await page.keyboard.press("Escape");
  await photos.nth(0).click();
  await expect(page.getByRole("dialog")).toBeVisible();
});
