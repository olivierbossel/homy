import { PDFDocument, PDFName, StandardFonts } from "@cantoo/pdf-lib";
import type { Browser, Page } from "@playwright/test";
import { pageAround, smallControls } from "./comfort";
import { API_URL, api, household, type Member, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

const FOLDER = "shared/Files";
const editor = (page: Page) => page.getByTestId("pdf-editor");
const save = (page: Page) => editor(page).getByRole("button", { name: "Save", exact: true });
const tool = (page: Page, name: string) =>
  editor(page).locator("footer").getByRole("button", { name, exact: true });
const thumb = (page: Page, n: number) =>
  editor(page).getByRole("button", { name: `Page ${n}`, exact: true });
const file = (page: Page, name: string) =>
  page.getByTestId("files-pane-1").getByRole("option", { name: new RegExp(`^${name}`) });

/** Pages of growing width (300, 310…), each saying its word. */
async function pdf(words: string[], form = false): Promise<Uint8Array> {
  const d = await PDFDocument.create();
  const f = await d.embedFont(StandardFonts.Helvetica);
  for (const [i, w] of words.entries())
    d.addPage([300 + i * 10, 400]).drawText(w, { x: 30, y: 350, size: 18, font: f });
  if (form) {
    const page = d.getPage(0);
    d.getForm().createTextField("name").addToPage(page, { x: 30, y: 250, width: 200, height: 24 });
    d.getForm().createCheckBox("agree").addToPage(page, { x: 30, y: 200, width: 18, height: 18 });
  }
  return d.save();
}

async function put(who: Member, name: string, bytes: Uint8Array) {
  const r = await upload(
    "/api/files/upload",
    who.token,
    { name, type: "application/pdf", bytes },
    { path: FOLDER, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

async function held(who: Member, name: string) {
  const tree = await api("GET", `/api/files/tree?path=${encodeURIComponent(FOLDER)}`, who.token);
  const f = tree.json.files.find((x: { name: string }) => x.name === name);
  if (!f) throw new Error(`no ${name}`);
  const r = await fetch(`${API_URL}/api/files/${f.id}/content`, {
    headers: { authorization: `Bearer ${who.token}` },
  });
  return PDFDocument.load(await r.arrayBuffer());
}
const widths = (d: PDFDocument) => d.getPages().map((p) => p.getWidth());

async function edit(browser: Browser, who: Member, name: string, options = {}) {
  const page = await signedIn(browser, who, options);
  await page.goto(`/files?path=${FOLDER}`);
  await file(page, name).dblclick();
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await expect(tool(page, "Sign")).toBeEnabled();
  return page;
}

/** The colors of a page as it is shown, to see that something was drawn. */
const inked = (page: Page) =>
  editor(page)
    .locator("canvas")
    .first()
    .evaluate((c: HTMLCanvasElement) => {
      const d = c.getContext("2d")?.getImageData(0, 0, c.width, c.height).data ?? [];
      let dark = 0;
      for (let i = 0; i < d.length; i += 4)
        if ((d[i] ?? 255) < 100 && (d[i + 3] ?? 0) > 200) dark++;
      return dark;
    });

test("a contract is filled in, dated and signed, and the signature is kept", async ({
  browser,
}) => {
  const { owner } = await household();
  await put(owner, "contract.pdf", await pdf(["Contract"], true));
  const page = await edit(browser, owner, "contract.pdf");
  await expect(save(page)).toBeDisabled();
  await expect.poll(() => pageAround(page, "pdf-editor")).toBeGreaterThanOrEqual(40);
  await expect.poll(() => inked(page)).toBeGreaterThan(50);
  expect((await smallControls(page)).filter((c) => !/"(name|agree)"/.test(c))).toEqual([]);

  // Its own fields.
  await editor(page).getByRole("textbox", { name: "name" }).fill("Nora Keller");
  await editor(page).getByRole("checkbox", { name: "agree" }).check();

  // A date, where the page is pressed.
  await tool(page, "Date").click();
  await editor(page)
    .getByTestId("pdf-surface")
    .click({ position: { x: 60, y: 300 } });
  await expect(editor(page).getByRole("textbox", { name: "Your text" })).toHaveValue(/20\d\d/);
  await page.keyboard.press("Escape");

  // Sign on the pad.
  await tool(page, "Sign").click();
  const sign = page.getByTestId("sign");
  const pad = await sign.getByTestId("signature-pad").boundingBox();
  if (!pad) throw new Error("no pad");
  await page.mouse.move(pad.x + 60, pad.y + 60);
  await page.mouse.down();
  await page.mouse.move(pad.x + 160, pad.y + 120, { steps: 6 });
  await page.mouse.move(pad.x + 260, pad.y + 50, { steps: 6 });
  await page.mouse.up();
  await expect(sign.getByRole("checkbox", { name: "Keep it for next time" })).toBeChecked();
  expect(await smallControls(page)).toEqual([]);
  await sign.getByRole("button", { name: "Use", exact: true }).click();
  const mark = editor(page).getByRole("button", { name: "Signature on page 1" });
  await expect(mark).toBeVisible();

  // Move it with the mouse.
  const from = await mark.boundingBox();
  if (!from) throw new Error("no signature");
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 80, from.y + from.height / 2 + 40, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await mark.boundingBox())?.x).toBeCloseTo(from.x + 80, 0);

  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  const form = (await held(owner, "contract.pdf")).getForm();
  expect(form.getTextField("name").getText()).toBe("Nora Keller");
  expect(form.getCheckBox("agree").isChecked()).toBe(true);

  // Next time the signature is there, for her only.
  const kept = await api("GET", "/api/me/signatures", owner.token);
  expect(kept.json).toHaveLength(1);
  await page.getByRole("dialog").getByRole("button", { name: "Edit", exact: true }).click();
  await tool(page, "Sign").click();
  await sign.getByRole("button", { name: "Use signature 1" }).click();
  await expect(mark).toBeVisible();
});

test("pages are put in order, turned and deleted", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "scan.pdf", await pdf(["one", "two", "three"]));
  const page = await edit(browser, owner, "scan.pdf");
  await editor(page).getByRole("tab", { name: "Pages" }).click();
  await expect(thumb(page, 3)).toBeVisible();

  // The last one before the first.
  await thumb(page, 3).dragTo(thumb(page, 1), { targetPosition: { x: 10, y: 60 } });
  // Turn it, and delete the one that is now last.
  await thumb(page, 1).click();
  await expect(editor(page).getByText("1 page selected")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  await tool(page, "Turn").click();
  await thumb(page, 1).click();
  await thumb(page, 3).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete the page" }).click();
  await expect(thumb(page, 3)).toHaveCount(0);
  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  const now = await held(owner, "scan.pdf");
  expect(widths(now)).toEqual([320, 300]);
  expect(now.getPage(0).getRotation().angle).toBe(90);
});

test("Shift picks the pages in between, with the keyboard too", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "scan.pdf", await pdf(["one", "two", "three", "four", "five"]));
  const page = await edit(browser, owner, "scan.pdf");
  await editor(page).getByRole("tab", { name: "Pages" }).click();
  await thumb(page, 2).click();
  await thumb(page, 4).click({ modifiers: ["Shift"] });
  await expect(editor(page).getByText("3 pages selected")).toBeVisible();
  await expect(thumb(page, 3)).toHaveAttribute("aria-pressed", "true");
  await thumb(page, 1).focus();
  await page.keyboard.press("Shift+Space");
  // The end of the range moved to the other side of the second page.
  await expect(editor(page).getByText("2 pages selected")).toBeVisible();
  await expect(thumb(page, 3)).toHaveAttribute("aria-pressed", "false");
});

