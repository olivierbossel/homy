import { smallControls, withoutPointer } from "./comfort";
import { api, household, type Member, shareByLink, signedIn, upload } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

async function folder(m: Member, name: string, parent_id?: string) {
  const r = await api("POST", "/api/folders", m.token, { name, space: "mine", parent_id });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json.id as string;
}
async function document(m: Member, name: string, bytes: string, folder_id?: string) {
  const file = { name, type: "text/plain", bytes };
  const fields = { title: name, space: "mine", ...(folder_id && { folder_id }) };
  const r = await upload("/api/documents", m.token, file, fields);
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}
/** Someone with the link and no account. */
const visitor = async (browser: Browser) => (await browser.newContext()).newPage();
const token = async (m: Member) =>
  (await api("GET", "/api/files/shares", m.token)).json[0].token as string;
const item = (page: Page, name: string) =>
  page.getByTestId("shared-items").getByRole("listitem").filter({ hasText: name });

test("share a folder of documents by link, and let visitors change it", async ({ browser }) => {
  test.setTimeout(90_000);
  const { owner } = await household([]);
  const insurance = await folder(owner, "Insurance");
  await document(owner, "claim.txt", "a broken window", insurance);
  await document(owner, "old.txt", "expired", insurance);
  await document(owner, "secret.txt", "not shared");

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await page
    .getByRole("button", { name: /^Insurance/ })
    .first()
    .click({ button: "right" });
  await shareByLink(page);
  const dialog = page.getByRole("dialog", { name: "Share “Insurance”" });
  await dialog.getByLabel("Name of the link").fill("Papers for Zoe");
  // Visitors only look unless the member says otherwise.
  const allow = dialog.getByRole("switch", { name: "Allow changes" });
  await expect(allow).not.toBeChecked();
  await allow.focus();
  await page.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByTestId("share-links").getByText("Papers for Zoe")).toBeVisible();
  await expect(dialog.getByText("Visitors can make changes")).toBeVisible();

  const guest = await visitor(browser);
  await guest.goto(`/s/${await token(owner)}`);
  await expect(guest.getByRole("button", { name: "Papers for Zoe" })).toBeVisible();
  await expect(item(guest, "claim.txt")).toBeVisible();
  await expect(guest.getByText("secret.txt")).toHaveCount(0);
  expect(await smallControls(guest)).toEqual([]);
  expect(await withoutPointer(guest)).toEqual([]);

  // Edit, from the "…" with the keyboard.
  await item(guest, "claim.txt").getByRole("button", { name: "Actions for claim.txt" }).focus();
  await guest.keyboard.press("Enter");
  await guest.getByRole("menuitem", { name: "Edit" }).press("Enter");
  const editor = guest.getByTestId("file-editor");
  await editor.getByRole("textbox", { name: /claim\.txt/ }).click();
  await guest.keyboard.press("ControlOrMeta+End");
  await guest.keyboard.type(" and a door");
  await guest.keyboard.press("ControlOrMeta+s");
  await expect(editor.getByText("Saved")).toBeVisible();
  // The versions are the household's.
  await editor.getByRole("button", { name: "Actions for claim.txt" }).click();
  await expect(guest.getByRole("menuitem", { name: "Save as a copy" })).toBeVisible();
  await expect(guest.getByRole("menuitem", { name: /version/i })).toHaveCount(0);
  await guest.keyboard.press("Escape");
  await editor.getByRole("button", { name: "Close" }).click();
  await item(guest, "claim.txt").getByText("claim.txt").click();
  await expect(guest.getByText("a broken window and a door")).toBeVisible();
  await guest.getByRole("button", { name: "Back to Papers for Zoe" }).click();

  // Add, rename and delete.
  await guest
    .getByTestId("shared-add")
    .setInputFiles({ name: "photo.txt", mimeType: "text/plain", buffer: Buffer.from("the door") });
  await expect(guest.getByText("1 file added.")).toBeVisible();
  await item(guest, "photo.txt").click({ button: "right" });
  await guest.getByRole("menuitem", { name: "Rename" }).click();
  const rename = guest.getByRole("dialog", { name: "Rename “photo.txt”" });
  await expect(rename.getByLabel("File name")).toBeFocused();
  await guest.keyboard.type("door");
  await guest.keyboard.press("Enter");
  await expect(item(guest, "door.txt")).toBeVisible();
  await item(guest, "old.txt").click({ button: "right" });
  await guest.getByRole("menuitem", { name: "Delete" }).click();
  await guest
    .getByRole("dialog", { name: "Delete “old.txt”?" })
    .getByRole("button", { name: "Delete" })
    .click();
  await expect(item(guest, "old.txt")).toHaveCount(0);

  // From the Shared page, back to the folder.
  await page.goto("/shared");
  await page
    .getByTestId("shared-links")
    .getByRole("button", { name: /^More for/ })
    .click();
  await page.getByRole("menuitem", { name: "Show in Documents" }).click();
  await expect(page.getByRole("button", { name: /^door/ }).first()).toBeVisible();
  await expect(page.getByText("secret.txt")).toHaveCount(0);

  // The household sees it all, and can undo it.
  const now = await api("GET", `/api/documents?folder_id=${insurance}`, owner.token);
  const names = (now.json.items ?? now.json).map((d: { title: string }) => d.title).sort();
  expect(names).toEqual(["claim.txt", "door"]);
});

