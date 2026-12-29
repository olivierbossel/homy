import { readFileSync } from "node:fs";
import { api, household, pageOption, png, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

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

/** A plain click opens a folder or shows a file's information; with Ctrl or Cmd it selects. */
const TOGGLE = { modifiers: ["ControlOrMeta" as const] };

/** Show or hide the details panel from the page's Options menu. */
async function details(page: Page) {
  await page.getByRole("button", { name: "Options", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "Details" }).click();
}

/** Switch the first pane's view from its View options menu (there at any width). */
async function view(page: Page, name: string) {
  await page
    .getByRole("region", { name: "First pane" })
    .getByRole("button", { name: "View options" })
    .click();
  await page.getByRole("menuitemradio", { name }).click();
}

test("browse the household's files in every view, preview them and download a selection", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  const put = async (token: string, folder: string, name: string, bytes: string | Buffer) => {
    const type = name.endsWith(".png") ? "image/png" : "text/plain";
    const file = { name: name.split("/").at(-1) ?? name, type, bytes };
    const r = await upload("/api/files/upload", token, file, { path: folder, relative: name });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  };
  for (const name of ["garden.png", "pond.png"]) {
    await put(owner.token, "shared/Files", `House/Pictures/${name}`, png(320, 240));
  }
  await put(owner.token, "shared/Files", "Papers/lease.txt", "the lease");
  await put(ana.token, "Ana/Files", "diary.txt", "dear diary");

  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: "Files" }).first().click();
  await expect(page.getByRole("heading", { name: "Files", level: 1 })).toBeVisible();
  const pane = page.getByTestId("files-pane-1");
  const info = page.getByTestId("files-info");
  // The spaces (the owner doesn't see Ana's private one), then their folders.
  await expect(pane.getByRole("option", { name: /^Family/ })).toBeVisible();
  await expect(pane.getByRole("option", { name: /^Mine/ })).toBeVisible();
  await expect(pane.getByRole("option", { name: /Ana/ })).toHaveCount(0);
  await pane.getByRole("option", { name: /^Family/ }).click();
  await expect(pane.getByRole("option", { name: /^Papers/ })).toBeVisible();

  // Down to the pictures; the URL follows.
  await pane.getByRole("option", { name: /^House/ }).click();
  await pane.getByRole("option", { name: /^Pictures/ }).click();
  await expect(page).toHaveURL(/path=shared(%2F|\/)Files(%2F|\/)House(%2F|\/)Pictures/);

  // Ctrl or Cmd + click selects, and the details panel describes it once it is asked for.
  await expect(info).toHaveCount(0);
  await details(page);
  await pane.getByRole("option", { name: /^garden\.png/ }).click(TOGGLE);
  await expect(info.getByRole("heading", { name: "garden.png" })).toBeVisible();
  await expect(info.getByText("Image", { exact: true })).toBeVisible();
  await expect(info.getByText("You can change it")).toBeVisible();

  // Quick Look with Space, then the next file with the arrow.
  await pane.focus();
  await page.keyboard.press("Space");
  let dialog = page.getByRole("dialog", { name: "garden.png" });
  await expect(dialog.getByText(/Homy server/)).toBeVisible();
  await expect(dialog.locator("img")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  dialog = page.getByRole("dialog", { name: "pond.png" });
  await expect(dialog.getByText("2 of 2")).toBeVisible();
  await page.keyboard.press("Escape");

  // Shift-click selects both; they download as one ZIP named after their folder.
  await expect(pane.getByRole("option", { name: /^pond\.png/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await pane.getByRole("option", { name: /^pond\.png/ }).click(TOGGLE);
  await pane.getByRole("option", { name: /^garden\.png/ }).click(TOGGLE);
  await pane.getByRole("option", { name: /^pond\.png/ }).click({ modifiers: ["Shift"] });
  await expect(info.getByRole("heading", { name: "2 items" })).toBeVisible();
  const [two] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Download 2 items" }).click(),
  ]);
  expect(two.suggestedFilename()).toBe("Pictures.zip");
  expect(zipNames(readFileSync((await two.path()) as string))).toEqual(["garden.png", "pond.png"]);

  // Icons show thumbnails; Columns show the folders on the way down.
  await view(page, "Icons");
  await expect(pane.getByRole("option", { name: /^garden\.png/ }).locator("img")).toBeVisible();
  await view(page, "Columns");
  await expect(pane.getByRole("button", { name: /^Family/ })).toBeVisible();
  await expect(pane.getByRole("button", { name: /^House/ })).toBeVisible();
  await view(page, "List");

  // Esc stops the selecting that Ctrl or Cmd + click started: a click opens again.
  // Once the menu of the views is gone: until then the key is the menu's.
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Done" })).toBeVisible();
  await pane.focus();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Done" })).toHaveCount(0);

  // Backspace goes up; the breadcrumb goes further up; the folder downloads as a ZIP.
  await pane.focus();
  await page.keyboard.press("Backspace");
  await expect(pane.getByRole("option", { name: /^Pictures/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await page
    .getByRole("navigation", { name: "Folder", exact: true })
    .first()
    .getByRole("button", { name: "Family", exact: true })
    .last()
    .click();
  await expect(pane.getByRole("option", { name: /^House/ })).toBeVisible();
  const [zip] = await Promise.all([
    page.waitForEvent("download"),
    pageOption(page, "Download folder"),
  ]);
  expect(zip.suggestedFilename()).toBe("Family.zip");
  expect(zipNames(readFileSync((await zip.path()) as string))).toEqual([
    "Files/House/Pictures/garden.png",
    "Files/House/Pictures/pond.png",
    "Files/Papers/lease.txt",
  ]);

  // Split view: a second pane, opened from a folder's context menu.
  await pane.getByRole("option", { name: /^Papers/ }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open in the other pane" }).click();
  const second = page.getByTestId("files-pane-2");
  await expect(second.getByRole("option", { name: /^lease\.txt/ })).toBeVisible();
  await expect(page).toHaveURL(/split=side/);
  await second.getByRole("option", { name: /^lease\.txt/ }).dblclick();
  await expect(
    page.getByRole("dialog", { name: "lease.txt" }).getByText("the lease"),
  ).toBeVisible();
  await page.keyboard.press("Escape");

  // Ana sees the Family space and her own, and downloads everything she can see.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/files");
  const anaPane = anaPage.getByTestId("files-pane-1");
  await expect(anaPane.getByRole("option", { name: /^Family/ })).toBeVisible();
  await anaPane.getByRole("option", { name: /^Mine/ }).click();
  await expect(anaPane.getByRole("option", { name: /^diary\.txt/ })).toBeVisible();
  await anaPage.goto("/files");
  const [all] = await Promise.all([
    anaPage.waitForEvent("download"),
    pageOption(anaPage, "Download everything"),
  ]);
  expect(all.suggestedFilename()).toBe("Homy.zip");
  expect(zipNames(readFileSync((await all.path()) as string))).toEqual([
    "Ana/Files/diary.txt",
    "shared/Files/House/Pictures/garden.png",
    "shared/Files/House/Pictures/pond.png",
    "shared/Files/Papers/lease.txt",
  ]);
});

test("a space a member only reads is marked read only", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  const space = await api("POST", "/api/spaces", owner.token, {
    name: "Parents",
    members: [{ user_id: ana.id, role: "read" }],
  });
  expect(space.status, JSON.stringify(space.json)).toBe(201);
  const r = await upload(
    "/api/files/upload",
    owner.token,
    { name: "will.txt", type: "text/plain", bytes: "the will" },
    { path: "spaces/Parents/Files", relative: "will.txt" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);

  const page = await signedIn(browser, ana);
  await page.goto("/files?path=spaces/Parents/Files");
  const pane = page.getByTestId("files-pane-1");
  await details(page);
  await pane.getByRole("option", { name: /^will\.txt/ }).click(TOGGLE);
  const info = page.getByTestId("files-info");
  await expect(info.getByRole("heading", { name: "will.txt" })).toBeVisible();
  await expect(info.getByText("Read only")).toBeVisible();

  // The owner may change it.
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/files?path=spaces/Parents/Files");
  await details(ownerPage);
  await ownerPage
    .getByTestId("files-pane-1")
    .getByRole("option", { name: /^will\.txt/ })
    .click(TOGGLE);
  await expect(ownerPage.getByTestId("files-info").getByText("You can change it")).toBeVisible();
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
