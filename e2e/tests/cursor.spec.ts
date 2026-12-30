import { withoutPointer } from "./comfort";
import { externalApp, household, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

test("everything clickable shows the pointer cursor, on every page", async ({ browser }) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  await upload("/api/documents", owner.token, {
    name: "lease.txt",
    type: "text/plain",
    bytes: "The lease of the flat.",
  });
  await externalApp(owner);
  const page = await signedIn(browser, owner);
  for (const path of [
    "/",
    "/inbox",
    "/files",
    "/jobs",
    "/shared",
    "/money",
    "/documents",
    "/calendar",
    "/contacts",
    "/shopping",
    "/photos",
    "/todo",
    "/chores",
    "/rewards",
    "/x/homy.meters",
    "/settings",
    "/household",
  ]) {
    await page.goto(path);
    await expect(page.locator("main h1").first()).toBeVisible();
    await page.waitForLoadState("networkidle");
    expect(await withoutPointer(page), path).toEqual([]);
  }
});

test("the folder list, a document and its menu show the pointer; what is off does not", async ({
  browser,
}) => {
  const { owner } = await household();
  await upload("/api/documents", owner.token, {
    name: "lease.txt",
    type: "text/plain",
    bytes: "The lease of the flat.",
  });
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  const folders = page.getByRole("navigation", { name: "Folders" });
  await expect(folders.getByRole("button", { name: "All documents" })).toHaveCSS(
    "cursor",
    "pointer",
  );
  const doc = page.getByRole("button", { name: /^lease/ });
  await expect(doc).toHaveCSS("cursor", "pointer");
  await expect(page.getByRole("searchbox").first()).toHaveCSS("cursor", "text");

  await doc.click({ button: "right" });
  await expect(page.getByRole("menuitem").first()).toHaveCSS("cursor", "pointer");
  expect(await withoutPointer(page)).toEqual([]);
  await page.keyboard.press("Escape");

  // The editor, over the page: its bar, its tools and its views.
  await doc.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const editor = page.getByTestId("file-editor");
  await expect(editor.getByRole("textbox", { name: /^Content of/ })).toHaveCSS("cursor", "text");
  expect(await withoutPointer(page)).toEqual([]);
  await editor.getByRole("button", { name: "Close the editor" }).click();
  await expect(editor).toHaveCount(0);

  // A button that can't be used yet: nothing picked in the add window.
  await page.getByRole("button", { name: "Upload" }).first().click();
  const add = page.getByRole("dialog").locator("button:disabled").first();
  await expect(add).toBeVisible();
  await expect(add).not.toHaveCSS("cursor", "pointer");
});
