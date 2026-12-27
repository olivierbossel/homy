import { existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { admin, api, household, PASSWORD, png, signedIn } from "./helpers";
import { expect, test } from "./test";

/** `HOMY_STORAGE_ROOTS` of the e2e API (scripts/start-api.mjs). */
const ROOTS = fileURLToPath(new URL("../.data/storages", import.meta.url));

test("connect a folder, send photos there and still see them", async ({ browser }) => {
  const { owner } = await household();
  // Folders on the server are for installation admins.
  const adminToken = await admin();
  const r = await api("PATCH", `/api/instance/users/${owner.id}`, adminToken, { is_admin: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  const dir = join(ROOTS, `nas-${Date.now().toString(36)}`);
  mkdirSync(dir, { recursive: true });

  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await expect(page.getByText("Files are kept on the Homy server.")).toBeVisible();
  await page.getByRole("button", { name: "Add storage" }).click();
  const dialog = page.getByRole("dialog", { name: "Add storage" });
  await dialog.getByRole("button", { name: "Server folder" }).click();
  await dialog.getByLabel("Name").fill("Basement NAS");
  await dialog.getByLabel("Folder", { exact: true }).fill(dir);
  await dialog.getByRole("button", { name: "Test connection" }).click();
  await expect(page.getByText("Connection works")).toBeVisible();
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText("“Basement NAS” is connected")).toBeVisible();
  await expect(page.getByText("Basement NAS", { exact: true })).toBeVisible();
  await expect(page.getByTestId("storage-status")).toHaveText("Connected");

  // Photos go to the NAS from now on.
  await page.getByLabel("Photos").click();
  await page.getByRole("option", { name: "Basement NAS" }).click();
  await expect(page.getByText("New files go to Basement NAS.")).toBeVisible();
  await expect(page.getByText("Files already stored stay where they are.")).toBeVisible();

  await page.goto("/photos");
  await page.locator('input[type=file][accept*="image/jpeg"]').setInputFiles({
    name: "garden.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(320, 240)),
  });
  await expect(page.getByText("1 photo added")).toBeVisible();

  // It is hers, so it lands in her own readable folder: <name>/Photos/<year>/<month>/garden.png.
  const now = new Date();
  const month = join(
    dir,
    "Homy",
    owner.name,
    "Photos",
    String(now.getUTCFullYear()),
    String(now.getUTCMonth() + 1).padStart(2, "0"),
  );
  await expect.poll(() => existsSync(join(month, "garden.png")), { timeout: 30_000 }).toBe(true);
  // Thumbnails stay on the Homy server.
  expect(readdirSync(join(dir, "Homy"))).toEqual([owner.name]);

  // The app still shows it, from the NAS.
  await page.reload();
  const thumb = page.getByRole("button", { name: /^Added / });
  await thumb.click();
  await expect(page.getByRole("dialog").locator("img")).toBeVisible();
  await expect(page.getByRole("dialog").getByText("320 × 240")).toBeVisible();

  await page.goto("/household/storage");
  await expect(page.getByText("1 file ·")).toBeVisible();
  // It can't go while files are on it: first move them off.
  await page.getByRole("button", { name: "Remove" }).click();
  const remove = page.getByRole("dialog", { name: "Remove “Basement NAS”?" });
  await remove.getByRole("button", { name: "Move files off" }).click();
  await expect(page.getByText("Moving the files off “Basement NAS”")).toBeVisible();
  await expect.poll(() => existsSync(join(month, "garden.png")), { timeout: 30_000 }).toBe(false);
  await expect(page.getByText("0 files ·")).toBeVisible({ timeout: 15_000 });
  await page.getByRole("button", { name: "Remove" }).click();
  await remove.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByText("Storage removed")).toBeVisible();
  await expect(page.getByText("Files are kept on the Homy server.")).toBeVisible();
});

test("a storage that doesn't answer isn't saved", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await page.getByRole("button", { name: "Add storage" }).click();
  const dialog = page.getByRole("dialog", { name: "Add storage" });
  // Owners who aren't installation admins can't connect server folders.
  await expect(dialog.getByRole("button", { name: "Server folder" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "WebDAV" }).click();
  await dialog.getByLabel("Address").fill("http://127.0.0.1:9/dav");
  await dialog.getByLabel("User").fill("homy");
  await dialog.getByLabel("Password").fill("secret");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(/^Couldn't connect/)).toBeVisible();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(page.getByText("Files are kept on the Homy server.")).toBeVisible();
});

test("members don't manage storage", async ({ browser }) => {
  const { members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, members[0]);
  await page.goto("/household");
  const nav = page.getByRole("navigation", { name: "Household settings" });
  await expect(nav.getByRole("link", { name: "Members" })).toBeVisible();
  await expect(nav.getByRole("link", { name: "Storage" })).toHaveCount(0);
  expect((await api("GET", "/api/storage", members[0].token)).status).toBe(403);
});

test("an encrypted storage keeps only .age files, and the key can be exported", async ({
  browser,
}) => {
  const { owner } = await household();
  await api("PATCH", `/api/instance/users/${owner.id}`, await admin(), { is_admin: true });
  const dir = join(ROOTS, `vault-${Date.now().toString(36)}`);
  mkdirSync(dir, { recursive: true });

  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await page.getByRole("button", { name: "Add storage" }).click();
  const dialog = page.getByRole("dialog", { name: "Add storage" });
  await dialog.getByRole("button", { name: "Server folder" }).click();
  await dialog.getByLabel("Name").fill("Vault");
  await dialog.getByLabel("Folder", { exact: true }).fill(dir);
  await dialog.getByLabel("Encrypt files on this storage").click();
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText("“Vault” is connected")).toBeVisible();
  await expect(page.getByText("Encrypted", { exact: true })).toBeVisible();
  await page.getByLabel("Everything else").click();
  await page.getByRole("option", { name: "Vault" }).click();
  await expect(page.getByText("New files go to Vault.")).toBeVisible();

  await page.goto("/photos");
  await page.locator('input[type=file][accept*="image/jpeg"]').setInputFiles({
    name: "secret.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(200, 100)),
  });
  await expect(page.getByText("1 photo added")).toBeVisible();
  const now = new Date();
  const file = join(
    dir,
    "Homy",
    owner.name,
    "Photos",
    String(now.getUTCFullYear()),
    String(now.getUTCMonth() + 1).padStart(2, "0"),
    "secret.png.age",
  );
  await expect.poll(() => existsSync(file), { timeout: 30_000 }).toBe(true);
  expect(readFileSync(file).subarray(0, 21).toString()).toBe("age-encryption.org/v1");
  await page.reload();
  await page.getByRole("button", { name: /^Added / }).click();
  await expect(page.getByRole("dialog").getByText("200 × 100")).toBeVisible();
  await expect(page.getByRole("dialog").locator("img")).toBeVisible();

  // The key, after the password.
  await page.goto("/household/storage");
  await page.getByRole("button", { name: "Export key" }).click();
  const exp = page.getByRole("dialog", { name: "Export the key of “Vault”" });
  await exp.getByLabel("Your password").fill(PASSWORD);
  await exp.getByRole("button", { name: "Show the key" }).click();
  await expect(exp.getByRole("textbox", { name: "Export key" })).toHaveValue(/^AGE-SECRET-KEY-1/);

  // Private spaces can be encrypted too.
  await page.keyboard.press("Escape");
  await page.getByLabel("Encrypt members' private files").click();
  await expect(page.getByText("Private files are encrypted")).toBeVisible();
  expect((await api("GET", "/api/storage", owner.token)).json.encrypt_private).toBe(true);
});

test("pick the server folder and make Homy's folder in the explorer", async ({ browser }) => {
  const { owner } = await household();
  const adminToken = await admin();
  const r = await api("PATCH", `/api/instance/users/${owner.id}`, adminToken, { is_admin: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  const name = `pick-${Date.now().toString(36)}`;
  mkdirSync(join(ROOTS, name, "Backups"), { recursive: true });

  const page = await signedIn(browser, owner);
  await page.goto("/household/storage");
  await page.getByRole("button", { name: "Add storage" }).click();
  const dialog = page.getByRole("dialog", { name: "Add storage" });
  await dialog.getByRole("button", { name: "Server folder" }).click();
  await dialog.getByLabel("Name").fill("Basement NAS");
  const browse = dialog.getByRole("button", { name: "Browse…" });
  // No storage to look into yet.
  await expect(browse.nth(1)).toBeDisabled();

  await browse.first().click();
  const picker = page.getByRole("dialog", { name: "Choose a folder" });
  await expect(picker.getByTestId("folder-choice")).toHaveText("Pick a folder");
  await picker.getByRole("button", { name: /^Open .*storages$/ }).click();
  await picker.getByRole("button", { name, exact: true }).click();
  await picker.getByRole("button", { name: "Choose this folder" }).click();
  await expect(dialog.getByLabel("Folder", { exact: true })).toHaveValue(
    new RegExp(`/storages/${name}$`),
  );

  await browse.nth(1).click();
  await picker.getByRole("button", { name: "Open Backups" }).click();
  await picker.getByRole("button", { name: "New folder" }).click();
  const naming = picker.getByLabel("Name of the new folder");
  await naming.press("Escape");
  await expect(naming).toBeHidden();
  await expect(picker).toBeVisible();
  await picker.getByRole("button", { name: "New folder" }).click();
  await naming.fill("Homy files");
  await naming.press("Enter");
  await expect(picker.getByTestId("folder-choice")).toHaveText("Backups/Homy files");
  expect(existsSync(join(ROOTS, name, "Backups/Homy files"))).toBe(true);
  await picker.getByRole("button", { name: "Choose this folder" }).click();
  await expect(dialog.getByLabel("Folder on the storage")).toHaveValue("Backups/Homy files");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText("“Basement NAS” is connected")).toBeVisible();
});
