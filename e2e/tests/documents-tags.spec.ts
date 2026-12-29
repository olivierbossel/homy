import { PDFDocument, StandardFonts } from "@cantoo/pdf-lib";
import { api, household, type Member, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

async function add(who: Member, name: string, tags: string, space = "mine") {
  const r = await upload(
    "/api/documents",
    who.token,
    { name, type: "text/plain", bytes: `About ${name}` },
    { space, tags },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}
const row = (page: Page, name: string) =>
  page.getByRole("button", { name: new RegExp(`^${name}`) });
const tagsOf = async (who: Member, id: string) =>
  (await api("GET", `/api/documents/${id}`, who.token)).json.tags;

test("documents are filtered by several tags, found by typing, with the keyboard", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  await add(members[0] as Member, "secret.txt", "ana-only");
  await add(owner, "assura.txt", "santé, 2026");
  await add(owner, "vaccins.txt", "santé");
  await add(owner, "impots.txt", "impôts, 2026");

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  const filter = page.getByRole("button", { name: /^Tags/ });
  await filter.focus();
  await page.keyboard.press("Enter");
  const search = page.getByPlaceholder("Search tags…");
  await expect(search).toBeFocused();
  await expect(page.getByRole("option")).toHaveCount(3);
  // Another member's own tag isn't there.
  await page.keyboard.type("ana");
  await expect(page.getByText("No tag matches.")).toBeVisible();
  await search.fill("sante");
  await expect(page.getByRole("option")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option", { name: "#santé" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await expect(row(page, "impots")).toHaveCount(0);
  await expect(row(page, "vaccins")).toBeVisible();

  // A second one, without opening the list again: both are asked for.
  await search.fill("2026");
  await page.keyboard.press("Enter");
  await expect(row(page, "vaccins")).toHaveCount(0);
  await expect(row(page, "assura")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(filter).toBeFocused();
  await expect(filter).toHaveText("#santé +1");
  await expect(filter).toHaveAccessibleName("Tags: #santé, #2026");

  // The cross is the next stop.
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Clear the tags filter" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(filter).toBeFocused();
  await expect(filter).toHaveText("Tags");
  await expect(row(page, "impots")).toBeVisible();
  await expect(row(page, "vaccins")).toBeVisible();
});

test("the search and the filters are on one row; on a phone, below the search @mobile", async ({
  browser,
}) => {
  const { owner } = await household([]);
  await add(owner, "a.txt", "a-rather-long-tag-for-a-filter, another");
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  const search = page.getByPlaceholder("Search documents, words inside them, tags…");
  const filter = page.getByRole("button", { name: /^Tags/ });
  await filter.click();
  await page.getByRole("option", { name: /^#a-rather/ }).click();
  await page.keyboard.press("Escape");
  const tops = async () => [(await search.boundingBox())?.y, (await filter.boundingBox())?.y];
  for (const width of [1280, 1000, 700]) {
    await page.setViewportSize({ width, height: 800 });
    await expect
      .poll(async () => {
        const [a = 0, b = 99] = await tops();
        return Math.abs(a - b);
      })
      .toBeLessThan(3);
  }
  await page.setViewportSize({ width: 390, height: 800 });
  await expect
    .poll(async () => {
      const [a = 0, b = 0] = await tops();
      return b - a;
    })
    .toBeGreaterThan(40);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
  ).toBeLessThanOrEqual(0);
});

test("a document's tags are chosen from those of the household, or made", async ({ browser }) => {
  const { owner } = await household([]);
  await add(owner, "impots.txt", "impôts, 2026");
  const id = await add(owner, "lettre.txt", "courrier");

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await row(page, "lettre").dblclick();
  const dialog = page.getByRole("dialog", { name: "lettre" });
  const field = dialog.getByRole("combobox", { name: "Tags" });

  // By typing its start without the accent, then Enter.
  await field.focus();
  await page.keyboard.type("impo");
  await expect(page.getByRole("option", { name: /^#impôts/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("button", { name: "Remove #impôts" })).toBeVisible();
  // Those it has aren't proposed again. Escape closes the list, not the document.
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("option")).toHaveText(["#20261"]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("option")).toHaveCount(0);
  await expect(dialog).toBeVisible();

  // By click, a new one, and the last word typed is kept when saving straight away.
  await field.click();
  await page.getByRole("option", { name: /^#2026/ }).click();
  await field.pressSequentially("Banque");
  await expect(page.getByRole("option", { name: "Create #banque" })).toBeVisible();
  await page.keyboard.type(",");
  await expect(dialog.getByRole("button", { name: "Remove #banque" })).toBeVisible();
  await dialog.getByRole("button", { name: "Remove #courrier" }).click();
  await expect(field).toBeFocused();
  await field.pressSequentially("urgent");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  expect(await tagsOf(owner, id)).toEqual(["impôts", "2026", "banque", "urgent"]);

  // Backspace in the empty field takes the last one off.
  await field.focus();
  await page.keyboard.press("Backspace");
  await expect(dialog.getByRole("button", { name: "Remove #urgent" })).toHaveCount(0);
});

test("a long list of tags scrolls inside a document", async ({ browser }) => {
  const { owner } = await household([]);
  for (const n of [0, 1])
    await add(owner, `t${n}.txt`, Array.from({ length: 12 }, (_, i) => `tag-${n}-${i}`).join(","));
  await add(owner, "lettre.txt", "");
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await row(page, "lettre").dblclick();
  await page.getByRole("combobox", { name: "Tags" }).click();
  const list = page.getByRole("listbox", { name: "Tags" });
  await expect(list.getByRole("option")).toHaveCount(24);
  await list.hover();
  await page.mouse.wheel(0, 300);
  await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBeGreaterThan(100);
});

test("a PDF is previewed as its pages alone, with its words", async ({ browser }) => {
  const { owner } = await household([]);
  const d = await PDFDocument.create();
  const font = await d.embedFont(StandardFonts.Helvetica);
  for (const w of ["Carnet de vaccination", "Second page"])
    d.addPage([595, 842]).drawText(w, { x: 60, y: 780, size: 18, font });
  const r = await upload("/api/documents", owner.token, {
    name: "carnet.pdf",
    type: "application/pdf",
    bytes: await d.save(),
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  // One Homy can't open is left to the browser.
  const broken = await upload("/api/documents", owner.token, {
    name: "broken.pdf",
    type: "application/pdf",
    bytes: "%PDF-1.4 nothing",
  });
  expect(broken.status, JSON.stringify(broken.json)).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto(`/documents?open=${r.json.id}`);
  const preview = page.getByRole("dialog").getByRole("region", { name: "Preview" });
  await expect(preview.locator("canvas")).toHaveCount(2);
  await expect(page.locator("iframe")).toHaveCount(0);
  // As wide as the preview, and drawn: its first line isn't blank.
  const drawn = () =>
    preview
      .locator("canvas")
      .first()
      .evaluate((el) => {
        const c = el as HTMLCanvasElement;
        const px = c.getContext("2d")?.getImageData(0, 0, c.width, Math.ceil(c.height / 5)).data;
        return !!px?.some((v, i) => i % 4 === 0 && v < 100 && (px[i + 3] ?? 0) > 200);
      });
  await expect.poll(drawn).toBe(true);
  const [box, sheet] = [
    await preview.boundingBox(),
    await preview.locator("canvas").first().boundingBox(),
  ];
  expect((box?.width ?? 0) - (sheet?.width ?? 0)).toBeLessThan(24);

  // Its words lie over the drawing: they can be selected.
  const words = preview.getByText("Carnet de vaccination");
  await expect(words).toHaveCount(1);
  await words.selectText();
  expect(await page.evaluate(() => getSelection()?.toString())).toContain("Carnet de vaccination");
  const at = await words.boundingBox();
  expect(((at?.x ?? 0) - (sheet?.x ?? 0)) / (sheet?.width ?? 1)).toBeCloseTo(60 / 595, 1);

  // The keyboard scrolls it.
  await preview.focus();
  await page.keyboard.press("End");
  await expect.poll(() => preview.evaluate((el) => el.scrollTop)).toBeGreaterThan(300);

  await page.goto(`/documents?open=${broken.json.id}`);
  await expect(page.getByRole("dialog").locator('iframe[title="Preview"]')).toHaveCount(1);
});