test("pages come from another PDF, and go to a new one", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "a.pdf", await pdf(["one"]));
  const page = await edit(browser, owner, "a.pdf");
  await editor(page).getByRole("tab", { name: "Pages" }).click();
  await editor(page)
    .getByTestId("pdf-add")
    .setInputFiles({
      name: "b.pdf",
      mimeType: "application/pdf",
      buffer: Buffer.from(await pdf(["x", "y"])),
    });
  // The new ones are selected: take them out, then keep all three here.
  await expect(editor(page).getByText("2 pages selected")).toBeVisible();
  await tool(page, "Save these 2 pages as a new PDF").click();
  await expect(page.getByText("Saved as a (pages).pdf")).toBeVisible();
  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  expect(widths(await held(owner, "a (pages).pdf"))).toEqual([300, 310]);
  expect(widths(await held(owner, "a.pdf"))).toEqual([300, 300, 310]);
});

test("a PDF is signed and put in order with the keyboard alone", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "lease.pdf", await pdf(["one", "two"]));
  const page = await edit(browser, owner, "lease.pdf");
  await tool(page, "Sign").press("Enter");
  const sign = page.getByTestId("sign");
  await sign.getByRole("tab", { name: "Draw" }).focus();
  await page.keyboard.press("ArrowRight");
  await sign.getByRole("textbox", { name: "Your name" }).fill("Nora Keller");
  await page.keyboard.press("Enter");
  const mark = editor(page).getByRole("button", { name: "Nora Keller on page 1" });
  await expect(mark).toBeFocused();
  const from = await mark.boundingBox();
  await page.keyboard.press("Shift+ArrowDown");
  await expect.poll(async () => (await mark.boundingBox())?.y).toBeGreaterThan((from?.y ?? 0) + 10);

  // A tick, taken away again, then undone.
  await page.keyboard.press("Escape");
  await tool(page, "Tick").press("Enter");
  const tick = editor(page).getByRole("button", { name: /^Tick on page/ });
  await expect(tick).toBeFocused();
  await page.keyboard.press("Delete");
  await expect(tick).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(tick).toHaveCount(1);

  await editor(page).getByRole("tab", { name: "Write and sign" }).focus();
  await page.keyboard.press("ArrowRight");
  await thumb(page, 2).focus();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(thumb(page, 1)).toBeFocused();
  await page.keyboard.press("ControlOrMeta+s");
  await expect(editor(page)).toHaveCount(0);
  expect(widths(await held(owner, "lease.pdf"))).toEqual([310, 300]);
});

