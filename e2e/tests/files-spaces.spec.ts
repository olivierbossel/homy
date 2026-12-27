import { api, household, signedIn, spaceSelector, toggleSpace, upload } from "./helpers";
import { expect, type Page, test } from "./test";

async function put(token: string, folder: string, name: string) {
  const r = await upload(
    "/api/files/upload",
    token,
    { name, type: "text/plain", bytes: "hello" },
    { path: folder, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const pane = (page: Page) => page.getByTestId("files-pane-1");
const option = (page: Page, name: RegExp) => pane(page).getByRole("option", { name });
const tree = (page: Page) => page.getByRole("navigation", { name: "Folders" });
const crumbs = (page: Page) => page.getByRole("navigation", { name: "Folder", exact: true });
/** The names at the top of Files, in order (the first line of each row). */
const top = (page: Page) =>
  pane(page)
    .getByRole("option")
    .evaluateAll((rows) => rows.map((r) => r.getAttribute("data-path")));

test("Files shows the selected spaces under their own names", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller", child: true },
  ]);
  const [dad, lea] = members;
  const parents = await api("POST", "/api/spaces", mom.token, {
    name: "Parents",
    members: [{ user_id: dad.id, role: "edit" }],
  });
  expect(parents.status, JSON.stringify(parents.json)).toBe(201);
  await put(mom.token, "shared/Files", "keys.txt");
  await put(mom.token, "spaces/Parents/Files", "gift.txt");
  await put(lea.token, "Léa Keller/Files", "poem.txt");

  // Dad: Mine and Family, each with who sees it. No folder names of the storage.
  const page = await signedIn(browser, dad);
  await page.goto("/files");
  await expect(option(page, /^Mine/)).toContainText("Only you can see it.");
  await expect(option(page, /^Family/)).toContainText("Everyone in the household can see it.");
  expect(await top(page)).toEqual(["Marc Keller", "shared"]);
  await expect(tree(page).getByRole("button", { name: "Family", exact: true })).toBeVisible();
  await expect(tree(page).getByText(/^(shared|spaces|Marc Keller)$/)).toHaveCount(0);

  // Parents, once selected, is at the top like the others; everyone else's spaces never are.
  await spaceSelector(page).click();
  await expect(page.getByRole("menuitemcheckbox", { name: /Parents/ })).toBeVisible();
  await expect(page.getByRole("menuitemcheckbox", { name: /’s space/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await toggleSpace(page, "Parents");
  await expect(option(page, /^Parents/)).toContainText("Shared with");
  await option(page, /^Parents/).click();
  await option(page, /^Files/).click();
  await expect(option(page, /^gift\.txt/)).toBeVisible();

  // Its breadcrumb is one step under Files, and going up twice is back at the top.
  await expect(crumbs(page).getByRole("button", { name: "Parents", exact: true })).toBeVisible();
  await expect(crumbs(page).getByRole("button", { name: "spaces" })).toHaveCount(0);
  await pane(page).focus();
  await page.keyboard.press("Backspace");
  await expect(option(page, /^Files/)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Backspace");
  await expect(option(page, /^Parents/)).toHaveAttribute("aria-selected", "true");
  await expect(page).not.toHaveURL(/path=/);

  // With the keyboard: up to Family, then in.
  await page.keyboard.press("ArrowUp");
  await expect(option(page, /^Family/)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/path=shared/);

  // The path can be typed with those names, or with the real ones.
  const typePath = async (path: string) => {
    const nav = crumbs(page);
    const box = await nav.boundingBox();
    if (!box) throw new Error("no breadcrumb");
    await nav.dblclick({ position: { x: box.width - 4, y: box.height / 2 } });
    const field = page.getByRole("textbox", { name: "Path" });
    await field.fill(path);
    await field.press("Enter");
  };
  await typePath("Parents/Files");
  await expect(option(page, /^gift\.txt/)).toBeVisible();
  await typePath("shared/Files");
  await expect(option(page, /^keys\.txt/)).toBeVisible();
});

test("a parent sees a child's files only once they select them", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Léa Keller", child: true }]);
  const [lea] = members;
  await put(lea.token, "Léa Keller/Files", "poem.txt");
  await put(mom.token, "shared/Files", "poem for all.txt");

  const page = await signedIn(browser, mom);
  await page.goto("/files");
  await expect(option(page, /^Family/)).toBeVisible();
  expect(await top(page)).toEqual(["Nora Keller", "shared"]);

  // Not in the search either.
  const search = page.getByRole("searchbox", { name: "Search files" });
  await search.fill("poem");
  const results = page.getByTestId("files-search");
  await expect(results.getByText("poem for all.txt")).toBeVisible();
  await expect(results.getByText("poem.txt", { exact: true })).toHaveCount(0);

  // Selected: listed last, under her name, and found, with where it is.
  await toggleSpace(page, "Léa");
  await expect(results.getByText("poem.txt", { exact: true })).toBeVisible();
  await expect(results.getByText("Léa’s space › Files")).toBeVisible();
  await search.fill("");
  await expect(option(page, /^Léa/)).toContainText("Private to Léa Keller");
  expect(await top(page)).toEqual(["Nora Keller", "shared", "Léa Keller"]);

  // `spaces` is only a folder on storages: it opens the top.
  await page.goto("/files?path=spaces");
  await expect(option(page, /^Mine/)).toBeVisible();
});
