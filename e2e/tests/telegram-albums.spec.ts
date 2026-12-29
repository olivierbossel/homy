import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  api,
  household,
  linkTelegram,
  pngOf,
  sendTelegram,
  signedIn,
  telegramFile,
  telegramSent,
} from "./helpers";
import { expect, test } from "./test";

const page = readFileSync(
  join(
    fileURLToPath(import.meta.url),
    "../../../server/crates/homy-core/tests/fixtures/scan/invoice-photo.jpg",
  ),
);

/** A photo of a Telegram album: the photos sent together share a `media_group_id`. */
const albumPhoto = (fileId: string, group: string, caption = "") => ({
  media_group_id: group,
  caption,
  photo: [{ file_id: fileId, file_size: 10 }],
});

type Item = { mime: string; filename: string; note: string };
const inbox = async (token: string): Promise<Item[]> =>
  (await api("GET", "/api/inbox", token)).json.items;

test("photos of pages sent together on Telegram become one scanned document", async ({
  browser,
}) => {
  // Two albums, each up to 30 s: the server looks for new Telegram bots every 10 s.
  test.slow();
  const { owner } = await household();
  const chat = await linkTelegram(owner, owner);
  await telegramFile("lease-1", page);
  await telegramFile("lease-2", page);
  await sendTelegram(chat, [albumPhoto("lease-1", "a1", "Bail"), albumPhoto("lease-2", "a1")]);

  await expect.poll(() => inbox(owner.token), { timeout: 30_000 }).toHaveLength(1);
  const [item] = await inbox(owner.token);
  expect(item.mime).toBe("application/pdf");
  expect(item.filename).toMatch(/^Scan .*\.pdf$/);
  // One "reading" reply for the album, not one per photo.
  const replies = await telegramSent(chat);
  expect(replies.filter((m) => m.text.startsWith("Got it")).length).toBe(1);

  const ui = await signedIn(browser, owner);
  await ui.goto("/inbox");
  await ui.getByRole("button", { name: /^Scan .*\.pdf/ }).click();
  await expect(ui.getByRole("complementary", { name: "Preview" })).toContainText(
    "Telegram · E2E: Bail",
  );

  // Photos without a page in them stay photos, one item each.
  const sky = pngOf(64, 48, () => [90, 160, 230]);
  await telegramFile("sky-1", sky);
  await telegramFile("sky-2", sky);
  await sendTelegram(chat, [albumPhoto("sky-1", "a2"), albumPhoto("sky-2", "a2")]);
  await expect.poll(async () => (await inbox(owner.token)).length, { timeout: 30_000 }).toBe(3);
});
