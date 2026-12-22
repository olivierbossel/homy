import { expect, test } from "@playwright/test";
import { api, household, png, signedIn, upload } from "./helpers";

const photoInput = 'input[type=file][accept*="image/jpeg"]';

test("add a photo, make it private and put it in an album", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByText("No photos yet")).toBeVisible();

  await page.locator(photoInput).setInputFiles({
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
  await expect(dialog.getByText("320 × 240")).toBeVisible();
  await dialog.getByRole("button", { name: "Make private" }).click();
  await expect(page.getByText("Moved")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Share with the family" })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: "Mine" }).click();
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();
  await page.getByRole("tab", { name: "Family" }).click();
  await expect(page.getByText("No photos here.")).toBeVisible();
  await page.getByRole("tab", { name: "All" }).click();

  // A new album, then the photo added to it from the selection.
  await page.getByRole("button", { name: "New album" }).click();
  await page.getByLabel("Album name").fill("Summer");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("heading", { name: "Summer" })).toBeVisible();
  await expect(page.getByText("No photos here.")).toBeVisible();
  await page.getByRole("button", { name: "All photos" }).click();
  await page.getByRole("button", { name: "Select" }).click();
  await page.getByRole("button", { name: /^Added / }).click();
  await expect(page.getByText("1 selected")).toBeVisible();
  await page.getByRole("button", { name: "Add to album" }).click();
  await page.getByRole("menuitem", { name: "Summer" }).click();
  await expect(page.getByText("Added to Summer")).toBeVisible();
  await page.getByRole("button", { name: /^Summer/ }).click();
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
  // Family + Léo's (supervised), never Ana's.
  await expect(ownerPage.getByText("2 photos")).toBeVisible();
  await ownerPage.getByRole("tab", { name: "Family" }).click();
  await expect(ownerPage.getByText("1 photo", { exact: true })).toBeVisible();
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
  await page.getByRole("button", { name: "Save to Photos" }).click();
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
    disabled_apps: ["invoices", "subscriptions", "budget", "accounts", "photos"],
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
