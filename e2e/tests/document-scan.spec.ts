import { readFileSync } from "node:fs";
import { API_URL, api, household, png, signedIn } from "./helpers";
import { expect, type Locator, type Page, test } from "./test";

/** A photo of an invoice on a table, taken at an angle, with a shadow. */
const invoicePhoto = readFileSync(
  new URL("../../server/crates/homy-core/tests/fixtures/scan/invoice-photo.jpg", import.meta.url),
);
/** A blank portrait page: no outline to find. */
const blankPage = Buffer.from(png(300, 400, [245, 245, 245]));

async function openScanner(page: Page) {
  await page.goto("/documents");
  await page.getByRole("button", { name: "Scan" }).click();
  // Its name follows what it shows ("Scan a document", "Adjust page 2").
  const dialog = page.getByTestId("scanner");
  await expect(dialog.getByRole("heading", { name: "Scan a document" })).toBeVisible();
  await expect(dialog.getByText(/Photograph each page/)).toBeVisible();
  return dialog;
}

async function drag(page: Page, handle: Locator, dx: number, dy: number) {
  const box = await handle.boundingBox();
  if (!box) throw new Error("handle not visible");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 5 });
  await page.mouse.up();
}

/** Each page's size in the PDF, from its MediaBox. */
function pdfPages(pdf: Buffer) {
  const text = pdf.toString("latin1");
  return [...text.matchAll(/\/MediaBox \[0 0 ([\d.]+) ([\d.]+)\]/g)].map((m) => ({
    width: Number(m[1]),
    height: Number(m[2]),
  }));
}

test("scan two pages, fix one, and save them as one PDF", async ({ browser }) => {
  test.slow(); // three waits for the server's work on images, each long on a busy computer
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  const dialog = await openScanner(page);

  await dialog.getByTestId("scan-files").setInputFiles([
    { name: "IMG_2041.jpg", mimeType: "image/jpeg", buffer: invoicePhoto },
    { name: "blank.png", mimeType: "image/png", buffer: blankPage },
  ]);
  // Each photo is searched for its page on the server (slow in a debug build under load).
  const slow = { timeout: 20_000 };
  await expect(dialog.getByRole("button", { name: /^Adjust page/ })).toHaveCount(2, slow);
  await expect(dialog.getByText("2 pages")).toBeVisible();

  // The blank page has no outline: pull its top left corner in, turn it, make it the first page.
  await dialog.getByRole("button", { name: "Adjust page 2" }).click();
  await expect(dialog.getByText("No page outline found: the whole photo is used.")).toBeVisible(
    slow,
  );
  await drag(page, dialog.getByRole("button", { name: "Top left corner" }), 40, 30);
  const turned = page.waitForResponse(
    (r) => r.request().method() === "PATCH" && r.url().includes("/pages/"),
  );
  await dialog.getByRole("button", { name: "Rotate" }).click();
  const saved = await (await turned).json();
  expect(saved.rotation).toBe(90);
  expect(saved.corners[0].x).toBeGreaterThan(0.05);
  expect(saved.corners[0].y).toBeGreaterThan(0.03);
  await dialog.getByRole("button", { name: "Move earlier" }).click();
  await expect(dialog.getByRole("heading", { name: "Adjust page 1" })).toBeVisible();
  await dialog.getByRole("button", { name: "Done" }).click();

  await dialog.getByLabel("Title (optional)").fill("Facture électricité");
  // It starts in Mine; the member shares it before saving.
  const space = dialog.getByRole("combobox", { name: "Save to" });
  await expect(space).toContainText("Mine · Only you can see it.");
  await space.click();
  await page.getByRole("option", { name: /^Family/ }).click();
  await dialog.getByRole("button", { name: "Save as PDF" }).click();
  await expect(page.getByText("Scan saved")).toBeVisible(slow);
  await expect(page.getByTestId("scanner")).toHaveCount(0);

  // One PDF document with both pages: the turned blank page first (landscape), then the invoice.
  const docs = await api("GET", "/api/documents", owner.token);
  const doc = docs.json.items.find((d: { title: string }) => d.title === "Facture électricité");
  expect(doc.mime).toBe("application/pdf");
  const spaces = (await api("GET", "/api/spaces", owner.token)).json;
  expect(spaces.find((s: { id: string }) => s.id === doc.space_id).kind).toBe("family");
  const file = await fetch(`${API_URL}/api/documents/${doc.id}/file`, {
    headers: { authorization: `Bearer ${owner.token}` },
  });
  const pages = pdfPages(Buffer.from(await file.arrayBuffer()));
  expect(pages).toHaveLength(2);
  expect(pages[0]?.width).toBeGreaterThan(pages[0]?.height ?? 0);
  expect(pages[1]?.height).toBeGreaterThan(pages[1]?.width ?? 0);
});

test("closing a scan with pages asks before throwing them away", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  const dialog = await openScanner(page);
  await dialog
    .getByTestId("scan-files")
    .setInputFiles([{ name: "IMG_2041.jpg", mimeType: "image/jpeg", buffer: invoicePhoto }]);
  await expect(dialog.getByRole("button", { name: "Adjust page 1" })).toBeVisible({
    timeout: 20_000,
  });

  await dialog.getByRole("button", { name: "Cancel" }).click();
  const confirm = page.getByRole("dialog", { name: "Discard this scan?" });
  await expect(confirm.getByText("The page you took will be lost.")).toBeVisible();
  await confirm.getByRole("button", { name: "Keep scanning" }).click();
  await expect(dialog.getByRole("button", { name: "Adjust page 1" })).toBeVisible();

  await dialog.getByRole("button", { name: "Cancel" }).click();
  await page
    .getByRole("dialog", { name: "Discard this scan?" })
    .getByRole("button", { name: "Discard" })
    .click();
  await expect(page.getByTestId("scanner")).toHaveCount(0);
  const docs = await api("GET", "/api/documents", owner.token);
  expect(docs.json.total).toBe(0);
});

test("the scanner is a window over the page on a computer, the whole screen on a phone", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 1280, height: 800 } });
  const dialog = await openScanner(page);
  const box = async () => {
    await dialog.evaluate((e) => Promise.allSettled(e.getAnimations().map((a) => a.finished)));
    const found = await dialog.boundingBox();
    if (!found) throw new Error("the scanner is not on the page");
    return found;
  };
  const window = await box();
  expect(window.x).toBeGreaterThanOrEqual(40);
  expect(window.y).toBeGreaterThanOrEqual(40);
  expect(Math.abs(window.x + window.width / 2 - 640)).toBeLessThanOrEqual(2);
  expect(Math.abs(window.y + window.height / 2 - 400)).toBeLessThanOrEqual(2);

  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(box).toEqual({ x: 0, y: 0, width: 390, height: 844 });
});