test("closing asks about changes, and a certified PDF offers a copy", async ({ browser }) => {
  const { owner } = await household();
  const d = await PDFDocument.load(await pdf(["one"]));
  d.catalog.set(PDFName.of("Perms"), d.context.obj({}));
  await put(owner, "signed.pdf", await d.save());
  const page = await edit(browser, owner, "signed.pdf");
  await tool(page, "Cross").click();
  await editor(page)
    .getByTestId("pdf-surface")
    .click({ position: { x: 100, y: 100 } });
  await editor(page).getByRole("button", { name: "Close the editor" }).click();
  await page
    .getByRole("dialog", { name: "Close without saving?" })
    .getByRole("button", { name: "Keep editing" })
    .click();
  await save(page).click();
  const ask = page.getByRole("dialog", { name: "This PDF has a certified signature" });
  await ask.getByRole("button", { name: "Save as a copy" }).click();
  await expect(editor(page)).toHaveCount(0);
  // The preview it was opened from goes on to the copy, with its buttons in view.
  const preview = page.getByRole("dialog", { name: "signed (copy).pdf" });
  const box = await preview.boundingBox();
  const button = await preview.getByRole("button", { name: "Edit" }).boundingBox();
  expect((button?.y ?? 0) + (button?.height ?? 0)).toBeLessThan((box?.y ?? 0) + (box?.height ?? 0));
  await page.keyboard.press("Escape");
  await expect(file(page, "signed \\(copy\\)\\.pdf")).toHaveCount(1);
});

test("a PDF is ticked and drawn on with a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  await put(owner, "form.pdf", await pdf(["Form"]));
  const page = await edit(browser, owner, "form.pdf", {
    viewport: { width: 390, height: 844 },
    touch: true,
  });
  expect(await smallControls(page)).toEqual([]);
  await tool(page, "Tick").click();
  await editor(page)
    .getByTestId("pdf-surface")
    .click({ position: { x: 100, y: 200 } });
  await expect(editor(page).getByRole("button", { name: "Tick on page 1" })).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  // A second one, then back to the tools.
  await editor(page)
    .getByTestId("pdf-surface")
    .click({ position: { x: 100, y: 260 } });
  await expect(editor(page).getByRole("button", { name: "Tick on page 1" })).toHaveCount(2);
  await tool(page, "Done").click();
  await expect(tool(page, "Sign")).toBeVisible();
  await save(page).click();
  await expect(editor(page)).toHaveCount(0);
  expect(widths(await held(owner, "form.pdf"))).toEqual([300]);
});
