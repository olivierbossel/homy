import { household, signedIn, upload } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

async function listed(browser: Browser, width: number) {
  const { owner } = await household([]);
  for (const relative of ["lease.txt", "letter.txt", "Papers/will.txt"]) {
    const name = relative.split("/").at(-1) ?? relative;
    const r = await upload(
      "/api/files/upload",
      owner.token,
      { name, type: "text/plain", bytes: `The ${name}` },
      { path: "shared/Files", relative },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  const page = await signedIn(browser, owner, { viewport: { width, height: 900 } });
  await page.goto("/files?path=shared/Files");
  return page;
}
const pane = (page: Page) => page.getByTestId("files-pane-1");
const file = (page: Page, name: string) =>
  pane(page).getByRole("option", { name: new RegExp(`^${name}`) });

test("a click shows a file's information, a double click opens it", async ({ browser }) => {
  const page = await listed(browser, 1500);
  const info = page.getByRole("complementary", { name: "Info", exact: true });
  const dialog = page.getByRole("dialog");

  await file(page, "lease").click();
  await expect(info.getByRole("heading", { name: "lease.txt" })).toBeVisible();
  // The file itself, in small, and where it is.
  await expect(info.getByText("The lease.txt", { exact: true })).toBeVisible();
  await expect(info).toContainText("Family/lease.txt");
  await expect(dialog).toHaveCount(0);
  await file(page, "letter").click();
  await expect(info.getByRole("heading", { name: "letter.txt" })).toBeVisible();

  await info.getByRole("button", { name: "Open file" }).click();
  await expect(page.getByRole("dialog", { name: "letter.txt" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  await info.getByRole("button", { name: "Close the information" }).click();
  await expect(info).toHaveCount(0);
  await expect(pane(page)).toBeFocused();

  // Even at the end of the row, where the panel would come: it stays away.
  const box = await file(page, "lease").boundingBox();
  await file(page, "lease").dblclick({ position: { x: (box?.width ?? 0) - 8, y: 20 } });
  await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(info).toHaveCount(0);

  // The keys go on from the clicked file: the panel follows, Enter opens.
  await file(page, "lease").click();
  await expect(info.getByRole("heading", { name: "lease.txt" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(info.getByRole("heading", { name: "letter.txt" })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "letter.txt" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  // A folder opens with one click, and the panel of the file leaves.
  await file(page, "Papers").click();
  await expect(file(page, "will")).toBeVisible();
  await expect(info).toHaveCount(0);
});

test("search results show a file's information too", async ({ browser }) => {
  const page = await listed(browser, 1500);
  const info = page.getByTestId("files-info");
  await page.goto("/files?q=will");
  const result = page.getByTestId("files-search").getByRole("button", { name: /^will\.txt/ });
  await result.first().click();
  await expect(info.getByRole("heading", { name: "will.txt" })).toBeVisible();
  await expect(info).toContainText("Family/Papers/will.txt");
  await info.getByRole("button", { name: "Close the information" }).click();
  await expect(info).toHaveCount(0);
  await expect(result.first()).toBeFocused();
  await page.keyboard.press("Space");
  await expect(info).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "will.txt" })).toBeVisible();
});

test("the last column has the information, also for a file of a folder above", async ({
  browser,
}) => {
  const page = await listed(browser, 1500);
  await page.goto("/files?path=shared/Files/Papers&view=columns");
  const above = pane(page).getByRole("button", { name: /^lease/ });
  const column = page.getByTestId("files-column-info");

  await above.dblclick();
  await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await above.click();
  await expect(column.getByRole("heading", { name: "lease.txt" })).toBeVisible();
  await column.getByRole("button", { name: "Open file" }).click();
  await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
});

for (const width of [390, 1280])
  test(`without room beside the list, the information is in a drawer (${width}) @mobile`, async ({
    browser,
  }) => {
    const page = await listed(browser, width);
    // The first click moves nothing: the second one lands on the same file.
    const lease = page.locator('[data-path="shared/Files/lease.txt"]');
    const before = await lease.boundingBox();
    await lease.click();
    expect(await lease.boundingBox()).toEqual(before);
    const drawer = page.getByTestId("files-info");
    await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
    await expect(drawer.getByText("The lease.txt", { exact: true })).toBeVisible();
    await drawer.getByRole("button", { name: "Open file" }).click();
    await expect(drawer).toHaveCount(0);
    await expect(page.getByRole("dialog", { name: "lease.txt" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    await file(page, "letter").dblclick();
    await expect(page.getByRole("dialog", { name: "letter.txt" })).toBeVisible();
    await expect(drawer).toHaveCount(0);
  });
