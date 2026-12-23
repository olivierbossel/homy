import { expect, type Page, test } from "@playwright/test";
import { api, household, type Member, signedIn } from "./helpers";
import {
  addPhoto,
  analysed,
  BLUE,
  fakeDescriber,
  ORANGE,
  openPhotos,
  useFaces,
} from "./photo-helpers";

async function openSettings(page: Page) {
  await page.getByRole("button", { name: "Photos settings" }).click();
  const sheet = page.getByRole("dialog", { name: "Photos settings" });
  await expect(sheet).toBeVisible();
  return sheet;
}

async function useProviderForCaptions(owner: Member, url: string) {
  const r = await api("POST", "/api/ai/providers", owner.token, {
    kind: "ollama",
    base_url: url,
    model: "test",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const c = await api("PUT", "/api/ai/capabilities/photo_captions", owner.token, {
    source: "provider",
    provider_id: r.json.id,
  });
  expect(c.status, JSON.stringify(c.json)).toBe(200);
}

test("the owner turns descriptions off and on; photos already there catch up", async ({
  browser,
}) => {
  const { owner } = await household();
  const ollama = await fakeDescriber({ caption: "A dog on the beach.", document: "none" });
  try {
    await useProviderForCaptions(owner, ollama.url);
    const page = await signedIn(browser, owner);
    await openPhotos(page);
    const sheet = await openSettings(page);
    await expect(sheet.getByText("Uses Ollama")).toBeVisible();
    await sheet.getByRole("switch", { name: "Descriptions" }).click();
    await expect(page.getByText("Photos settings saved")).toBeVisible();
    await page.keyboard.press("Escape");

    await addPhoto(owner, "dog.png", ORANGE);
    await analysed(owner);
    const photo = (await api("GET", "/api/photos", owner.token)).json.items[0];
    expect(photo.caption ?? null).toBeNull();

    // Settings → AI says the choice there is off in Photos.
    await page.goto("/settings?tab=ai");
    await expect(page.getByRole("link", { name: "Off in Photos settings" })).toBeVisible();
    await page.getByRole("link", { name: "Off in Photos settings" }).click();
    const again = page.getByRole("dialog", { name: "Photos settings" });
    await again.getByRole("switch", { name: "Descriptions" }).click();
    await expect(page.getByText("Photos settings saved")).toBeVisible();
    await expect
      .poll(async () => (await api("GET", "/api/photos", owner.token)).json.items[0].caption, {
        timeout: 30_000,
      })
      .toBe("A dog on the beach.");
  } finally {
    ollama.close();
  }
});

test("events of two photos, and no duplicate suggestions", async ({ browser }) => {
  const { owner } = await household();
  await addPhoto(owner, "a.png", ORANGE);
  await addPhoto(owner, "b.png", ORANGE);
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Events" }).click();
  await expect(page.getByText("No events yet. 3 or more photos")).toBeVisible();

  const sheet = await openSettings(page);
  const min = sheet.getByRole("spinbutton", { name: "At least" });
  await min.fill("2");
  await min.press("Enter");
  await expect(page.getByText("Photos settings saved")).toBeVisible();
  await sheet.getByRole("switch", { name: "Duplicate suggestions" }).click();
  await page.keyboard.press("Escape");

  await expect(page.getByRole("button", { name: "Make an album" })).toHaveCount(0);
  await expect(page.getByText("2 photos").first()).toBeVisible();
  await expect(page.getByRole("tab", { name: "Duplicates" })).toHaveCount(0);
});

test("only admins manage people when the owner says so; members read the settings", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await useFaces(owner);
  await addPhoto(owner, "lea-1.png", ORANGE);
  await addPhoto(owner, "lea-2.png", ORANGE);
  await addPhoto(owner, "tom-1.png", BLUE);
  await addPhoto(owner, "tom-2.png", BLUE);
  await analysed(owner);

  const settings = (await api("GET", "/api/photos/settings", owner.token)).json;
  const r = await api("PUT", "/api/photos/settings", owner.token, {
    ...settings,
    people_managers: "admins",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);

  const page = await signedIn(browser, ana);
  await openPhotos(page);
  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByText("Someone").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Add a name" })).toHaveCount(0);

  const sheet = await openSettings(page);
  await expect(sheet.getByText("Only the owner and admins change these settings.")).toBeVisible();
  await expect(sheet.getByRole("switch", { name: "Descriptions" })).toBeDisabled();
  await expect(sheet.getByRole("combobox", { name: "Who manages people" })).toBeDisabled();
});
