import { readFileSync } from "node:fs";
import { api, household, png, signedIn } from "./helpers";
import { fakePhone, phoneState } from "./phone";
import { expect, type Request, test } from "./test";

const fixture = (path: string) => readFileSync(new URL(path, import.meta.url));

/** A small JPEG whose EXIF says it was taken at `date` ("YYYY:MM:DD HH:MM:SS"). */
function jpegTakenAt(date: string): Buffer {
  const tiff = Buffer.alloc(64);
  tiff.write("MM\0*", 0, "latin1");
  tiff.writeUInt32BE(8, 4);
  tiff.writeUInt16BE(1, 8);
  tiff.writeUInt16BE(0x8769, 10);
  tiff.writeUInt16BE(4, 12);
  tiff.writeUInt32BE(1, 14);
  tiff.writeUInt32BE(26, 18);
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

const b64 = (b: Uint8Array) => Buffer.from(b).toString("base64");

const PHONE = {
  folders: [
    { id: "recents", name: "Recents", kind: "library" as const },
    { id: "lisbon", name: "Lisbon", kind: "album" as const },
    { id: "shots", name: "Screenshots", kind: "smart" as const },
  ],
  assets: [
    {
      id: "A1",
      folder: "recents",
      name: "IMG_0001.PNG",
      type: "image/png",
      b64: b64(png(120, 80, [200, 60, 40])),
    },
    {
      id: "A2",
      folder: "recents",
      name: "IMG_0002.PNG",
      type: "image/png",
      b64: b64(png(120, 80, [40, 160, 60])),
    },
    {
      id: "L1",
      folder: "lisbon",
      name: "IMG_0100.JPG",
      type: "image/jpeg",
      b64: b64(jpegTakenAt("2024:05:12 10:00:00")),
    },
    {
      id: "S1",
      folder: "shots",
      name: "Screenshot.png",
      type: "image/png",
      b64: b64(png(60, 120, [10, 10, 10])),
      screenshot: true,
    },
  ],
};

test("back up this phone into albums, then free up space @mobile", async ({ browser }) => {
  const { owner } = await household();
  const album = await api("POST", "/api/albums", owner.token, { name: "Trips", space: "family" });
  expect(album.status).toBe(201);
  const page = await signedIn(browser, owner);
  await fakePhone(page, PHONE);
  await page.goto("/settings/devices");

  // Access, then turn it on: the whole library goes to the timeline.
  await expect(page.getByText("Let Homy see your photos")).toBeVisible();
  await page.getByRole("button", { name: "Allow access" }).click();
  await page.getByRole("button", { name: "Turn on Phone backup" }).click();
  const folders = page.getByRole("list", { name: "Albums on this phone" });
  await expect(folders.getByRole("switch", { name: /Recents/ })).toBeChecked();
  await expect(folders.getByRole("switch", { name: /Lisbon/ })).not.toBeChecked();
  await expect(page.getByText(/^Up to date · Last backup/)).toBeVisible({ timeout: 15_000 });

  // Lisbon goes to Trips, sorted by year, for the family.
  await folders.getByRole("switch", { name: /Lisbon/ }).click();
  const lisbon = folders.getByRole("listitem").filter({ hasText: "Lisbon" });
  await lisbon.getByLabel("Homy album").click();
  await page.getByRole("option", { name: "Trips", exact: true }).click();
  await lisbon.getByLabel("Sort by date").click();
  await page.getByRole("option", { name: "By year", exact: true }).click();
  await lisbon.getByRole("button", { name: "Family" }).click();
  await expect(lisbon.getByText(/Goes to: Trips › \d{4}/)).toBeVisible();

  await page.getByRole("button", { name: "Back up now" }).click();
  await expect(page.getByText(/^Up to date · Last backup/)).toBeVisible({ timeout: 15_000 });
  await expect(async () => {
    const photos = await api("GET", "/api/photos", owner.token);
    expect(photos.json.total).toBe(3);
  }).toPass();
  // The Lisbon photo, taken in 2024, is in Trips › 2024 for everyone.
  await expect(async () => {
    const albums = await api("GET", "/api/albums", owner.token);
    const year = albums.json.find((a: { name: string }) => a.name === "2024");
    expect(year?.parent_id).toBe(album.json.id);
    expect(year?.photo_count).toBe(1);
  }).toPass();
  const list = page.getByRole("list", { name: "Phone backup" });
  await expect(list.getByText(/3 items ·/)).toBeVisible();

  // Free up space: everything backed up can go, after confirming.
  await page.getByLabel("Taken").click();
  await page.getByRole("option", { name: "Any time" }).click();
  await expect(page.getByText(/^3 items · .* can go$/)).toBeVisible();
  await page.getByRole("button", { name: "Free up space" }).click();
  const dialog = page.getByRole("dialog", { name: "Remove 3 items from this phone?" });
  await dialog.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByText("3 items removed from this phone")).toBeVisible();
  await expect(page.getByText("Nothing to free yet.")).toBeVisible();
  expect((await phoneState(page)).deleted.sort()).toEqual(["A1", "A2", "L1"]);
  const photos = await api("GET", "/api/photos", owner.token);
  expect(photos.json.total).toBe(3);
});

