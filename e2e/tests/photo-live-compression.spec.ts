import { execFileSync } from "node:child_process";
import { readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { api, household, png, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

/** A lossless 2-second clip: compressing it saves a lot. `null` without ffmpeg. */
function losslessMov(): Buffer | null {
  const out = join(tmpdir(), `homy-e2e-live-${Date.now().toString(36)}.mov`);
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
      "-qp",
      "0",
      "-pix_fmt",
      "yuv444p",
      out,
    ]);
    return readFileSync(out);
  } catch {
    return null;
  } finally {
    rmSync(out, { force: true });
  }
}

test("compressing a Live Photo compresses its motion too, and it still plays", async ({
  browser,
}) => {
  const motion = losslessMov();
  test.skip(!motion, "needs ffmpeg");
  if (!motion) return;
  const { owner } = await household();
  const still = await upload(
    "/api/photos",
    owner.token,
    { name: "IMG_0077.png", type: "image/png", bytes: png(320, 240) },
    { space: "family" },
  );
  expect(still.status, JSON.stringify(still.json)).toBe(201);
  const id = still.json.id as string;
  const live = await upload(`/api/photos/${id}/motion`, owner.token, {
    name: "IMG_0077.MOV",
    type: "video/quicktime",
    bytes: motion,
  });
  expect(live.status, JSON.stringify(live.json)).toBe(200);

  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  const tile = page.getByRole("button", { name: /Live Photo, Family/ });
  await expect(tile).toBeVisible();
  await tile.click({ button: "right" });
  await page.getByRole("menu").getByRole("menuitem", { name: "Compress" }).click();
  await page.getByRole("button", { name: "Compress and replace" }).click();

  // The motion was most of the photo: what was saved is more than half of it.
  await expect
    .poll(async () => (await api("GET", "/api/photos/compression", owner.token)).json.saved_bytes, {
      timeout: 30_000,
    })
    .toBeGreaterThan(motion.length / 2);

  await page.reload();
  await page.getByRole("button", { name: /Live Photo, Family/ }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Play the Live Photo" })).toBeEnabled({
    timeout: 20_000,
  });
  const src = await dialog.locator("video").getAttribute("src");
  const part = await page.request.get(src ?? "", { headers: { range: "bytes=0-99" } });
  expect(part.status()).toBe(206);
});
