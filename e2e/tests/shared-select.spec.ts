import { api, household, type Member, signedIn } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

// The Shared page: several rows picked, and one action for all of them.

async function made(member: Member, path: string, body: object) {
  const r = await api("POST", path, member.token, body);
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json;
}
const list = (member: Member, name: string) =>
  made(member, "/api/shopping/lists", { name, space: "family" });
const folderLink = async (member: Member, name: string) => {
  await made(member, "/api/files/folders", { parent: "shared/Files", name });
  return made(member, "/api/files/shares", { path: `shared/Files/${name}` });
};
const calendarLink = async (member: Member, name: string) => {
  const calendar = await made(member, "/api/calendars", { name, space: "family" });
  return made(member, "/api/calendar-shares", { calendar_ids: [calendar.id] });
};
/** The lists a member sees in all their spaces: one made for them isn't selected by itself. */
const lists = async (member: Member) => {
  const spaces = (await api("GET", "/api/spaces", member.token)).json as { id: string }[];
  const view = { selected: spaces.map((s) => s.id) };
  const r = await api("PUT", "/api/spaces/view", member.token, view);
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  return JSON.stringify((await api("GET", "/api/shopping/lists", member.token)).json);
};

const links = (page: Page) => page.getByTestId("shared-links").getByRole("listitem");
const items = (page: Page) => page.getByTestId("shared-items").getByRole("listitem");
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
/** An action of the floating bar. */
const act = (page: Page, name: string) =>
  page.getByRole("group", { name: / selected$/ }).getByRole("button", { name, exact: true });
const box = (page: Page, name: string) => page.getByRole("checkbox", { name: `Select ${name}` });

async function open(browser: Browser, member: Member, tab = "") {
  const page = await signedIn(browser, member);
  await page.goto(`/shared${tab}`);
  return page;
}

test("stop links of two kinds at once, then delete them for good", async ({ browser }) => {
  const { owner } = await household([]);
  await folderLink(owner, "Plans");
  await calendarLink(owner, "School");
  await folderLink(owner, "Recipes");
  const page = await open(browser, owner);
  await expect(links(page)).toHaveCount(3);

  await button(page, "Select").click();
  await expect(page.getByText("0 selected")).toBeVisible();
  await links(page).filter({ hasText: "Plans" }).click();
  await box(page, "School").click();
  await expect(page.getByText("2 selected")).toBeVisible();
  await expect(act(page, "Approve")).toHaveCount(0);

  await act(page, "Stop").click();
  const dialog = page.getByRole("dialog", { name: "Stop 2 links?" });
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("2 selected")).toBeVisible();
  await expect(links(page)).toHaveCount(3);

  // A picked row's context menu is about all of them.
  await links(page).filter({ hasText: "School" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Stop" }).click();
  await dialog.getByRole("button", { name: "Stop" }).click();
  await expect(page.getByText("2 links stopped.")).toBeVisible();
  await expect(links(page)).toHaveCount(1);
  await expect(links(page)).toContainText("Recipes");
  await expect(button(page, "Select")).toBeFocused();

  await page.getByRole("switch", { name: "Stopped and expired" }).click();
  await expect(links(page)).toHaveCount(2);
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await act(page, "Delete for good").click();
  await page
    .getByRole("dialog", { name: "Delete 2 links for good?" })
    .getByRole("button", { name: "Delete for good" })
    .click();
  await expect(links(page)).toHaveCount(0);
  expect((await api("GET", "/api/files/shares", owner.token)).json).toHaveLength(1);
  expect((await api("GET", "/api/calendar-shares", owner.token)).json).toEqual([]);
});

test("copy the addresses of the picked links", async ({ browser }) => {
  const { owner } = await household([]);
  const made = [await folderLink(owner, "Plans"), await folderLink(owner, "Recipes")];
  const page = await open(browser, owner);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await act(page, "Copy links").click();
  await expect(page.getByText("2 links copied.")).toBeVisible();
  const copied = (await page.evaluate(() => navigator.clipboard.readText())).split("\n");
  expect(copied).toHaveLength(2);
  for (const l of made) expect(copied.some((a) => a.endsWith(l.token))).toBe(true);
});

test("a manager approves a child's links together", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo", child: true }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  for (const name of ["Drawings", "Games"]) {
    await made(owner, "/api/files/folders", { parent: "shared/Files", name });
    const link = await made(leo, "/api/files/shares", { path: `shared/Files/${name}` });
    expect(link.status).toBe("pending");
  }

  // Not the child, who only sees that they wait.
  const his = await open(browser, leo);
  await button(his, "Select").click();
  await act(his, "Select all").click();
  await expect(his.getByText("2 selected")).toBeVisible();
  await expect(act(his, "Approve")).toHaveCount(0);

  const page = await open(browser, owner);
  await page.getByRole("switch", { name: "Everyone's links" }).click();
  await expect(links(page)).toHaveCount(2);
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await act(page, "Approve").click();
  await expect(page.getByText("2 links approved.")).toBeVisible();
  const now = (await api("GET", "/api/files/shares", leo.token)).json;
  expect(now.map((l: { status: string }) => l.status)).toEqual(["active", "active"]);
});

