import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { admin, api, household, type Member, png, pngOf, signedIn, upload } from "./helpers";

const ORANGE: [number, number, number] = [220, 140, 60];
const BLUE: [number, number, number] = [60, 140, 220];

/**
 * The fake face models of `fixtures/models` (one face per photo, the same person for the same
 * colour), downloaded once by the installation admin. Tests run in parallel: a download already
 * under way answers 409.
 */
async function testFacesReady() {
  const token = await admin();
  const r = await api("PUT", "/api/instance/models/test-faces", token);
  expect([202, 409], JSON.stringify(r.json)).toContain(r.status);
  await expect
    .poll(async () => {
      const list = (await api("GET", "/api/instance/models", token)).json.models;
      return list.find((m: { id: string }) => m.id === "test-faces").status;
    })
    .toBe("ready");
}

async function useFaces(owner: Member) {
  await testFacesReady();
  const r = await api("PUT", "/api/ai/capabilities/faces", owner.token, {
    source: "local",
    model_id: "test-faces",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
}

async function addPhoto(member: Member, name: string, rgb: [number, number, number]) {
  const r = await upload(
    "/api/photos",
    member.token,
    { name, type: "image/png", bytes: png(200, 150, rgb) },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

/** Wait until analysis has gone through every photo. */
async function analysed(member: Member) {
  await expect
    .poll(
      async () => {
        const s = (await api("GET", "/api/photos/analysis", member.token)).json;
        return s.total > 0 && s.analysed === s.total;
      },
      { timeout: 30_000 },
    )
    .toBe(true);
}

/** A fake Ollama that describes every photo the same way; closed after the test. */
async function fakeDescriber(description: object) {
  const server = http.createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      if (req.method !== "POST" || req.url !== "/api/chat") {
        res.writeHead(404).end();
        return;
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(
        JSON.stringify({
          message: { role: "assistant", content: JSON.stringify(description) },
          done_reason: "stop",
          prompt_eval_count: 10,
          eval_count: 5,
        }),
      );
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, close: () => server.close() };
}

async function openPhotos(page: Page) {
  await page.goto("/photos");
  await expect(page.getByRole("heading", { level: 1, name: "Photos" })).toBeVisible();
}

test("a member names the people Homy recognised, finds their photos and merges two", async ({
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

  // Any member can name people.
  const page = await signedIn(browser, ana);
  await openPhotos(page);
  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByRole("button", { name: "Add a name" })).toHaveCount(2);
  await page.getByRole("button", { name: "Add a name" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Name this person" });
  await dialog.getByLabel("Name").fill("Léa");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Named Léa")).toBeVisible();

  // Her photos.
  await page.getByRole("button", { name: "Léa, 2 photos" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Léa" })).toBeVisible();
  await expect(page.getByText("2 photos found")).toBeVisible();
  await page.getByRole("button", { name: "Remove filter: Léa" }).click();

  // Search by name.
  await page.getByRole("searchbox", { name: "Search photos" }).fill("léa");
  await expect(page.getByText("2 photos found")).toBeVisible();
  // The lightbox says who is in the photo.
  await page.getByRole("list").getByRole("button").first().click();
  const lightbox = page.getByRole("dialog");
  await expect(lightbox.getByRole("button", { name: "Léa", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Clear search" }).click();

  // The other person turns out to be Léa too.
  await page.getByRole("tab", { name: "People" }).click();
  await page.getByRole("button", { name: "Someone, 2 photos" }).click();
  await page.getByRole("button", { name: "Same person as…" }).click();
  await page
    .getByRole("dialog", { name: "Same person as" })
    .getByRole("button", { name: "Léa" })
    .click();
  await expect(page.getByText("Merged")).toBeVisible();
  await expect(page.getByRole("heading", { level: 1, name: "Léa" })).toBeVisible();
  await expect(page.getByText("4 photos found")).toBeVisible();
});

test("a provider describes photos; search finds them by what they show, in French too", async ({
  browser,
}) => {
  const { owner } = await household();
  const ollama = await fakeDescriber({
    tags: ["dog", "beach"],
    caption: "A dog running on the beach.",
    document: "none",
  });
  try {
    const r = await api("POST", "/api/ai/providers", owner.token, {
      kind: "ollama",
      base_url: ollama.url,
      model: "test",
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
    await addPhoto(owner, "beach.png", ORANGE);

    // The owner turns tags and captions on in Settings → AI; the photo already there is analysed.
    const page = await signedIn(browser, owner);
    await page.goto("/settings?tab=ai");
    for (const name of ["Things and animals in photos", "Photo descriptions"]) {
      await page.getByRole("combobox", { name }).click();
      await page.getByRole("option", { name: /Ollama/ }).click();
    }
    const analysis = page.locator("section", {
      has: page.getByRole("heading", { name: "Photo analysis" }),
    });
    await expect(analysis.getByText("1 of 1 photos analysed")).toBeVisible();

    await openPhotos(page);
    await page.getByRole("searchbox", { name: "Search photos" }).fill("chien");
    await expect(page.getByText("1 photo found")).toBeVisible();
    await page.getByRole("searchbox", { name: "Search photos" }).fill("running");
    await expect(page.getByText("1 photo found")).toBeVisible();
    await page.getByRole("searchbox", { name: "Search photos" }).fill("cat");
    await expect(page.getByText(/Nothing matches/)).toBeVisible();

    await page.getByRole("searchbox", { name: "Search photos" }).fill("dog");
    await page.getByRole("list").getByRole("button").first().click();
    const lightbox = page.getByRole("dialog");
    await expect(lightbox.getByText("A dog running on the beach.")).toBeVisible();
    await expect(lightbox.getByText("Dog", { exact: true })).toBeVisible();
    await expect(lightbox.getByText("Beach", { exact: true })).toBeVisible();
  } finally {
    ollama.close();
  }
});

test("photos taken together make an event that becomes an album", async ({ browser }) => {
  const { owner } = await household();
  for (const [i, rgb] of [ORANGE, BLUE, [90, 200, 90] as [number, number, number]].entries())
    await addPhoto(owner, `party-${i}.png`, rgb);
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Events" }).click();
  const event = page.getByRole("button", { name: /3 photos/ });
  await expect(event).toBeVisible();
  await event.click();
  await expect(page.getByText("3 photos found")).toBeVisible();
  await page.getByRole("button", { name: "Make an album" }).click();
  await expect(page.getByText(/Album “.+” created/)).toBeVisible();
  // The album is open, with the event's photos.
  await expect(page.getByText("3 photos", { exact: true })).toBeVisible();
  const albums = (await api("GET", "/api/albums", owner.token)).json;
  expect(albums).toHaveLength(1);
  expect(albums[0].photo_count).toBe(3);
});

test("duplicates: keep the best and delete the others", async ({ browser }) => {
  const { owner } = await household();
  // Light on the left, dark on the right; then the same picture smaller; then another one.
  const scene = (x: number, y: number): [number, number, number] =>
    x < 0.5 ? [230, 200 - 100 * y, 120] : [40, 60 + 80 * y, 90];
  const other = (x: number, y: number): [number, number, number] =>
    y < 0.4 ? [70, 120, 220] : [220 * x, 180, 60];
  const add = async (name: string, w: number, h: number, pixel: typeof scene) => {
    const r = await upload(
      "/api/photos",
      owner.token,
      { name, type: "image/png", bytes: pngOf(w, h, pixel) },
      { space: "family" },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  };
  await add("big.png", 240, 180, scene);
  await add("small.png", 120, 90, scene);
  await add("other.png", 240, 180, other);
  await analysed(owner);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Duplicates" }).click();
  await expect(page.getByText("Best", { exact: true })).toHaveCount(1);
  await page.getByRole("button", { name: "Keep the best, delete 1 other" }).click();
  await expect(page.getByText("1 duplicate deleted")).toBeVisible();
  await expect(page.getByText(/No duplicates/)).toBeVisible();
  const left = (await api("GET", "/api/photos", owner.token)).json.items.map(
    (p: { filename: string }) => p.filename,
  );
  expect(left.sort()).toEqual(["big.png", "other.png"]);
});

test("only the owner deletes face data; members see the progress", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await useFaces(owner);
  await addPhoto(owner, "a.png", ORANGE);
  await addPhoto(owner, "b.png", ORANGE);
  await analysed(owner);

  const member = await signedIn(browser, ana);
  await member.goto("/settings?tab=ai");
  const memberSection = member.locator("section", {
    has: member.getByRole("heading", { name: "Photo analysis" }),
  });
  await expect(memberSection.getByText("2 of 2 photos analysed")).toBeVisible();
  await expect(memberSection.getByText("2 faces · 1 person")).toBeVisible();
  await expect(memberSection.getByRole("button", { name: "Delete face data" })).toHaveCount(0);

  const page = await signedIn(browser, owner);
  await page.goto("/settings?tab=ai");
  const section = page.locator("section", {
    has: page.getByRole("heading", { name: "Photo analysis" }),
  });
  await section.getByRole("button", { name: "Delete face data" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete all faces and people?" });
  await dialog.getByRole("button", { name: "Delete face data" }).click();
  await expect(page.getByText("Face data deleted")).toBeVisible();
  expect((await api("GET", "/api/photos/people?hidden=true", owner.token)).json).toEqual([]);
});
