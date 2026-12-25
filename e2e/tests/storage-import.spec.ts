import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import { admin, api, household, png, signedIn } from "./helpers";

/** `HOMY_STORAGE_ROOTS` of the e2e API (scripts/start-api.mjs). */
const ROOTS = fileURLToPath(new URL("../.data/storages", import.meta.url));

test("import a photo folder already on a storage, rescan it, then remove the import", async ({
  browser,
}) => {
  const { owner } = await household();
  const adminToken = await admin();
  let r = await api("PATCH", `/api/instance/users/${owner.id}`, adminToken, { is_admin: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);

  // A NAS with an existing photo library, and Homy's own folder next to it.
  const dir = join(ROOTS, `lib-${Date.now().toString(36)}`);
  mkdirSync(join(dir, "photo/2019/summer"), { recursive: true });
  writeFileSync(join(dir, "photo/2019/lake.png"), png(300, 200));
  writeFileSync(join(dir, "photo/2019/summer/beach.png"), png(200, 300));
  writeFileSync(join(dir, "photo/2019/notes.txt"), "not a photo");
  r = await api("POST", "/api/storage/locations", owner.token, {
    name: "Library NAS",
    settings: { kind: "folder", path: dir },
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await expect(page.getByText("No folders imported yet.")).toBeVisible();
  await page.getByRole("button", { name: "Import a folder" }).click();
  const dialog = page.getByRole("dialog", { name: "Import a folder" });
  await expect(dialog.getByRole("combobox", { name: "Storage" })).toHaveText("Library NAS");
  await dialog.getByLabel("Folder", { exact: true }).fill("photo");
  await expect(dialog.getByRole("combobox", { name: "Add to" })).toHaveText("Photos");
  await dialog.getByRole("button", { name: "Import", exact: true }).click();
  await expect(page.getByText("Importing. The first scan has started.")).toBeVisible();

  const card = page.getByTestId("storage-import");
  await expect(card.getByText("Library NAS › photo")).toBeVisible();
  await expect(card.getByTestId("import-status")).toHaveText("Up to date", { timeout: 30_000 });
  await expect(card.getByText(/^2 files ·/)).toBeVisible();
  await expect(card.getByText("Photos · Family")).toBeVisible();

  // The photos show in Photos, read from where they are; nothing was copied.
  await page.goto("/photos");
  await expect(page.getByRole("button", { name: /^Added / })).toHaveCount(2, { timeout: 30_000 });
  expect(existsSync(join(dir, "Homy/shared/Photos"))).toBe(false);

  // A photo added on the NAS shows up after a scan.
  writeFileSync(join(dir, "photo/2019/forest.png"), png(120, 80));
  await page.goto("/household/storage");
  await card.getByRole("button", { name: "Scan now" }).click();
  await expect(card.getByText(/^3 files ·/)).toBeVisible({ timeout: 30_000 });
  await page.goto("/photos");
  await expect(page.getByRole("button", { name: /^Added / })).toHaveCount(3, { timeout: 30_000 });

  // The storage can't be removed while a folder of it is imported.
  r = await api("GET", "/api/storage", owner.token);
  const nas = r.json.locations[0].id;
  expect((await api("DELETE", `/api/storage/locations/${nas}`, owner.token)).status).toBe(409);

  // Removing the import takes the photos out of Homy and leaves the files on the NAS.
  await page.goto("/household/storage");
  await card.getByRole("button", { name: "Remove import" }).click();
  const confirm = page.getByRole("dialog", { name: "Remove this import?" });
  await expect(confirm.getByText("Its 3 items leave Homy.")).toBeVisible();
  await confirm.getByRole("button", { name: "Remove import" }).click();
  await expect(page.getByText("Import removed. The files are still on the storage.")).toBeVisible();
  await expect(page.getByText("No folders imported yet.")).toBeVisible();
  expect(existsSync(join(dir, "photo/2019/lake.png"))).toBe(true);
  expect(existsSync(join(dir, "photo/2019/forest.png"))).toBe(true);
  await page.goto("/photos");
  await expect(page.getByRole("button", { name: /^Added / })).toHaveCount(0);
});

test("@mobile browse the storage to pick the folder to import", async ({ browser }, info) => {
  const { owner } = await household();
  const adminToken = await admin();
  let r = await api("PATCH", `/api/instance/users/${owner.id}`, adminToken, { is_admin: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  const dir = join(ROOTS, `browse-${info.project.name}-${Date.now().toString(36)}`);
  mkdirSync(join(dir, "photo/2019/summer"), { recursive: true });
  mkdirSync(join(dir, "photo/2020"), { recursive: true });
  mkdirSync(join(dir, "Homy"), { recursive: true });
  mkdirSync(join(dir, "@eaDir"), { recursive: true });
  writeFileSync(join(dir, "photo/2019/lake.png"), png(300, 200));
  r = await api("POST", "/api/storage/locations", owner.token, {
    name: "Library NAS",
    settings: { kind: "folder", path: dir },
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await page.getByRole("button", { name: "Import a folder" }).click();
  const dialog = page.getByRole("dialog", { name: "Import a folder" });
  await dialog.getByRole("button", { name: "Browse…" }).click();
  const picker = page.getByRole("dialog", { name: "Choose a folder" });
  const choice = picker.getByTestId("folder-choice");
  await expect(choice).toHaveText("Library NAS (everything)");
  // Homy's own folder can't be imported; system folders aren't shown.
  await expect(picker.getByRole("button", { name: /^Homy Homy's own files/ })).toBeDisabled();
  await expect(picker.getByText("@eaDir")).toHaveCount(0);
  // Nothing to create where Homy only reads.
  await expect(picker.getByRole("button", { name: "New folder" })).toHaveCount(0);

  await picker.getByRole("button", { name: "Open photo" }).click();
  await expect(choice).toHaveText("photo");
  await picker.getByRole("button", { name: "2019", exact: true }).click();
  await expect(choice).toHaveText("photo/2019");
  await picker.getByRole("button", { name: "Open 2019" }).click();
  await expect(picker.getByText("1 file here")).toBeVisible();
  await picker.getByRole("button", { name: "Enclosing folder" }).click();
  await expect(choice).toHaveText("photo");

  // A tap opens: a finger has no double click.
  if (info.project.use.hasTouch) {
    await picker.getByRole("button", { name: "2019", exact: true }).tap();
    await expect(picker.getByRole("button", { name: "summer", exact: true })).toBeVisible();
    await expect(choice).toHaveText("photo/2019");
    await picker.getByRole("button", { name: "Enclosing folder" }).tap();
  }

  // By keyboard: into 2019, back out, in again.
  const row = picker.getByRole("button", { name: "2019", exact: true });
  await row.focus();
  await page.keyboard.press("ArrowDown");
  await expect(picker.getByRole("button", { name: "2020", exact: true })).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(row).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(picker.getByRole("button", { name: "summer", exact: true })).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(row).toBeFocused();
  // From the item's menu.
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Choose this folder" }).click();

  await expect(picker).toBeHidden();
  await expect(dialog.getByLabel("Folder", { exact: true })).toHaveValue("photo/2019");
  // It opens again where it was.
  await dialog.getByRole("button", { name: "Browse…" }).click();
  await expect(choice).toHaveText("photo/2019");
  await page.keyboard.press("Escape");
  await expect(picker).toBeHidden();
  await expect(dialog).toBeVisible();

  await dialog.getByRole("button", { name: "Import", exact: true }).click();
  await expect(
    page.getByTestId("storage-import").getByText("Library NAS › photo/2019"),
  ).toBeVisible();
});
