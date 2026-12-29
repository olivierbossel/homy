import type { Browser, Page } from "@playwright/test";
import { pageAround, smallControls } from "./comfort";
import { API_URL, api, household, type Member, signedIn, toggleSpace, upload } from "./helpers";
import { expect, test } from "./test";

const FOLDER = "shared/Files";

async function put(who: Member, name: string, bytes: string, folder = FOLDER) {
  const r = await upload(
    "/api/files/upload",
    who.token,
    { name, type: "text/plain", bytes },
    { path: folder, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

/** What a file of the folder holds on the server. */
async function held(who: Member, name: string, folder = FOLDER) {
  const tree = await api("GET", `/api/files/tree?path=${encodeURIComponent(folder)}`, who.token);
  const file = tree.json.files.find((f: { name: string }) => f.name === name);
  if (!file) return null;
  const r = await fetch(`${API_URL}/api/files/${file.id}/content`, {
    headers: { authorization: `Bearer ${who.token}` },
  });
  return r.text();
}

const editor = (page: Page) => page.getByTestId("file-editor");
const content = (page: Page) => editor(page).getByRole("textbox", { name: /^Content of/ });
const save = (page: Page) => editor(page).getByRole("button", { name: "Save", exact: true });
const file = (page: Page, name: string) =>
  page.getByTestId("files-pane-1").getByRole("option", { name: new RegExp(`^${name}`) });

async function openFolder(browser: Browser, who: Member, options = {}) {
  const page = await signedIn(browser, who, options);
  await page.goto(`/files?path=${FOLDER}`);
  return page;
}

async function edit(page: Page, name: string) {
  await file(page, name).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(editor(page)).toBeVisible();
}

test("a note is written, previewed, saved, and its first version comes back", async ({
  browser,
}) => {
  const { owner } = await household();
  await put(owner, "holidays.md", "# Holidays\n\n- [ ] tent\n");
  const page = await openFolder(browser, owner);

  // Quick Look shows it as a page, and offers to edit it.
  await file(page, "holidays.md").dblclick();
  const look = page.getByRole("dialog");
  await expect(look.getByRole("heading", { name: "Holidays", level: 1 })).toBeVisible();
  await look.getByRole("button", { name: "Edit", exact: true }).click();

  await expect(content(page)).toBeFocused();
  await expect(save(page)).toBeDisabled();
  await expect.poll(() => pageAround(page, "file-editor")).toBeGreaterThanOrEqual(40);
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.type("two bikes");
  await editor(page).getByRole("button", { name: "Bold" }).click();
  await page.keyboard.type("and a map");
  await expect(editor(page).locator(".markdown strong")).toHaveText("and a map");
  await expect(editor(page).getByText("Unsaved changes")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  await save(page).click();
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  expect(await held(owner, "holidays.md")).toBe("# Holidays\n\n- [ ] tent\ntwo bikes**and a map**");

  // Its versions: see the original, bring it back; the editor shows it.
  await editor(page)
    .getByRole("button", { name: /^Actions for/ })
    .click();
  await page.getByRole("menuitem", { name: "Versions" }).click();
  const versions = page.getByTestId("file-versions");
  await versions.getByRole("button", { name: /Original/ }).click();
  await expect(versions.getByRole("heading", { name: "Holidays", level: 1 })).toBeVisible();
  await expect(versions.getByText("two bikes")).toHaveCount(0);
  await versions.getByRole("button", { name: "Restore this version" }).click();
  await expect(versions).toHaveCount(0);
  await expect(content(page)).not.toContainText("two bikes");
  expect(await held(owner, "holidays.md")).toBe("# Holidays\n\n- [ ] tent\n");

  // Closing goes back to where it was opened, which shows the file as it is now.
  await editor(page).getByRole("button", { name: "Close the editor" }).click();
  await expect(editor(page)).toHaveCount(0);
  await expect(look.getByText("tent")).toBeVisible();
});

test("code is edited with the keyboard alone, and closing asks about changes", async ({
  browser,
}) => {
  const { owner } = await household();
  await put(owner, "app.tsx", "const a = 1;\r\n");
  const page = await openFolder(browser, owner);
  await expect(file(page, "app.tsx")).toBeVisible();
  await page.getByTestId("files-pane-1").focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  const look = page.getByRole("dialog");
  await look.getByRole("button", { name: "Edit", exact: true }).press("Enter");

  await expect(content(page)).toBeFocused();
  await expect(editor(page).locator(".cm-lineNumbers")).toBeVisible();
  // Space writes a space, though it closes Quick Look underneath.
  await page.keyboard.type("// one two ");
  await page.keyboard.press("ControlOrMeta+s");
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  expect(await held(owner, "app.tsx")).toBe("// one two const a = 1;\r\n");

  // Tab leaves the text instead of being caught in it.
  await page.keyboard.press("Tab");
  await expect(content(page)).not.toBeFocused();
  await content(page).focus();

  // Find: Esc closes the search bar, then the editor.
  await page.keyboard.press("ControlOrMeta+f");
  await expect(editor(page).getByRole("textbox", { name: "Find" })).toBeFocused();
  expect(await smallControls(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(editor(page).getByRole("textbox", { name: "Find" })).toHaveCount(0);
  await page.keyboard.type("x");
  await page.keyboard.press("Escape");
  const ask = page.getByRole("dialog", { name: "Close without saving?" });
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Keep editing" }).press("Enter");
  await expect(content(page)).toContainText("x");
  await page.keyboard.press("Escape");
  await ask.getByRole("button", { name: "Don’t save" }).press("Enter");
  await expect(editor(page)).toHaveCount(0);
  expect(await held(owner, "app.tsx")).toBe("// one two const a = 1;\r\n");
});

test("a table is edited cell by cell and stays the same file elsewhere", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "chores.csv", 'who;what\nAna;dishes\nBen;"trash; paper"\n');
  const page = await openFolder(browser, owner);
  await edit(page, "chores.csv");
  const cell = (at: string) => editor(page).getByRole("textbox", { name: at, exact: true });
  await expect(cell("B3")).toHaveValue("trash; paper");
  await cell("B2").fill("cooking");
  await page.keyboard.press("Enter");
  await expect(cell("B3")).toBeFocused();
  await editor(page).getByRole("button", { name: "Add a row" }).click();
  await expect(cell("A4")).toBeFocused();
  await page.keyboard.type("Zoé");
  // Undo takes back the typing, then the row; Redo brings both.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(cell("A4")).toHaveValue("");
  await editor(page).getByRole("button", { name: "Redo" }).click();
  await expect(cell("A4")).toHaveValue("Zoé");
  await editor(page).getByRole("button", { name: "Row 2" }).click();
  await page.getByRole("menuitem", { name: "Delete the row" }).click();
  await expect(cell("A2")).toHaveValue("Ben");
  expect(await smallControls(page)).toEqual([]);

  // The same content as text.
  await editor(page).getByRole("tab", { name: "Text" }).click();
  await expect(content(page)).toContainText("Zoé;");
  await save(page).click();
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  expect(await held(owner, "chores.csv")).toBe('who;what\nBen;"trash; paper"\nZoé;\n');
});

test("a page is previewed without running, and a new file is only kept once saved", async ({
  browser,
}) => {
  const { owner } = await household();
  await put(
    owner,
    "page.html",
    "<h1>Hello</h1><script>document.body.textContent = 'hacked'</script>",
  );
  const page = await openFolder(browser, owner);
  await edit(page, "page.html");
  const frame = editor(page).frameLocator("iframe");
  await expect(frame.getByRole("heading", { name: "Hello" })).toBeVisible();
  await expect(frame.getByText("hacked")).toHaveCount(0);
  await editor(page).getByRole("button", { name: "Close the editor" }).click();

  await page.getByRole("button", { name: "Add", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Markdown note" }).click();
  await editor(page).getByRole("textbox", { name: "File name" }).fill("groceries");
  await content(page).click();
  await page.keyboard.type("milk");
  expect(await held(owner, "groceries.md")).toBeNull();
  await save(page).click();
  await expect(editor(page).getByRole("heading", { name: "groceries.md" })).toBeVisible();
  await page.keyboard.type(" and bread");
  await save(page).click();
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  expect(await held(owner, "groceries.md")).toBe("milk and bread");
});

test("two people edit the same file: nobody's work is lost", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  await put(owner, "list.txt", "milk");
  const mine = await openFolder(browser, owner);
  const hers = await openFolder(browser, ana);
  await edit(mine, "list.txt");
  await edit(hers, "list.txt");
  await expect(content(mine)).toContainText("milk");
  await expect(content(hers)).toContainText("milk");
  await content(hers).fill("milk, eggs");
  await save(hers).click();
  await expect(editor(hers).getByText("Saved", { exact: true })).toBeVisible();

  await content(mine).fill("milk, tea");
  await save(mine).click();
  const ask = mine.getByRole("dialog", { name: "This file has changed" });
  await ask.getByRole("button", { name: "Save as a copy" }).click();
  await expect(editor(mine).getByRole("heading", { name: "list (copy).txt" })).toBeVisible();
  expect(await held(owner, "list.txt")).toBe("milk, eggs");
  expect(await held(owner, "list (copy).txt")).toBe("milk, tea");
});

test("documents are edited too, only by who can change their space", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  const space = await api("POST", "/api/spaces", owner.token, {
    name: "Parents",
    members: [{ user_id: ana.id, role: "read" }],
  });
  expect(space.status, JSON.stringify(space.json)).toBe(201);
  const doc = await upload(
    "/api/documents",
    owner.token,
    { name: "rules.md", type: "text/markdown", bytes: "# Rules" },
    { space: space.json.id },
  );
  expect(doc.status, JSON.stringify(doc.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto(`/documents?open=${doc.json.id}`);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading", { name: "Rules", level: 1 })).toBeVisible();
  await dialog.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(content(page)).toBeFocused();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.type(" of the house");
  await save(page).click();
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  await editor(page).getByRole("button", { name: "Close the editor" }).click();
  await expect(dialog.getByRole("heading", { name: "Rules of the house" })).toBeVisible();

  // Ana reads it, and isn't offered to change it.
  const hers = await signedIn(browser, ana);
  await hers.goto(`/documents?open=${doc.json.id}`);
  const seen = hers.getByRole("dialog");
  await expect(seen.getByRole("heading", { name: "Rules of the house" })).toBeVisible();
  await expect(seen.getByRole("button", { name: "Edit", exact: true })).toHaveCount(0);
  await hers.keyboard.press("Escape");
  await toggleSpace(hers, "Parents");
  await hers.getByRole("button", { name: /^rules/ }).click({ button: "right" });
  await expect(hers.getByRole("menuitem", { name: "Open" })).toBeVisible();
  await expect(hers.getByRole("menuitem", { name: "Versions" })).toHaveCount(0);
});

test("a new note is written in Documents", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await page.getByRole("button", { name: "Options", exact: true }).first().click();
  await page.getByRole("menuitem", { name: "New Markdown note" }).click();
  await editor(page).getByRole("textbox", { name: "File name" }).fill("recipe.md");
  await content(page).click();
  await page.keyboard.type("# Soup");
  await save(page).click();
  await expect(editor(page).getByRole("heading", { name: "recipe.md" })).toBeVisible();
  await editor(page).getByRole("button", { name: "Close the editor" }).click();
  await expect(page.getByRole("button", { name: /^recipe/ })).toBeVisible();
});

test("a note is edited on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "note.md", "# Note");
  const page = await openFolder(browser, owner, {
    viewport: { width: 390, height: 844 },
    touch: true,
  });
  await file(page, "note.md").dblclick();
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await expect(content(page)).toBeVisible();
  await expect.poll(() => pageAround(page, "file-editor")).toBe(0);
  // One at a time: the text, or the page it makes.
  await expect(editor(page).locator(".markdown")).toHaveCount(0);
  await content(page).fill("# Shopping");
  await editor(page).getByRole("tab", { name: "Preview" }).click();
  await expect(editor(page).getByRole("heading", { name: "Shopping", level: 1 })).toBeVisible();
  await expect(content(page)).toBeHidden();
  expect(await smallControls(page)).toEqual([]);
  await save(page).click();
  await expect(editor(page).getByText("Saved", { exact: true })).toBeVisible();
  expect(await held(owner, "note.md")).toBe("# Shopping");
});
