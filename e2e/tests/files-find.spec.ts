import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn, upload } from "./helpers";

async function put(token: string, folder: string, name: string, bytes = "hello") {
  const r = await upload(
    "/api/files/upload",
    token,
    { name, type: "text/plain", bytes },
    { path: folder, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

async function doc(token: string, name: string, bytes: string, space: string) {
  const r = await upload("/api/documents", token, { name, type: "text/plain", bytes }, { space });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const option = (page: Page, name: string) =>
  page.getByTestId("files-pane-1").getByRole("option", { name: new RegExp(`^${name}`) });
const nav = (page: Page) => page.getByRole("navigation", { name: "Folders" });

test("search finds files by name and by text, only where the member can look", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  if (!ana) throw new Error("no member");
  const mkdir = await api("POST", "/api/files/folders", owner.token, {
    parent: "shared/Files",
    name: "Garden plans",
  });
  expect(mkdir.status, JSON.stringify(mkdir.json)).toBe(201);
  await put(owner.token, "shared/Files/Garden plans", "garden-budget.txt");
  await doc(owner.token, "lease.txt", "rental contract for the flat in Lausanne", "family");
  await doc(owner.token, "garden-secret.txt", "mine only", "mine");

  const page = await signedIn(browser, owner);
  await page.goto("/files");
  // `/` goes to the search box.
  await page.getByTestId("files-pane-1").focus();
  await page.keyboard.press("/");
  const box = page.getByRole("searchbox", { name: "Search files" });
  await expect(box).toBeFocused();
  await box.fill("GARDEN");
  const results = page.getByTestId("files-search");
  await expect(results.getByText("Garden plans", { exact: true })).toBeVisible();
  await expect(results.getByText("garden-budget.txt")).toBeVisible();
  await expect(results.getByText("garden secret.txt")).toBeVisible();
  // Where each one is.
  await expect(results.getByText("shared › Files › Garden plans")).toBeVisible();

  // Only folders.
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "Folder", exact: true }).click();
  await expect(results.getByText("garden-budget.txt")).toHaveCount(0);
  await expect(results.getByText("Garden plans", { exact: true })).toBeVisible();
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "Any kind" }).click();

  // Show in folder goes back to the panes, on the file.
  await results.getByText("garden-budget.txt").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Show in folder" }).click();
  await expect(results).toHaveCount(0);
  await expect(option(page, "garden-budget\\.txt")).toHaveAttribute("aria-selected", "true");
  await expect(box).toHaveValue("");

  // A document by the words in it (once its text is read).
  await box.fill("contract");
  await expect(page.getByTestId("files-search").getByText("lease.txt")).toBeVisible({
    timeout: 20_000,
  });
  await expect(page.getByText("found in its text")).toBeVisible();
  // Escape closes the results.
  await box.press("Escape");
  await expect(page.getByTestId("files-search")).toHaveCount(0);

  // Ana doesn't find what is private to Nora.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/files?q=garden");
  const hers = anaPage.getByTestId("files-search");
  await expect(hers.getByText("garden-budget.txt")).toBeVisible();
  await expect(hers.getByText("garden secret.txt")).toHaveCount(0);
});

test("favorites pin folders and files, and recents remember what was opened", async ({
  browser,
}) => {
  const { owner } = await household([]);
  await api("POST", "/api/files/folders", owner.token, { parent: "shared/Files", name: "Taxes" });
  await put(owner.token, "shared/Files/Taxes", "return-2026.txt", "tax return");
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");

  // A folder pinned from its menu shows in Favorites and opens from there.
  await expect(nav(page).getByText("Pin folders and files from their menu.")).toBeVisible();
  await option(page, "Taxes").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Add to Favorites" }).click();
  const favorites = page.getByTestId("files-favorites");
  await expect(favorites.getByRole("button", { name: "Taxes", exact: true })).toBeVisible();
  await page.goto("/files?path=shared");
  await page
    .getByTestId("files-favorites")
    .getByRole("button", { name: "Taxes", exact: true })
    .click();
  await expect(option(page, "return-2026\\.txt")).toBeVisible();

  // Opening a file adds it to Recents.
  await option(page, "return-2026\\.txt").dblclick();
  await expect(page.getByRole("dialog").getByText("tax return")).toBeVisible();
  await page.keyboard.press("Escape");
  await nav(page).getByRole("button", { name: "Recents" }).click();
  const recents = page.getByTestId("files-recent");
  await expect(recents.getByText("return-2026.txt")).toBeVisible();
  await expect(recents.getByText("shared › Files › Taxes")).toBeVisible();

  // Pinned from Recents, then unpinned from Favorites.
  await recents.getByText("return-2026.txt").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Add to Favorites" }).click();
  await expect(
    page
      .getByTestId("files-favorites")
      .getByRole("button", { name: "return-2026.txt", exact: true }),
  ).toBeVisible();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page
    .getByTestId("files-favorites")
    .getByRole("button", { name: "Taxes", exact: true })
    .click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove from Favorites" }).click();
  await expect(
    page.getByTestId("files-favorites").getByRole("button", { name: "Taxes", exact: true }),
  ).toHaveCount(0);
  // A file favorite opens its folder, with the file selected.
  await page
    .getByTestId("files-favorites")
    .getByRole("button", { name: "return-2026.txt", exact: true })
    .click();
  await expect(option(page, "return-2026\\.txt")).toHaveAttribute("aria-selected", "true");
});
