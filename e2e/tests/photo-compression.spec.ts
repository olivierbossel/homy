import { expect, type Page, test } from "@playwright/test";
import { api, household, type Member, pngOf, signedIn, upload } from "./helpers";
import { openPhotoSettings, openPhotos } from "./photo-helpers";

/** A smooth gradient: large as a PNG, small as a JPEG, so compressing it saves space. */
async function addGradient(member: Member, name: string) {
  const r = await upload(
    "/api/photos",
    member.token,
    {
      name,
      type: "image/png",
      bytes: pngOf(900, 600, (x, y) => [Math.round(x * 255), Math.round(y * 255), 128]),
    },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

async function status(member: Member) {
  return (await api("GET", "/api/photos/compression", member.token)).json;
}

async function pick(page: Page, label: string, option: string) {
  const sheet = page.getByRole("dialog", { name: "Photos settings" });
  await sheet.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option }).click();
}

test("the owner turns compression on, estimates, and compresses the library", async ({
  browser,
}) => {
  const {
    owner,
    members: [member],
  } = await household([{ name: "Sam" }]);
  await addGradient(owner, "one.png");
  await addGradient(member, "two.png");
  // Both are waiting once processed.
  await expect.poll(async () => (await status(owner)).waiting, { timeout: 30_000 }).toBe(2);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  const sheet = await openPhotoSettings(page, "Household");
  await pick(page, "Store photos and videos", "Compressed");
  await expect(page.getByText("Photos settings saved")).toBeVisible();
  await expect(sheet.getByRole("combobox", { name: "Format" })).toBeVisible();

  const card = sheet.getByTestId("compression-library");
  await expect(card).toContainText("2 photos and videos");
  await card.getByRole("button", { name: "Estimate the space saved" }).click();
  await expect(card.getByTestId("compression-estimate")).toContainText("saved");

  await card.getByRole("button", { name: "Compress them" }).click();
  const confirm = page.getByRole("dialog", { name: "Compress the library?" });
  await expect(confirm).toContainText("can't be brought back");
  await confirm.getByRole("button", { name: "Compress and replace" }).click();
  await expect(card).toContainText("2 photos and videos stored compressed", { timeout: 30_000 });

  const after = await status(owner);
  expect(after.waiting).toBe(0);
  expect(after.saved_bytes).toBeGreaterThan(0);
  const photos = (await api("GET", "/api/photos", owner.token)).json.items;
  expect(photos).toHaveLength(2);

  // A photo added from now on is compressed as it comes in.
  await addGradient(owner, "three.png");
  await expect.poll(async () => (await status(owner)).compressed, { timeout: 30_000 }).toBe(3);
});

test("a member reads the storage settings but can't change them or compress", async ({
  browser,
}) => {
  const {
    owner,
    members: [member],
  } = await household([{ name: "Sam" }]);
  const settings = (await api("GET", "/api/photos/settings", owner.token)).json;
  const r = await api("PUT", "/api/photos/settings", owner.token, {
    ...settings,
    compression: { ...settings.compression, mode: "compressed" },
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);

  expect((await api("GET", "/api/photos/compression", member.token)).status).toBe(403);
  expect((await api("POST", "/api/photos/compression/run", member.token)).status).toBe(403);

  const page = await signedIn(browser, member);
  await openPhotos(page);
  const sheet = await openPhotoSettings(page, "Household");
  await expect(sheet.getByRole("combobox", { name: "Store photos and videos" })).toBeDisabled();
  await expect(sheet.getByRole("combobox", { name: "Format" })).toBeDisabled();
  await expect(sheet.getByTestId("compression-library")).toHaveCount(0);
});