test("a link to one document only shows it, and the Shared page lists where it leads", async ({
  browser,
}) => {
  const { owner } = await household([]);
  await document(owner, "lease.txt", "two years");
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await page
    .getByRole("button", { name: /lease\.txt/ })
    .first()
    .click({ button: "right" });
  await shareByLink(page);
  const dialog = page.getByRole("dialog", { name: "Share “lease.txt”" });
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByTestId("share-links").getByText("Active")).toBeVisible();
  // As a code to scan.
  await dialog.getByRole("button", { name: "More for lease.txt" }).click();
  await page.getByRole("menuitem", { name: "Show QR code" }).click();
  await expect(page.getByRole("img", { name: "QR code of lease.txt" })).toBeVisible();

  const guest = await visitor(browser);
  await guest.goto(`/s/${await token(owner)}`);
  await expect(guest.getByText("two years")).toBeVisible();
  await expect(guest.getByRole("button", { name: "Edit" })).toHaveCount(0);

  await page.goto("/shared");
  const row = page.getByTestId("shared-links").getByRole("listitem");
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Show in Documents" }).click();
  await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
});

test("send a link by email, when Homy can @mobile", async ({ browser }) => {
  const { owner } = await household([]);
  await document(owner, "lease.txt", "two years");
  const page = await signedIn(browser, owner);
  // The tests' server has no public address; what it sends is tested in document_shares.rs.
  await page.route("**/api/shares/ways", (r) => r.fulfill({ json: { email: true } }));
  let sent: Record<string, unknown> = {};
  await page.route("**/api/shares/email", (r) => {
    sent = r.request().postDataJSON();
    return r.fulfill({ json: { sent: 2 } });
  });
  await page.goto("/documents");
  await page
    .getByRole("button", { name: /lease\.txt/ })
    .first()
    .click({ button: "right" });
  await page.getByRole("menuitem", { name: "Share…" }).click();
  await page.getByRole("tab", { name: "By email" }).click();
  const dialog = page.getByTestId("share-window");
  expect(await smallControls(page)).toEqual([]);
  await dialog.getByLabel("To", { exact: true }).fill("zoe@example.org,");
  await expect(dialog.getByRole("button", { name: "Remove zoe@example.org" })).toBeVisible();
  await dialog.getByLabel("To", { exact: true }).fill("max@example.org");
  await dialog.getByLabel("Message (optional)").fill("Here it is");
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.getByText("Sent to 2 people.")).toBeVisible();
  const [link] = (await api("GET", "/api/files/shares", owner.token)).json;
  expect(link.allow_edit).toBe(false);
  expect(sent).toEqual({
    kind: "files",
    link_id: link.id,
    to: ["zoe@example.org", "max@example.org"],
    message: "Here it is",
  });
});
