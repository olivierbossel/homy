import { api, household, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

/** A small valid one-page PDF with a line of text. */
function pdf(text = "Lease agreement") {
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    "",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  const stream = `BT /F1 18 Tf 20 100 Td (${text}) Tj ET`;
  objects[3] = `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`;
  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  objects.forEach((body, i) => {
    offsets.push(out.length);
    out += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) out += `${String(o).padStart(10, "0")} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}

/** The inbox page's own Upload picker (not the dock's camera input). */
const inboxPicker = 'input[type=file][accept="image/*,application/pdf,text/plain"]';

test("an uploaded PDF waits for review and is filed as a document", async ({ browser }) => {
  const { owner } = await household();
  await upload(
    "/api/documents",
    owner.token,
    { name: "flat.txt", type: "text/plain", bytes: "The flat." },
    { tags: "logement" },
  );
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await expect(page.getByText("Inbox zero")).toBeVisible();

  await page.locator(inboxPicker).setInputFiles({
    name: "lease.pdf",
    mimeType: "application/pdf",
    buffer: pdf(),
  });
  await expect(page.getByText(/1 file sent/)).toBeVisible();

  // Without AI, and too short for the simple rules: it lands for manual review.
  const row = page.getByRole("button", { name: /lease\.pdf/ });
  await expect(row).toContainText("To review");
  await expect(page.getByText("Homy couldn't tell what this is.", { exact: false })).toBeVisible();
  await expect(page.getByText("1 waiting")).toBeVisible();

  await page.getByLabel("Title").fill("Flat lease");
  await page.getByLabel("Type").click();
  await page.getByRole("option", { name: "Contract" }).click();
  await expect(page.getByLabel("Type")).toHaveText("Contract");
  // The tags of the other documents are proposed.
  await page.getByRole("combobox", { name: "Tags" }).fill("log");
  await page.getByRole("option", { name: /^#logement/ }).click();
  await page.getByRole("button", { name: "File as document" }).click();
  await expect(page.getByText("Filed in Documents")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();

  await page.goto("/documents");
  const doc = page.getByRole("button", { name: /^Flat lease/ });
  await expect(doc).toBeVisible();
  await expect(doc).toContainText("Contract");
  const docs = await api("GET", "/api/documents?q=Flat%20lease", owner.token);
  expect(JSON.stringify(docs.json)).toContain('"kind":"contract"');
  expect(JSON.stringify(docs.json)).toContain('"tags":["logement"]');
});

test("a dismissed item leaves the inbox and nothing is filed", async ({ browser }) => {
  const { owner } = await household();
  await upload("/api/inbox", owner.token, {
    name: "flyer.pdf",
    type: "application/pdf",
    bytes: pdf("Pizza 2 for 1"),
  });
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await expect(page.getByRole("button", { name: /flyer\.pdf/ })).toContainText("To review");
  await page.getByRole("button", { name: "Dismiss" }).click();
  await expect(page.getByText("Inbox zero")).toBeVisible();

  await page.goto("/documents");
  await expect(page.getByText("Nothing filed yet")).toBeVisible();
});

test("a member's inbox is their own", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await upload("/api/inbox", owner.token, {
    name: "owner-bill.pdf",
    type: "application/pdf",
    bytes: pdf(),
  });
  const page = await signedIn(browser, members[0]);
  await page.goto("/inbox");
  await expect(page.getByText("Inbox zero")).toBeVisible();
  await expect(page.getByText("owner-bill.pdf")).toHaveCount(0);
});

test("review and file from the bottom sheet on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  await upload("/api/inbox", owner.token, {
    name: "warranty.pdf",
    type: "application/pdf",
    bytes: pdf("Warranty"),
  });
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/inbox");
  await page.getByRole("button", { name: /warranty\.pdf/ }).click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByText("Homy couldn't tell what this is.", { exact: false })).toBeVisible();
  await sheet.getByLabel("Title").fill("Fridge warranty");
  await sheet.getByLabel("Type").click();
  await page.getByRole("option", { name: "Warranty" }).click();
  await sheet.getByRole("button", { name: "File as document" }).click();
  await expect(page.getByText("Filed in Documents")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();
  const scroll = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(scroll).toBeLessThanOrEqual(390);
});

test("without AI, simple rules suggest what a bill says and the member files it", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await page.locator(inboxPicker).setInputFiles({
    name: "bill.txt",
    mimeType: "text/plain",
    buffer: Buffer.from(
      "Électricité Romande SA\nRue du Lac 4\nLausanne, le 3 mars 2026\nFacture n° 1187\n" +
        "Total à payer CHF 1'243.15\nPayable jusqu'au 02.04.2026\n",
    ),
  });
  await expect(page.getByRole("button", { name: /bill\.txt/ })).toContainText("To review");
  await expect(page.getByText("Read without AI. Check it before you file it.")).toBeVisible();
  await expect(page.getByText(/1.243\.15/).first()).toBeVisible();
  await expect(page.getByText("Électricité Romande SA").first()).toBeVisible();
  await expect(page.getByLabel("Type")).toHaveText("Invoice");

  // With the keyboard, the member files it.
  await page.getByLabel("Title").fill("Electricity");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Filed in Documents")).toBeVisible();
  const found = await api("GET", "/api/documents?q=Electricity", owner.token);
  expect(found.json.items[0].kind).toBe("invoice");
});
