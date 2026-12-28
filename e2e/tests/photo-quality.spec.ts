import {
  aiUse,
  api,
  household,
  type Member,
  pngOf,
  showDetails,
  signedIn,
  upload,
} from "./helpers";
import { analysed, openPhotos } from "./photo-helpers";
import { expect, test } from "./test";

type Pixel = (x: number, y: number) => [number, number, number];

/** Blocks of greys, different for each seed: edges everywhere. */
const detailed =
  (seed: number): Pixel =>
  (x, y) => {
    const n = Math.sin((Math.floor(x * 40) + 1) * 12.9 + (Math.floor(y * 30) + seed) * 78.2);
    const v = Math.floor(Math.abs(n * 43758.5) % 256);
    return [v, v, v];
  };
/** Soft waves: contrast, but nothing sharp. */
const blurry =
  (seed: number): Pixel =>
  (x, y) => {
    const v = Math.round(128 + 60 * Math.sin(x * 40 + seed) + 60 * Math.sin(y * 32 + seed));
    return [v, v, v];
  };

async function add(member: Member, name: string, pixel: Pixel) {
  const file = { name, type: "image/png", bytes: pngOf(480, 360, pixel) };
  const r = await upload("/api/photos", member.token, file, { space: "family" });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("blurry photos wait in their own tab until each is kept or deleted", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await add(owner, "sharp.png", detailed(1));
  await add(owner, "keep-me.png", blurry(1));
  await add(owner, "delete-me.png", blurry(4));
  await analysed(owner);

  const page = await signedIn(browser, members[0]);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Blurry 2" }).click();
  await expect(page.getByRole("listitem", { name: "sharp.png" })).toHaveCount(0);

  // Keep one with the keyboard.
  const keep = page.getByRole("listitem", { name: "keep-me.png" }).getByRole("button", {
    name: "Keep",
  });
  await keep.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listitem", { name: "keep-me.png" })).toHaveCount(0);

  // Delete the other from its menu.
  const other = page.getByRole("listitem", { name: "delete-me.png" });
  await expect(other.getByRole("button", { name: "Delete" })).toBeEnabled();
  await other.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByText("Photo deleted")).toBeVisible();
  await expect(page.getByText(/no blurry photo/)).toBeVisible();
  const left = (await api("GET", "/api/photos", owner.token)).json.items.map(
    (p: { filename: string }) => p.filename,
  );
  expect(left.sort()).toEqual(["keep-me.png", "sharp.png"]);

  // Nothing waits any more: the tab is gone.
  await openPhotos(page);
  await expect(page.getByRole("tab", { name: "Duplicates" })).toBeVisible();
  await expect(page.getByRole("tab", { name: /Blurry/ })).toHaveCount(0);
});

test("without a face model, members say who is in a photo", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await add(owner, "one.png", detailed(1));
  await add(owner, "two.png", detailed(9));
  await analysed(owner);
  const settings = await signedIn(browser, owner);
  await settings.goto("/household/ai");
  await aiUse(settings, "Faces").place("Without AI").click();
  await expect(settings.getByText("You say who is in a photo when you open it.")).toBeVisible();

  const page = await signedIn(browser, members[0]);
  await openPhotos(page);
  // A new name, with the keyboard.
  await page.getByRole("list").getByRole("button").first().click();
  await showDetails(page);
  const addPerson = page.getByRole("button", { name: "Add a person" });
  await addPerson.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Who is in it?" });
  await expect(dialog.getByLabel("Name")).toBeFocused();
  await page.keyboard.type("Léa");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Léa is in this photo")).toBeVisible();
  await expect(page.getByRole("button", { name: "Léa", exact: true })).toBeVisible();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Escape");

  // Someone known, from the other photo's menu.
  await page.getByRole("list").getByRole("button").nth(1).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Add a person" }).click();
  await dialog
    .getByRole("list", { name: "People you know" })
    .getByRole("button", { name: "Léa" })
    .click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("tab", { name: "People" }).click();
  await page.getByRole("button", { name: "Léa, 2 photos" }).click();
  await expect(page.getByText("2 photos found")).toBeVisible();

  // Taken off one of them.
  await page.getByRole("list").getByRole("button").first().click();
  await page.getByRole("button", { name: "Not Léa" }).click();
  await expect(page.getByText("Léa is no longer in this photo")).toBeVisible();
  await expect
    .poll(async () => (await api("GET", "/api/photos/people", owner.token)).json[0].photos)
    .toBe(1);
});

test("only admins name people when the household says so", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await add(owner, "one.png", detailed(1));
  await api("PUT", "/api/ai/capabilities/faces", owner.token, { source: "simple" });
  const s = (await api("GET", "/api/photos/settings", owner.token)).json;
  await api("PUT", "/api/photos/settings", owner.token, { ...s, people_managers: "admins" });
  await analysed(owner);

  for (const [who, count] of [
    [owner, 1],
    [members[0], 0],
  ] as const) {
    const page = await signedIn(browser, who);
    await openPhotos(page);
    await page.getByRole("list").getByRole("button").first().click();
    await expect(page.getByRole("dialog").getByRole("button", { name: "Download" })).toBeVisible();
    await showDetails(page);
    await expect(page.getByRole("button", { name: "Add a person" })).toHaveCount(count);
  }
});

test("finding almost identical shots is a choice, on this server only", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const quality = aiUse(page, "Duplicates and blurry photos");
  await expect(quality.place("Without AI")).toBeChecked();
  await expect(quality.place("On this server")).toBeVisible();
  await expect(quality.place("Online")).toHaveCount(0);
  await quality.place("On this server").click();
  await expect(page.getByText(/almost the same/)).toBeVisible();
  await expect(quality.place("On this server")).toBeChecked();
});
