import { api, household, signedIn, upload } from "./helpers";
import { expect, type Locator, type Page, test } from "./test";

/** Put a file in a Files folder through the API. */
async function put(token: string, folder: string, name: string, bytes = "hello") {
  const r = await upload(
    "/api/files/upload",
    token,
    { name, type: "text/plain", bytes },
    { path: folder, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const option = (page: Page, pane: "1" | "2", name: string) =>
  page.getByTestId(`files-pane-${pane}`).getByRole("option", { name: new RegExp(`^${name}`) });

/** Select an item without opening it: a plain click opens. Starts Select mode. */
const select = async (item: Locator) => {
  if ((await item.getAttribute("aria-selected")) !== "true")
    await item.click({ modifiers: ["ControlOrMeta"] });
};

/** Go up the first pane's breadcrumb (the page stays, and so does the clipboard). */
const crumb = (page: Page, name: string) =>
  page
    .getByRole("navigation", { name: "Folder", exact: true })
    .first()
    .getByRole("button", { name, exact: true })
    .first()
    .click();

test("make folders, upload, rename, copy, cut and paste, and undo a delete", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const { owner } = await household([]);
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  const pane = page.getByTestId("files-pane-1");
  await expect(pane.getByText("This folder is empty.")).toBeVisible();

  // A new folder, from the Add menu.
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await page.getByRole("menuitem", { name: "New folder" }).click();
  const name = page.getByRole("textbox", { name: "Folder name" });
  await name.fill("Plans");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(option(page, "1", "Plans")).toBeVisible();

  // Files uploaded into it.
  await option(page, "1", "Plans").click();
  await page.getByRole("button", { name: "Add", exact: true }).click();
  const [chooser] = await Promise.all([
    page.waitForEvent("filechooser"),
    page.getByRole("menuitem", { name: "Upload files…" }).click(),
  ]);
  await chooser.setFiles([
    { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("my notes") },
  ]);
  await expect(option(page, "1", "notes\\.txt")).toBeVisible();

  // F2 renames.
  await select(option(page, "1", "notes\\.txt"));
  await pane.focus();
  await page.keyboard.press("F2");
  const rename = page.getByRole("textbox", { name: "New name" });
  await rename.fill("draft.txt");
  await page.getByRole("button", { name: "Rename" }).click();
  await expect(option(page, "1", "draft\\.txt")).toBeVisible();

  // Copied to the enclosing folder.
  await select(option(page, "1", "draft\\.txt"));
  await pane.focus();
  await page.keyboard.press("ControlOrMeta+c");
  await expect(page.getByText("1 item to copy")).toBeVisible();
  await crumb(page, "Family");
  await expect(option(page, "1", "Plans")).toBeVisible();
  await pane.focus();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(option(page, "1", "draft\\.txt")).toBeVisible();

  // Esc stops selecting: a click opens again.
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Done" })).toHaveCount(0);

  // Cut from the context menu, pasted in Mine: it leaves Family.
  await option(page, "1", "draft\\.txt").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Cut" }).click();
  await crumb(page, "Files");
  await option(page, "1", "Mine").click();
  await expect(pane.getByText("This folder is empty.")).toBeVisible();
  await pane.focus();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(option(page, "1", "draft\\.txt")).toBeVisible();
  const family = await api("GET", "/api/files/tree?path=shared/Files", owner.token);
  expect(family.json.files).toEqual([]);

  // Delete puts it in the Trash; Undo brings it back.
  await select(option(page, "1", "draft\\.txt"));
  await pane.focus();
  await page.keyboard.press("Delete");
  await expect(option(page, "1", "draft\\.txt")).toHaveCount(0);
  await page
    .locator("[data-sonner-toast]")
    .filter({ hasText: "1 item moved to the Trash" })
    .getByRole("button", { name: "Undo" })
    .click();
  await expect(option(page, "1", "draft\\.txt")).toBeVisible();

  // Deleted again, it is restored from the Trash.
  await option(page, "1", "draft\\.txt").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to Trash" }).click();
  await expect(option(page, "1", "draft\\.txt")).toHaveCount(0);
  await page
    .getByRole("navigation", { name: "Folders" })
    .getByRole("button", { name: "Trash" })
    .click();
  const trash = page.getByTestId("files-trash");
  await expect(trash.getByText("draft.txt")).toBeVisible();
  await expect(trash.getByText("From Mine")).toBeVisible();
  await trash.getByText("draft.txt").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Restore" }).click();
  await expect(trash.getByText("The Trash is empty.")).toBeVisible();
  await page.getByRole("button", { name: "Back to files" }).click();
  await expect(option(page, "1", "draft\\.txt")).toBeVisible();
});

test("drag between panes moves, and a name already taken asks first", async ({ browser }) => {
  const { owner } = await household([]);
  const r = await api("POST", "/api/files/folders", owner.token, {
    parent: "shared/Files",
    name: "Plans",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  await put(owner.token, "shared/Files", "a.txt", "first");
  await put(owner.token, "shared/Files", "b.txt");
  await put(owner.token, "shared/Files/Plans", "a.txt", "second");

  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files&path2=shared/Files/Plans&split=side");
  await option(page, "1", "b\\.txt").dragTo(page.getByTestId("files-pane-2"));
  await expect(option(page, "2", "b\\.txt")).toBeVisible();
  await expect(option(page, "1", "b\\.txt")).toHaveCount(0);

  await option(page, "1", "a\\.txt").dragTo(page.getByTestId("files-pane-2"));
  const dialog = page.getByRole("dialog", { name: "A name is already taken" });
  await expect(dialog.getByText("a.txt")).toBeVisible();
  await dialog.getByRole("button", { name: "Keep both" }).click();
  await expect(option(page, "2", "a \\(2\\)\\.txt")).toBeVisible();
  await expect(option(page, "2", "a\\.txt")).toBeVisible();

  // Dropped on a space, it goes in its files.
  await page.goto("/files?path=shared/Files/Plans&path2=&split=side");
  await option(page, "1", "b\\.txt").dragTo(option(page, "2", "Mine"));
  await expect(option(page, "1", "b\\.txt")).toHaveCount(0);
  await option(page, "2", "Mine").click();
  await expect(option(page, "2", "b\\.txt")).toBeVisible();
});

test("a member who only reads a space can copy from it, not change it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  const space = await api("POST", "/api/spaces", owner.token, {
    name: "Parents",
    members: [{ user_id: ana.id, role: "read" }],
  });
  expect(space.status, JSON.stringify(space.json)).toBe(201);
  await put(owner.token, "spaces/Parents/Files", "will.txt", "the will");

  const page = await signedIn(browser, ana);
  await page.goto("/files?path=spaces/Parents/Files");
  await expect(option(page, "1", "will\\.txt")).toBeVisible();
  await expect(page.getByRole("button", { name: "Add", exact: true })).toHaveCount(0);
  await option(page, "1", "will\\.txt").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Copy" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Cut" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Move to Trash" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Rename" })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Copy" }).click();
  // Pasted in her own Files.
  await crumb(page, "Files");
  await option(page, "1", "Mine").click();
  await expect(page.getByTestId("files-pane-1").getByText("This folder is empty.")).toBeVisible();
  await page.getByTestId("files-pane-1").focus();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(option(page, "1", "will\\.txt")).toBeVisible();
  // The server refuses a change anyway.
  const del = await api("POST", "/api/files/delete", ana.token, {
    paths: ["spaces/Parents/Files/will.txt"],
  });
  expect(del.status).toBe(403);
});

