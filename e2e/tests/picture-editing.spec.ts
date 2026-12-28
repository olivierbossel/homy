import type { Page } from "@playwright/test";
import { pageAround, smallControls } from "./comfort";
import { api, household, type Member, png, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

const editor = (page: Page) => page.getByTestId("picture-editor");
const save = (page: Page) => editor(page).getByRole("button", { name: "Save", exact: true });
const frame = (page: Page) => page.getByTestId("crop-frame");
const ready = (page: Page) =>
  expect(editor(page).getByRole("button", { name: "Turn right" })).toBeEnabled();

async function addPhoto(who: Member, name = "beach.png") {
  const r = await upload(
    "/api/photos",
    who.token,
    { name, type: "image/png", bytes: png(400, 200) },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

async function openPhoto(page: Page) {
  await page.goto("/photos");
  await page
    .getByRole("button", { name: /^Added / })
    .first()
    .click();
  await expect(page.getByTestId("photo-frame").locator("img")).toBeVisible();
}

/** Width and height, once the picture has been read again after an edit. */
const size = (who: Member, id: string) =>
  expect.poll(async () => {
    const p = (await api("GET", `/api/photos/${id}`, who.token)).json;
    return [p.status, p.width, p.height];
  });

test("a photo is cropped with the mouse, and its original comes back", async ({ browser }) => {
  const { owner } = await household();
  const id = await addPhoto(owner);
  await size(owner, id).toEqual(["ready", 400, 200]);
  const page = await signedIn(browser, owner);
  await openPhoto(page);
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await ready(page);
  await expect(save(page)).toBeDisabled();
  await expect.poll(() => pageAround(page, "picture-editor")).toBeGreaterThanOrEqual(40);
  expect(await smallControls(page)).toEqual([]);

  // Pull the right corner to the middle: the left half is kept.
  const box = await frame(page).boundingBox();
  if (!box) throw new Error("no frame");
  await page.mouse.move(box.x + box.width, box.y + box.height);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height, { steps: 5 });
  await page.mouse.up();
  await expect(editor(page).getByText("Unsaved changes")).toBeVisible();
  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  await size(owner, id).toEqual(["ready", 200, 200]);
  // The viewer shows the new picture.
  const shown = page.getByTestId("photo-frame").locator("img").last();
  await expect
    .poll(() => shown.evaluate((i: HTMLImageElement) => i.naturalWidth / i.naturalHeight))
    .toBe(1);

  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await ready(page);
  await editor(page)
    .getByRole("button", { name: /^Actions for/ })
    .click();
  await page.getByRole("menuitem", { name: "Versions" }).click();
  const versions = page.getByTestId("file-versions");
  await versions.getByRole("button", { name: /Original/ }).click();
  await versions.getByRole("button", { name: "Restore this version" }).click();
  await expect(versions).toHaveCount(0);
  await size(owner, id).toEqual(["ready", 400, 200]);
});

test("a photo is edited with the keyboard alone", async ({ browser }) => {
  const { owner } = await household();
  const id = await addPhoto(owner);
  const page = await signedIn(browser, owner);
  await openPhoto(page);
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).press("Enter");
  await ready(page);
  await editor(page).getByRole("button", { name: "Turn right" }).press("Enter");
  const corner = editor(page).getByRole("button", { name: "Bottom right corner" });
  await corner.focus();
  for (let i = 0; i < 5; i++) await page.keyboard.press("Shift+ArrowUp");
  await editor(page).getByRole("tab", { name: "Light" }).press("Enter");
  await editor(page).getByRole("slider", { name: "Brightness" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(editor(page).getByRole("slider", { name: "Brightness" })).toHaveAttribute(
    "aria-valuenow",
    "1",
  );

  // Closing asks first, as there are changes.
  await page.keyboard.press("Escape");
  const ask = page.getByRole("dialog", { name: "Close without saving?" });
  await ask.getByRole("button", { name: "Keep editing" }).press("Enter");
  await expect(ask).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+s");
  await expect(editor(page)).toHaveCount(0);
  // Standing, and half as high.
  await size(owner, id).toEqual(["ready", 200, 200]);
});

test("only the member who added a photo can edit it", async ({ browser }) => {
  const {
    owner,
    members: [dad],
  } = await household([{ name: "Marc" }]);
  await addPhoto(dad);
  const page = await signedIn(browser, owner);
  await openPhoto(page);
  const viewer = page.getByRole("dialog");
  await expect(viewer.getByRole("button", { name: "Delete" })).toBeVisible();
  await expect(viewer.getByRole("button", { name: "Edit", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(viewer).toHaveCount(0);
  const thumb = page.getByRole("button", { name: /^Added / }).first();
  await thumb.click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Download" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Edit", exact: true })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Versions" })).toHaveCount(0);

  const his = await signedIn(browser, dad);
  await his.goto("/photos");
  await his
    .getByRole("button", { name: /^Added / })
    .first()
    .click({ button: "right" });
  await his.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await ready(his);
});

test("a picture in Files is turned and saved as a copy", async ({ browser }) => {
  const { owner } = await household();
  const r = await upload(
    "/api/files/upload",
    owner.token,
    { name: "plan.png", type: "image/png", bytes: png(400, 200) },
    { path: "shared/Files", relative: "plan.png" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  const file = (name: RegExp) => page.getByTestId("files-pane-1").getByRole("option", { name });
  await file(/^plan\.png/).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await ready(page);
  await editor(page).getByRole("button", { name: "Turn left" }).click();
  await editor(page)
    .getByRole("button", { name: /^Actions for/ })
    .click();
  await page.getByRole("menuitem", { name: "Save as a copy" }).click();
  await expect(editor(page)).toHaveCount(0);
  await expect(file(/^plan \(copy\)\.png/)).toBeVisible();
  await expect(file(/^plan\.png/)).toBeVisible();
});

test("a photo is squared on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  const id = await addPhoto(owner);
  const page = await signedIn(browser, owner, {
    viewport: { width: 390, height: 844 },
    touch: true,
  });
  await openPhoto(page);
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await ready(page);
  expect(await smallControls(page)).toEqual([]);
  await editor(page).getByRole("combobox", { name: "Shape" }).click();
  await page.getByRole("option", { name: "Square" }).click();
  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  await size(owner, id).toEqual(["ready", 200, 200]);
});