test("one that fails stays picked, and the others go through", async ({ browser }) => {
  const { owner } = await household([]);
  await folderLink(owner, "Plans");
  const stuck = await folderLink(owner, "Recipes");
  await folderLink(owner, "Garden");
  const page = await open(browser, owner);
  await page.route(`**/api/files/shares/${stuck.id}`, (route) => route.abort());
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await act(page, "Stop").click();
  await page.getByRole("dialog").getByRole("button", { name: "Stop" }).click();
  await expect(page.getByText("1 couldn't be changed.")).toBeVisible();
  await expect(page.getByText("2 links stopped.", { exact: false })).toBeVisible();
  await expect(links(page)).toHaveCount(1);
  await expect(box(page, "Recipes")).toBeChecked();
  await expect(page.getByText("1 selected")).toBeVisible();
});

test("only me for several, and back @mobile", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo" }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  await list(owner, "Groceries");
  await list(owner, "Hardware");
  await made(owner, "/api/files/folders", { parent: "shared/Files", name: "Shed" });
  const page = await open(browser, owner, "?tab=homy");
  await expect(items(page)).toHaveCount(3);
  await button(page, "Select").click();
  await items(page).filter({ hasText: "Groceries" }).click();
  await items(page).filter({ hasText: "Shed" }).click();
  await expect(page.getByText("2 selected")).toBeVisible();
  // A phone and a narrow window keep the rest in "…".
  const more = act(page, "More actions");
  if (await more.isVisible()) {
    await more.click();
    await page.getByRole("menuitem", { name: "Only me" }).click();
  } else await act(page, "Only me").click();
  await expect(page.getByText("Only you see 2 items now.")).toBeVisible();
  await expect(items(page)).toHaveCount(1);
  expect(await lists(leo)).not.toContain("Groceries");
  await button(page, "Undo").click();
  await expect(items(page)).toHaveCount(3);
  expect(await lists(leo)).toContain("Groceries");
  const folders = await api("GET", "/api/spaces/shared?kind=files_folder", owner.token);
  expect(folders.json.items[0].path).toBe("shared/Files/Shed");
});

test("change who sees several items at once", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo" }, { name: "Mia" }]);
  const [leo, mia] = members;
  if (!leo || !mia) throw new Error("no members");
  await list(owner, "Groceries");
  await list(owner, "Presents");
  await list(owner, "Hardware");
  const page = await open(browser, owner, "?tab=homy");
  await button(page, "Select").click();
  await box(page, "Groceries").click();
  await box(page, "Presents").click();
  await act(page, "Change who sees it").click();
  const dialog = page.getByRole("dialog", { name: "Who can see these 2 items?" });
  await dialog.getByRole("button", { name: /^Some people/ }).click();
  await dialog.getByRole("checkbox", { name: "Leo" }).click();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("2 items are now visible to Leo.")).toBeVisible();
  const [his, hers] = [await lists(leo), await lists(mia)];
  for (const name of ["Groceries", "Presents"]) {
    expect(his).toContain(name);
    expect(hers).not.toContain(name);
  }
  expect(hers).toContain("Hardware");

  // They aren't seen by the same people any more: nothing is chosen beforehand.
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await act(page, "Change who sees it").click();
  await expect(page.getByRole("dialog").getByRole("button", { name: "Save" })).toBeDisabled();
});

test("select all reaches what isn't loaded; another search starts again", async ({ browser }) => {
  const { owner } = await household([]);
  await Promise.all(Array.from({ length: 53 }, (_, i) => list(owner, `List ${i + 1}`)));
  const page = await open(browser, owner, "?tab=homy");
  await expect(items(page)).toHaveCount(50);
  await button(page, "Select").click();
  await act(page, "Select all").click();
  await expect(page.getByText("53 selected")).toBeVisible();
  await page.getByRole("searchbox", { name: "Search what you share" }).fill("List 53");
  await expect(items(page)).toHaveCount(1);
  await expect(page.getByText("0 selected")).toBeVisible();
});

test("with the keyboard: a range, an action, Esc", async ({ browser }) => {
  const { owner } = await household([]);
  for (const name of ["Three", "Two", "One"]) await folderLink(owner, name);
  const page = await open(browser, owner);
  await expect(links(page)).toHaveCount(3);
  await button(page, "Select").focus();
  await page.keyboard.press("Enter");
  await box(page, "One").focus();
  await page.keyboard.press("Space");
  await box(page, "Three").focus();
  await page.keyboard.press("Shift+Space");
  await expect(page.getByText("3 selected")).toBeVisible();
  await box(page, "Two").focus();
  await page.keyboard.press("Shift+Enter");
  await expect(page.getByText("2 selected")).toBeVisible();
  await act(page, "Stop").focus();
  await page.keyboard.press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Stop" }).focus();
  await page.keyboard.press("Enter");
  await expect(links(page)).toHaveCount(1);

  // Cmd/Ctrl + click starts too, and Esc stops.
  await links(page).click({ modifiers: ["ControlOrMeta"], position: { x: 60, y: 10 } });
  await expect(page.getByText("1 selected")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(box(page, "Three")).toHaveCount(0);
  await expect(button(page, "Select")).toBeVisible();
});
