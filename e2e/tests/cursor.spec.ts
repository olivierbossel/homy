import { household, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

/** What a member can click on the page but doesn't show the pointer cursor, as text. */
async function withoutPointer(page: Page) {
  return page.evaluate(() => {
    const controls =
      "a[href], button, summary, select, [role=button], [role=tab], [role=switch], [role=checkbox], [role=radio], [role=option], [role=menuitem], [role=menuitemcheckbox], [role=menuitemradio]";
    const off = ":disabled, [aria-disabled=true], [data-disabled]:not([data-disabled=false])";
    const wrong: string[] = [];
    for (const el of document.querySelectorAll<HTMLElement>(controls)) {
      const box = el.getBoundingClientRect();
      if (!box.width || !box.height || el.closest(off) || el.matches(".cursor-grab")) continue;
      // The control and what is in it: a child with a cursor of its own would hide the pointer.
      for (const x of [el, ...el.querySelectorAll<HTMLElement>("*")]) {
        const cursor = getComputedStyle(x).cursor;
        if (cursor !== "pointer") {
          wrong.push(`${el.tagName} "${el.ariaLabel || el.textContent?.trim()}": ${cursor}`);
          break;
        }
      }
    }
    return wrong;
  });
}

test("everything clickable shows the pointer cursor, on every page", async ({ browser }) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  await upload("/api/documents", owner.token, {
    name: "lease.txt",
    type: "text/plain",
    bytes: "The lease of the flat.",
  });
  const page = await signedIn(browser, owner);
  for (const path of [
    "/",
    "/inbox",
    "/files",
    "/jobs",
    "/money",
    "/documents",
    "/calendar",
    "/contacts",
    "/shopping",
    "/photos",
    "/chores",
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
