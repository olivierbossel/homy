import { externalApp, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** What has focus: its accessible text, whether focus shows, and whether it can be seen. */
async function focused(page: Page) {
  return page.evaluate(() => {
    const el = document.activeElement as HTMLElement | null;
    if (!el || el === document.body) return null;
    // An input group draws the outline around the group, not around its field.
    const group = el.closest<HTMLElement>("[data-slot=input-group]");
    const ring = group && el.dataset.slot === "input-group-control" ? group : el;
    const style = getComputedStyle(ring);
    const box = el.getBoundingClientRect();
    return {
      label: (el.getAttribute("aria-label") || el.textContent || el.tagName).trim().slice(0, 60),
      tag: el.tagName,
      outline: style.outlineStyle !== "none" && Number.parseFloat(style.outlineWidth) >= 2,
      visible: box.width > 0 && box.height > 0,
    };
  });
}

test("Skip to content is the first Tab stop and lands in the page", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Modules" })).toBeVisible();

  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(page.locator("main")).toBeFocused();

  // The next Tab is inside the page, not back in the sidebar.
  await page.keyboard.press("Tab");
  expect(await page.evaluate(() => !!document.activeElement?.closest("main"))).toBe(true);
});

test("keyboard focus shows an outline; a click does not", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  const create = page.getByRole("button", { name: "New contact" });
  await expect(create).toBeVisible();

  await create.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(create).toBeFocused();
  expect(await focused(page)).toMatchObject({ outline: true });

  // A click on a button that stays on the page: focused, but no outline.
  const favourites = page.getByRole("button", { name: "Favourites" });
  await favourites.click();
  await expect(favourites).toBeFocused();
  expect(await focused(page)).toMatchObject({ outline: false });
});

test("g and a letter open a module; ? lists the shortcuts", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Modules" })).toBeVisible();

  await page.keyboard.press("g");
  await page.keyboard.press("i");
  await expect(page).toHaveURL(/\/inbox$/);
  await expect(page.locator("main")).toBeFocused();

  await page.keyboard.press("g");
  await page.keyboard.press("s");
  await expect(page).toHaveURL(/\/shopping$/);
  // Typing in a field never triggers a shortcut.
  await page.getByRole("textbox", { name: "Add" }).fill("gi");
  await expect(page).toHaveURL(/\/shopping$/);
  await page.getByRole("textbox", { name: "Add" }).blur();

  await page.keyboard.press("g");
  await page.keyboard.press("h");
  await expect(page).toHaveURL(/\/household/);

  await page.keyboard.press("?");
  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText("Go to")).toBeVisible();
  await expect(dialog.getByText("Photos")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();

  // Files has shortcuts of its own: ? shows those instead.
  await page.keyboard.press("g");
  await page.keyboard.press("f");
  await expect(page).toHaveURL(/\/files/);
  await page.keyboard.press("?");
  const files = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(files.getByText("Quick Look").first()).toBeVisible();
  await expect(files.getByText("Go to", { exact: true })).toHaveCount(0);
});

test("a click on a tab shows no outline; the arrows do", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  const tab = (name: string) => page.getByRole("tab", { name, exact: true });

  // The first click on the page, then from one tab to another.
  for (const name of ["Week", "Day"]) {
    await tab(name).click();
    await expect(tab(name)).toBeFocused();
    expect(await focused(page)).toMatchObject({ label: name, outline: false });
  }

  // From the clicked tab, the keyboard shows where it is again.
  await page.keyboard.press("ArrowRight");
  await expect(tab("Week")).toBeFocused();
  expect(await focused(page)).toMatchObject({ label: "Week", outline: true });

  // And a click after the keyboard hides it.
  await tab("Day").click();
  await expect(tab("Day")).toBeFocused();
  expect(await focused(page)).toMatchObject({ label: "Day", outline: false });
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  await expect(tab("Day")).toBeFocused();
  expect(await focused(page)).toMatchObject({ label: "Day", outline: true });
});

test("Shift+F10 opens the actions of the item that has focus", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await page.getByRole("textbox", { name: "Add" }).fill("Bread");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  const item = page.getByRole("listitem").filter({ hasText: "Bread" });
  await expect(item).toBeVisible();

  // Any control inside the item: the menu belongs to the item around it.
  await item.locator("button, [role=checkbox], input").first().focus();
  await page.keyboard.press("Shift+F10");
  const menu = page.getByRole("menu");
  await expect(menu).toBeVisible();
  // The first action has focus, so arrows and Enter work straight away.
  await expect(menu.getByRole("menuitem").first()).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
});

test("arrow keys move through a list; Home and End jump to its ends", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await page.getByRole("textbox", { name: "Add" }).fill("apples, bread, cheese");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  const tick = (name = "") => page.getByLabel(name, { exact: true });
  await expect(tick("Cheese")).toBeVisible();

  const order = await page
    .locator("main [data-arrow-nav] li button[aria-pressed]")
    .evaluateAll((els) => els.map((el) => el.getAttribute("aria-label") ?? ""));
  await tick(order[0]).focus();
  await page.keyboard.press("ArrowDown");
  await expect(tick(order[1])).toBeFocused();
  await page.keyboard.press("End");
  await expect(tick(order[2])).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(tick(order[1])).toBeFocused();
  await page.keyboard.press("Home");
  await expect(tick(order[0])).toBeFocused();
});

/** Every module and settings page: each Tab stop can be seen and shows the focus outline. */
test("every page can be walked with Tab, focus always visible", async ({ browser }) => {
  test.setTimeout(120_000);
  const { owner } = await household();
  await externalApp(owner);
  const page = await signedIn(browser, owner);
  const paths = [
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
    "/todo",
    "/photos",
    "/chores",
    "/rewards",
    "/x/homy.meters",
    "/settings",
    "/household",
    "/household/logs",
  ];
  const problems: string[] = [];
  for (const path of paths) {
    await page.goto(path);
    await expect(page.locator("main")).not.toBeEmpty();
    await page.waitForLoadState("networkidle");
    await page.locator("main").focus();
    for (let i = 0; i < 60; i++) {
      await page.keyboard.press("Tab");
      const f = await focused(page);
      if (!f) break;
      if (!f.visible) problems.push(`${path}: hidden Tab stop "${f.label}" (${f.tag})`);
      else if (!f.outline) problems.push(`${path}: no focus outline on "${f.label}" (${f.tag})`);
    }
  }
  expect(problems).toEqual([]);
});
