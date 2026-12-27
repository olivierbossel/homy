// Helpers shared by the photo end-to-end tests.
import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page } from "@playwright/test";
import { admin, api, type Member, pageOption, png, upload } from "./helpers";

export const ORANGE: [number, number, number] = [220, 140, 60];
export const BLUE: [number, number, number] = [60, 140, 220];

/**
 * The fake face models of `fixtures/models` (one face per photo, the same person for the same
 * colour), downloaded once by the installation admin. Tests run in parallel: a download already
 * under way answers 409.
 */
export async function testFacesReady(model: "test-faces" | "test-faces-2" = "test-faces") {
  const token = await admin();
  const r = await api("PUT", `/api/instance/models/${model}`, token);
  expect([202, 409], JSON.stringify(r.json)).toContain(r.status);
  await expect
    .poll(async () => {
      const list = (await api("GET", "/api/instance/models", token)).json.models;
      return list.find((m: { id: string }) => m.id === model).status;
    })
    .toBe("ready");
}

export async function useFaces(owner: Member) {
  await testFacesReady();
  const r = await api("PUT", "/api/ai/capabilities/faces", owner.token, {
    source: "local",
    model_id: "test-faces",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
}

export async function addPhoto(member: Member, name: string, rgb: [number, number, number]) {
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
export async function analysed(member: Member) {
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
export async function fakeDescriber(description: object) {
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

export async function openPhotos(page: Page) {
  await page.goto("/photos");
  await expect(page.getByRole("heading", { level: 1, name: "Photos" })).toBeVisible();
}

/** The Photos section of Settings (mine) or of Household settings. */
export const photoSettingsSection = (page: Page) =>
  page.locator("section", { has: page.getByRole("heading", { level: 2, name: "Photos" }) });

/**
 * Open Photos settings: my preferences (through Options on the Photos page) or the household's
 * settings (Household settings → Photos). Back on the Photos page with `openPhotos`.
 */
export async function openPhotoSettings(page: Page, tab: "For me" | "Household" = "For me") {
  if (tab === "For me") {
    await pageOption(page, "Photos settings");
    await expect(page).toHaveURL(/\/settings\/photos$/);
  } else {
    await page.goto("/household/photos");
    await expect(page).toHaveURL(/\/household\/photos$/);
  }
  const section = photoSettingsSection(page);
  await expect(section).toBeVisible();
  return section;
}