test("album changes made quickly are saved in order, before a backup starts", async ({
  browser,
}) => {
  const { owner } = await household();
  const trips = await api("POST", "/api/albums", owner.token, { name: "Trips", space: "family" });
  const page = await signedIn(browser, owner);
  await fakePhone(page, PHONE);
  await page.goto("/settings/devices");
  await page.getByRole("button", { name: "Allow access" }).click();
  await page.getByRole("button", { name: "Turn on Phone backup" }).click();
  await expect(page.getByText(/^Up to date · Last backup/)).toBeVisible({ timeout: 15_000 });
  const lisbon = page
    .getByRole("list", { name: "Albums on this phone" })
    .getByRole("listitem")
    .filter({ hasText: "Lisbon" });
  const isSave = (r: Request) => r.method() === "PUT" && r.url().endsWith("/folders");
  const turnedOn = page.waitForResponse((r) => isSave(r.request()));
  await lisbon.getByRole("switch", { name: /Lisbon/ }).click();
  await turnedOn;

  // The next change is slow to reach the server; the one after it isn't.
  let slow = true;
  let arrived = () => {};
  const slowSaved = new Promise<void>((resolve) => {
    arrived = resolve;
  });
  await page.route("**/api/devices/*/folders", async (route) => {
    if (!isSave(route.request()) || !slow) return route.continue();
    slow = false;
    await new Promise((r) => setTimeout(r, 1500));
    await route.fulfill({ response: await route.fetch() });
    arrived();
  });
  await lisbon.getByLabel("Homy album").click();
  await page.getByRole("option", { name: "Trips", exact: true }).click();
  await lisbon.getByRole("button", { name: "Family" }).click();
  await page.getByRole("button", { name: "Back up now" }).click();
  await slowSaved;

  // The last change is the one kept, and the backup followed it.
  const [device] = (await api("GET", "/api/devices", owner.token)).json;
  await expect(async () => {
    const rules = (await api("GET", `/api/devices/${device.id}/folders`, owner.token)).json;
    const rule = rules.find((f: { name: string }) => f.name === "Lisbon");
    expect(rule).toMatchObject({ enabled: true, album_id: trips.json.id, space: "family" });
    const albums = await api("GET", "/api/albums", owner.token);
    const album = albums.json.find((a: { id: string }) => a.id === trips.json.id);
    expect(album.photo_count).toBe(1);
  }).toPass({ timeout: 10_000 });
});

test("turning backup off keeps the photos; signing out stops it", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await fakePhone(page, PHONE);
  await page.goto("/settings/devices");
  await page.getByRole("button", { name: "Allow access" }).click();
  await page.getByRole("button", { name: "Turn on Phone backup" }).click();
  await expect(page.getByText(/^Up to date · Last backup/)).toBeVisible({ timeout: 15_000 });

  await page.getByRole("button", { name: "Turn off" }).click();
  await expect(
    page.getByText("Phone backup is off on this phone. Its photos stay in Homy."),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Turn on Phone backup" })).toBeVisible();
  expect((await phoneState(page)).config).toBeNull();
  const photos = await api("GET", "/api/photos", owner.token);
  expect(photos.json.total).toBe(2);

  // On again, it finds its device; signing out hands nothing to the phone any more.
  await page.getByRole("button", { name: "Turn on Phone backup" }).click();
  await expect(page.getByText(/^Up to date · Last backup/)).toBeVisible({ timeout: 15_000 });
  const devices = await api("GET", "/api/devices", owner.token);
  expect(devices.json).toHaveLength(1);
  await page.getByRole("button", { name: owner.name }).first().click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login/);
  await expect.poll(async () => (await phoneState(page)).config).toBeNull();
});
