import { household, signedIn, upload } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

async function listed(browser: Browser, width: number) {
  const { owner } = await household([]);
  for (const name of ["lease.txt", "letter.txt"]) {
    const r = await upload(
      "/api/documents",
      owner.token,
      { name, type: "text/plain", bytes: `The ${name}` },
      { tags: name === "lease.txt" ? "flat" : "" },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  const page = await signedIn(browser, owner, { viewport: { width, height: 900 } });
  await page.goto("/documents");
  return page;
}
const row = (page: Page, name: string) =>
  page.getByRole("button", { name: new RegExp(`^${name}`) });

test("a click shows a document's information, a double click opens it", async ({ browser }) => {
  const page = await listed(browser, 1500);
  const info = page.getByRole("complementary", { name: "Information" });
  const dialog = page.getByRole("dialog");

  await row(page, "lease").click();
  await expect(info.getByRole("heading", { name: "lease" })).toBeVisible();
  await expect(info).toContainText("lease.txt");
  // The file itself, in small.
  await expect(info.getByText("The lease.txt", { exact: true })).toBeVisible();
  await expect(info).toContainText("#flat");
  await expect(dialog).toHaveCount(0);
  await row(page, "letter").click();
  await expect(info.getByRole("heading", { name: "letter" })).toBeVisible();
  await expect(info.getByText("The letter.txt", { exact: true })).toBeVisible();

  await info.getByRole("button", { name: "Open file" }).click();
  await expect(page.getByRole("dialog", { name: "letter" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  await info.getByRole("button", { name: "Close the information" }).click();
  await expect(info).toHaveCount(0);
  await expect(row(page, "letter")).toBeFocused();

  // Even at the end of the row, where the panel would come: it stays away.
  const box = await row(page, "lease").boundingBox();
  await row(page, "lease").dblclick({ position: { x: (box?.width ?? 0) - 8, y: 20 } });
  await expect(page.getByRole("dialog", { name: "lease" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(info).toHaveCount(0);

  // With the keyboard: Space for the information, Enter to open.
  await row(page, "lease").focus();
  await page.keyboard.press("Space");
  await expect(info.getByRole("heading", { name: "lease" })).toBeVisible();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "lease" })).toBeVisible();
});

test("on a phone the information is in a drawer @mobile", async ({ browser }) => {
  const page = await listed(browser, 390);
  await row(page, "lease").click();
  const drawer = page.getByRole("dialog", { name: "lease" });
  await expect(drawer).toContainText("#flat");
  await expect(drawer.getByText("The lease.txt", { exact: true })).toBeVisible();
  await expect(drawer.getByRole("textbox")).toHaveCount(0);
  await drawer.getByRole("button", { name: "Open file" }).click();
  await expect(drawer.getByLabel("Title")).toHaveValue("lease");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await row(page, "letter").dblclick();
  await expect(page.getByRole("dialog", { name: "letter" }).getByLabel("Title")).toBeVisible();
});
