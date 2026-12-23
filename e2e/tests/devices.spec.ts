import { createHash } from "node:crypto";
import { expect, test } from "@playwright/test";
import { API_URL, api, household, png, signedIn } from "./helpers";

/** Back up one photo the way the phone does: a resumable upload, then the asset. */
async function backUp(token: string, device: string, localId: string, bytes: Uint8Array) {
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  const check = await api("POST", `/api/devices/${device}/assets/check`, token, {
    assets: [{ local_id: localId, sha256 }],
  });
  expect(check.json.items[0].status).toBe("new");
  const up = await api("POST", "/api/uploads", token, {
    filename: `${localId}.png`,
    size: bytes.length,
    sha256,
  });
  expect(up.status, JSON.stringify(up.json)).toBe(201);
  const half = Math.floor(bytes.length / 2);
  for (const [offset, part] of [
    [0, bytes.subarray(0, half)],
    [half, bytes.subarray(half)],
  ] as const) {
    const r = await fetch(`${API_URL}/api/uploads/${up.json.id}`, {
      method: "PATCH",
      headers: {
        authorization: `Bearer ${token}`,
        "upload-offset": String(offset),
        "content-type": "application/octet-stream",
      },
      body: part as BodyInit,
    });
    expect(r.status).toBe(200);
  }
  const asset = await api("POST", `/api/devices/${device}/assets`, token, {
    upload_id: up.json.id,
    local_id: localId,
    folder_id: "camera",
  });
  expect(asset.status, JSON.stringify(asset.json)).toBe(201);
  return asset.json;
}

test("see your phones' backups in Settings and forget one", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const phone = await api("POST", "/api/devices", owner.token, {
    name: "Nora's iPhone",
    platform: "ios",
    app_version: "1.0",
  });
  expect(phone.status).toBe(201);
  await api("POST", "/api/devices", ana.token, { name: "Ana's Pixel", platform: "android" });

  // The phone backs up its camera roll to the timeline.
  await api("PUT", `/api/devices/${phone.json.id}/folders`, owner.token, [
    {
      folder_id: "camera",
      name: "Recents",
      enabled: true,
      album_id: null,
      space: "family",
      pattern: null,
      item_count: 1,
    },
  ]);
  await backUp(owner.token, phone.json.id, "IMG_0001", png(200, 120, [30, 140, 90]));
  await api("PATCH", `/api/devices/${phone.json.id}`, owner.token, {
    pending: 0,
    failed: 0,
    synced: true,
  });

  // Only the owner's own phone shows, up to date.
  const page = await signedIn(browser, owner);
  await page.goto("/settings/devices");
  const list = page.getByRole("list", { name: "Phone backup" });
  await expect(list.getByRole("listitem")).toHaveCount(1);
  const row = list.getByRole("listitem").filter({ hasText: "Nora's iPhone" });
  await expect(row.getByText("Up to date")).toBeVisible();
  await expect(row.getByText(/1 item ·/)).toBeVisible();
  await expect(page.getByText("Ana's Pixel")).toHaveCount(0);

  // Forgetting it keeps its photos.
  await row.getByRole("button", { name: "Forget" }).click();
  await expect(page.getByRole("dialog", { name: "Forget Nora's iPhone?" })).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Forget" }).click();
  await expect(page.getByText("Device forgotten")).toBeVisible();
  await expect(page.getByText(/No phone backs up yet/)).toBeVisible();
  const photos = await api("GET", "/api/photos", owner.token);
  expect(photos.json.total).toBe(1);

  // Ana still has hers.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/settings/devices");
  await expect(anaPage.getByText("Ana's Pixel")).toBeVisible();
  await expect(anaPage.getByText("Not started")).toBeVisible();
});

test("a guest has no phone backup", async ({ browser }) => {
  const { owner } = await household();
  const inv = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
    profile: "guest",
  });
  const email = `guest-${Date.now().toString(36)}@e2e.test`;
  const reg = await api("POST", "/api/auth/register", undefined, {
    email,
    name: "Gil",
    password: "correct horse battery",
    invite_code: inv.json.code,
  });
  expect(reg.status).toBe(201);
  const guest = { token: reg.json.token, id: reg.json.user.id, email, name: "Gil" };
  const r = await api("GET", "/api/devices", guest.token);
  expect([403, 404]).toContain(r.status);
  const page = await signedIn(browser, guest);
  await page.goto("/settings");
  const nav = page.getByRole("navigation", { name: "Settings", exact: true });
  await expect(nav.getByRole("link", { name: "Preferences" })).toBeVisible();
  await expect(nav.getByRole("link", { name: "Phone backup" })).toHaveCount(0);
});
