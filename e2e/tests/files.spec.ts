import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { api, household, png, signedIn, upload } from "./helpers";

/** Entry names of a ZIP, from its central directory. */
function zipNames(buf: Buffer): string[] {
  let eocd = buf.length - 22;
  while (eocd >= 0 && buf.readUInt32LE(eocd) !== 0x06054b50) eocd--;
  expect(eocd, "a ZIP end record").toBeGreaterThanOrEqual(0);
  const count = buf.readUInt16LE(eocd + 10);
  let at = buf.readUInt32LE(eocd + 16);
  const names: string[] = [];
  for (let i = 0; i < count; i++) {
    expect(buf.readUInt32LE(at)).toBe(0x02014b50);
    const n = buf.readUInt16LE(at + 28);
    const extra = buf.readUInt16LE(at + 30);
    const comment = buf.readUInt16LE(at + 32);
    names.push(buf.subarray(at + 46, at + 46 + n).toString("utf8"));
    at += 46 + n + extra + comment;
  }
  return names.sort();
}

test("browse the household's files as folders and download one as a ZIP", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  let r = await upload(
    "/api/photos",
    owner.token,
    { name: "garden.png", type: "image/png", bytes: png(320, 240) },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  r = await upload(
    "/api/documents",
    owner.token,
    { name: "lease.txt", type: "text/plain", bytes: "the lease" },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  r = await upload(
    "/api/documents",
    ana.token,
    { name: "diary.txt", type: "text/plain", bytes: "dear diary" },
    { space: "mine" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);

  const now = new Date();
  const year = String(now.getUTCFullYear());
  const month = String(now.getUTCMonth() + 1).padStart(2, "0");

  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: "Files" }).first().click();
  await expect(page.getByRole("heading", { name: "Files" })).toBeVisible();
  const list = page.getByTestId("files-list");
  await expect(list.getByRole("button", { name: /^Photos/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /^Documents/ })).toBeVisible();

  // Down to the month the photo was added.
  await list.getByRole("button", { name: /^Photos/ }).click();
  await list.getByRole("button", { name: /^Family/ }).click();
  await list.getByRole("button", { name: new RegExp(`^${year}`) }).click();
  await list.getByRole("button", { name: new RegExp(`^${month}`) }).click();
  await expect(page).toHaveURL(/path=Photos/);
  await list.getByRole("button", { name: /garden\.png/ }).click();
  const dialog = page.getByRole("dialog", { name: "garden.png" });
  await expect(dialog.getByText(/Homy server/)).toBeVisible();
  await expect(dialog.locator("img")).toBeVisible();
  await page.keyboard.press("Escape");

  // Back up through the breadcrumb, then the whole Family photo folder as a ZIP.
  await page
    .getByRole("navigation", { name: "Folder" })
    .getByRole("button", { name: "Family" })
    .click();
  await expect(list.getByRole("button", { name: new RegExp(`^${year}`) })).toBeVisible();
  const [zip] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Download folder" }).click(),
  ]);
  expect(zip.suggestedFilename()).toBe("Family.zip");
  const bytes = readFileSync((await zip.path()) as string);
  expect(zipNames(bytes)).toEqual([`Family/${year}/${month}/garden.png`]);

  // The owner doesn't see Ana's private space.
  await page.goto("/files?path=Documents");
  await expect(list.getByRole("button", { name: /^Family/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /^Ana/ })).toHaveCount(0);

  // Ana sees the Family space and her own, and downloads everything she can see.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/files?path=Documents");
  const anaList = anaPage.getByTestId("files-list");
  await expect(anaList.getByRole("button", { name: /^Family/ })).toBeVisible();
  await anaList.getByRole("button", { name: /^Ana/ }).click();
  await expect(anaList.getByRole("button", { name: /diary\.txt/ })).toBeVisible();
  await anaPage.goto("/files");
  const [all] = await Promise.all([
    anaPage.waitForEvent("download"),
    anaPage.getByRole("button", { name: "Download everything" }).click(),
  ]);
  expect(all.suggestedFilename()).toBe("Homy.zip");
  expect(zipNames(readFileSync((await all.path()) as string))).toEqual([
    "Documents/Ana/diary.txt",
    "Documents/Family/lease.txt",
    `Photos/Family/${year}/${month}/garden.png`,
  ]);
});

test("guests have no Files view", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Sam" }]);
  const [sam] = members;
  const r = await api("PATCH", `/api/households/current/members/${sam.id}/policy`, owner.token, {
    profile: "guest",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  expect((await api("GET", "/api/files/tree", sam.token)).status).toBe(403);
  const page = await signedIn(browser, sam);
  await page.goto("/files");
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole("link", { name: "Files" })).toHaveCount(0);
});
