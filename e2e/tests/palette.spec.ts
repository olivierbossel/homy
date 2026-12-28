import { api, household, type Member, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The command palette: ⌘P or ⌘K (Ctrl elsewhere), from any screen, with the keyboard alone. */
const palette = (page: Page) => page.getByRole("dialog", { name: "Search and commands" });
const field = (page: Page) => palette(page).getByRole("combobox");
const option = (page: Page, name: string | RegExp) => palette(page).getByRole("option", { name });
/** The row Enter picks. */
const current = (page: Page) => palette(page).locator('[role=option][aria-selected="true"]');

/** Open the palette, as a member does, and type. */
async function type(page: Page, text: string) {
  await page.keyboard.press("ControlOrMeta+p");
  await expect(field(page)).toBeFocused();
  await page.keyboard.type(text);
}

async function start(browser: Parameters<typeof signedIn>[0], member: Member, path = "/") {
  const page = await signedIn(browser, member);
  await page.goto(path);
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  return page;
}

test("⌘P and ⌘K open and close it, and focus goes back", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner, "/contacts");
  const create = page.getByRole("button", { name: "New contact" });
  await create.focus();
  for (const key of ["p", "k"]) {
    await page.keyboard.press(`ControlOrMeta+${key}`);
    await expect(field(page)).toBeFocused();
    await page.keyboard.press(`ControlOrMeta+${key}`);
    await expect(palette(page)).toHaveCount(0);
    await expect(create).toBeFocused();
  }
  // Before typing: what the page does, the places, what can be added, and Homy.
  await page.keyboard.press("ControlOrMeta+p");
  await expect(current(page)).toContainText("New contact");
  await expect(option(page, "Calendar")).toBeVisible();
  await expect(option(page, /^New event/)).toBeAttached();
  await expect(option(page, "Ask Homy")).toBeAttached();
  await page.keyboard.press("Escape");
  await expect(palette(page)).toHaveCount(0);
});

test("goes to an app, a part of it and a settings page", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner);
  await type(page, "budg");
  await expect(current(page)).toContainText("Budget");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/money\/budget$/);
  await expect(page.locator("main")).toBeFocused();

  // By another word for it, and by where it is.
  await type(page, "dark theme");
  await expect(current(page)).toContainText("Preferences");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/settings\/preferences$/);
  await type(page, "household members");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/household\/members$/);
});

test("does what the page does, once the palette is gone", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner, "/photos");
  await type(page, "new album");
  await expect(current(page)).toContainText("On this page");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "New album" });
  await expect(dialog).toBeVisible();
  // The window it opened has the focus and keeps it.
  await page.keyboard.type("Summer");
  await expect(dialog.getByRole("textbox").first()).toHaveValue("Summer");
});

test("adds something from anywhere", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner, "/contacts");
  await type(page, "new event");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/calendar$/);
  await expect(page.getByRole("dialog", { name: "New event" })).toBeVisible();
  await page.keyboard.press("Escape");
  for (const [text, path, name] of [
    ["new contact", /\/contacts$/, "New contact"],
    ["new bill", /\/money\/bills$/, "New bill"],
    ["add subscription", /\/money\/recurring$/, "Add subscription"],
    ["add account", /\/money\/accounts$/, "Add account"],
    ["new goal", /\/money\/goals$/, "New goal"],
    ["new chore", /\/chores$/, "New chore"],
    ["new list", /\/shopping$/, "New list"],
    ["scan a document", /\/documents$/, "Scan a document"],
    ["add photos", /\/photos$/, "Add photos"],
  ] as const) {
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await type(page, text);
    await expect(current(page), text).toContainText(name);
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(path);
    await expect(page.getByRole("dialog", { name }), text).toBeVisible();
    await page.keyboard.press("Escape");
  }
});

test("switches spaces and households, and shows the shortcuts", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner);
  await type(page, "only family");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Spaces: Family" })).toBeVisible();
  await type(page, "all spaces");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Spaces: Mine, Family" })).toBeVisible();

  const other = await api("POST", "/api/households", owner.token, { name: "Chalet" });
  expect(other.status, JSON.stringify(other.json)).toBe(201);
  await page.reload();
  await type(page, "chalet");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: /Chalet/ })).toBeVisible();

  await type(page, "shortcuts");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
});

test("asks Homy: last, first for a question, first from the Ask bar", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner);
  await type(page, "calendar");
  await expect(palette(page).getByRole("option").last()).toHaveText("Ask Homy “calendar”");
  await page.keyboard.type("?");
  await expect(palette(page).getByRole("option").first()).toHaveText("Ask Homy “calendar?”");
  await expect(current(page)).toHaveText("Ask Homy “calendar?”");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Ask Homy anything…" }).click();
  await expect(current(page)).toHaveText("Ask Homy");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Ask Homy" })).toBeVisible();
});

test("what a member uses moves up", async ({ browser }) => {
  const { owner } = await household();
  const page = await start(browser, owner);
  await type(page, "new");
  await expect(current(page)).toContainText("New event");
  await page.keyboard.type(" contact");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "New contact" })).toBeVisible();
  await page.goto("/");
  await type(page, "new");
  await expect(current(page)).toContainText("New contact");
});

test("an app turned off and a plain member's limits", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Lea" }], ["calendar", "chores"]);
  const page = await start(browser, owner);
  await type(page, "contact");
  await expect(option(page, /contact/i)).toHaveCount(1); // Only "Ask Homy “contact”".
  await page.keyboard.press("Escape");

  const lea = await start(browser, members[0] as Member);
  await type(lea, "new");
  await expect(option(lea, /^New event/)).toBeVisible();
  await expect(option(lea, /^New chore/)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await lea.keyboard.press("Escape");
  await type(lea, "storage");
  await expect(option(lea, /^Storage/)).toHaveCount(0);
});

test("a tap away on a phone @mobile", async ({ browser, isMobile }) => {
  test.skip(!isMobile);
  const { owner } = await household();
  const page = await start(browser, owner);
  await page.getByRole("button", { name: "Search and commands" }).click();
  await field(page).fill("shopping");
  await option(page, /^Shopping/)
    .first()
    .click();
  await expect(page).toHaveURL(/\/shopping$/);
});