/** Hold a finger on an item until its menu opens. */
async function longPress(target: Locator) {
  const box = await target.boundingBox();
  if (!box) throw new Error("nothing to press");
  const at = {
    bubbles: true,
    pointerType: "touch",
    isPrimary: true,
    button: 0,
    clientX: box.x + box.width / 2,
    clientY: box.y + box.height / 2,
  };
  await target.dispatchEvent("pointerdown", at);
  await target.page().waitForTimeout(900);
  await target.dispatchEvent("pointerup", at);
}

test("on a phone, a long press offers a file's actions @mobile", async ({ browser }) => {
  const { owner } = await household([]);
  await put(owner.token, "shared/Files", "list.txt");
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  const file = option(page, "1", "list\\.txt");
  await longPress(file);
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem", { name: "Copy" })).toBeVisible();
  await menu.getByRole("menuitem", { name: "Move to Trash" }).click();
  await expect(file).toHaveCount(0);
  await page.locator("[data-sonner-toast]").getByRole("button", { name: "Undo" }).click();
  await expect(file).toBeVisible();
});

test("Cmd+click starts selecting, Shift+click takes everything in between", async ({ browser }) => {
  const { owner } = await household([]);
  const r = await api("POST", "/api/files/folders", owner.token, {
    parent: "shared/Files",
    name: "Plans",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const names = ["a", "b", "c", "d", "e", "f"];
  for (const n of names) await put(owner.token, "shared/Files", `${n}.txt`);
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  const at = (n: string) => option(page, "1", `${n}\\.txt`);
  const picked = page.getByTestId("files-pane-1").locator("[role=option][aria-selected=true]");
  const done = page.getByRole("button", { name: "Done" });

  // Shift + click adds the range, forwards then backwards, and keeps what was picked.
  await at("a").click({ modifiers: ["ControlOrMeta"] });
  await expect(done).toBeVisible();
  await at("c").click();
  await at("d").click({ modifiers: ["Shift"] });
  await expect(picked).toHaveText([/^a\.txt/, /^c\.txt/, /^d\.txt/]);
  // Another Shift + click moves the end of the range, back or further.
  await at("f").click({ modifiers: ["Shift"] });
  await expect(picked).toHaveCount(5);
  await at("d").click({ modifiers: ["Shift"] });
  await expect(picked).toHaveText([/^a\.txt/, /^c\.txt/, /^d\.txt/]);
  await at("f").click();
  await at("e").click({ modifiers: ["Shift"] });
  await expect(picked).toHaveCount(5);
  // A click drops one, and a folder is picked, not opened.
  await at("a").click();
  await option(page, "1", "Plans").click();
  await expect(picked).toHaveText([/^Plans/, /^c\.txt/, /^d\.txt/, /^e\.txt/, /^f\.txt/]);
  await option(page, "1", "Plans").click();

  // Dragged together while selecting; the one left out stays.
  await at("c").dragTo(option(page, "1", "Plans"));
  await expect(at("c")).toHaveCount(0);
  await expect(at("f")).toHaveCount(0);
  await expect(at("a")).toBeVisible();
  await page.getByTestId("files-pane-1").focus();
  await page.keyboard.press("Escape");
  await expect(done).toHaveCount(0);
  await option(page, "1", "Plans").click();
  for (const n of ["c", "d", "e", "f"]) await expect(at(n)).toBeVisible();
});

test("several items are picked in the Trash with Cmd and Shift", async ({ browser }) => {
  const { owner } = await household([]);
  const names = ["a", "b", "c", "d"];
  for (const n of names) await put(owner.token, "shared/Files", `${n}.txt`);
  const r = await api("POST", "/api/files/delete", owner.token, {
    paths: names.map((n) => `shared/Files/${n}.txt`),
  });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  const page = await signedIn(browser, owner);
  await page.goto("/files?trash=true");
  const trash = page.getByTestId("files-trash");
  const rows = trash.getByRole("listitem");
  const ticked = trash.getByRole("checkbox", { checked: true });
  await expect(rows).toHaveCount(4);

  // A plain click on a row does nothing until something is picked.
  await rows
    .nth(0)
    .getByText(/\.txt$/)
    .click();
  await expect(ticked).toHaveCount(0);
  await rows
    .nth(0)
    .getByText(/\.txt$/)
    .click({ modifiers: ["ControlOrMeta"] });
  await rows
    .nth(2)
    .getByText(/\.txt$/)
    .click({ modifiers: ["Shift"] });
  await expect(ticked).toHaveCount(3);
  await rows
    .nth(1)
    .getByText(/\.txt$/)
    .click({ modifiers: ["Shift"] });
  await expect(ticked).toHaveCount(2);
  await page.keyboard.press("Escape");
  await expect(ticked).toHaveCount(0);

  // The boxes do the same.
  await rows.nth(3).getByRole("checkbox").click();
  await rows
    .nth(1)
    .getByRole("checkbox")
    .click({ modifiers: ["Shift"] });
  await expect(ticked).toHaveCount(3);
  await rows
    .nth(2)
    .getByText(/\.txt$/)
    .click();
  await expect(ticked).toHaveCount(2);
  await page.getByRole("button", { name: "Restore 2" }).click();
  await expect(rows).toHaveCount(2);
});
