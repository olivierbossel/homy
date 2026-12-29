import { api, household, type Member, PASSWORD, signedIn, upload } from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

async function made(member: Member, path: string, body: object) {
  const r = await api("POST", path, member.token, body);
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json;
}

const list = (member: Member, name: string, space = "family") =>
  made(member, "/api/shopping/lists", { name, space });

const folder = async (member: Member, name: string) => {
  await made(member, "/api/files/folders", { parent: "shared/Files", name });
  return `shared/Files/${name}`;
};

const visitor = async (browser: Browser) => (await browser.newContext()).newPage();
const links = (page: Page) => page.getByTestId("shared-links").getByRole("listitem");
const items = (page: Page) => page.getByTestId("shared-items").getByRole("listitem");

test("change links of two kinds from one page, then stop and delete one", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const plans = await made(owner, "/api/files/shares", { path: await folder(owner, "Plans") });
  const school = await made(owner, "/api/calendars", { name: "School", space: "family" });
  const club = await made(owner, "/api/calendars", { name: "Club", space: "family" });
  const dates = await made(owner, "/api/calendar-shares", { calendar_ids: [school.id] });

  // From the account menu, both kinds in one list.
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("button", { name: owner.name }).first().click();
  await page.getByRole("menuitem", { name: "Shared" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Shared" })).toBeVisible();
  await expect(links(page)).toHaveCount(2);

  // A folder: a password, asked at the same address.
  await links(page).filter({ hasText: "Plans" }).getByRole("button", { name: "Change" }).click();
  const dialog = page.getByRole("dialog", { name: "Change this link" });
  await dialog.getByLabel("Password").fill("cake4all");
  await dialog.getByRole("button", { name: "Save changes" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(
    links(page).filter({ hasText: "Plans" }).getByLabel("With a password"),
  ).toBeVisible();
  const guest = await visitor(browser);
  await guest.goto(`/s/${plans.token}`);
  await expect(guest.getByText("This link is protected.", { exact: false })).toBeVisible();

  // A calendar: another one with it, and a name.
  await links(page).filter({ hasText: "School" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Change" }).click();
  await expect(dialog.getByRole("checkbox", { name: "School" })).toBeChecked();
  await dialog.getByRole("checkbox", { name: "Club" }).click();
  await dialog.getByLabel("Name of the link").fill("Season");
  await dialog.getByRole("button", { name: "Save changes" }).click();
  await expect(links(page).filter({ hasText: "Season" })).toContainText("Club");
  await guest.goto(`/k/${dates.token}`);
  await expect(guest.getByRole("heading", { name: "Season" })).toBeVisible();
  await expect(guest.getByRole("button", { name: "Club", exact: true })).toBeVisible();
  expect(club.id).toBeTruthy();

  // By kind, then by words.
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: /^Calendars/ }).click();
  await expect(links(page)).toHaveCount(1);
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "All kinds" }).click();
  await page.getByRole("searchbox", { name: "Search what you share" }).fill("plan");
  await expect(links(page)).toHaveCount(1);

  // Stopped, it is behind the filter, and can go for good.
  await links(page).getByRole("button", { name: "Stop" }).click();
  await expect(page.getByText("Nothing matches.")).toBeVisible();
  await page.getByRole("switch", { name: "Stopped and expired" }).click();
  await expect(links(page).getByText("Stopped")).toBeVisible();
  await expect(links(page).getByRole("button", { name: "Copy link" })).toHaveCount(0);
  await links(page).getByRole("button", { name: "Delete for good" }).click();
  await expect(links(page)).toHaveCount(0);
  expect((await api("GET", "/api/files/shares", owner.token)).json).toEqual([]);
});

test("take back what the others see, and change your mind @mobile", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo" }, { name: "Mia" }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  await list(owner, "Groceries");
  await list(owner, "Diary", "mine");
  await list(leo, "Hardware");
  const path = await folder(owner, "House");
  const seen = async (url: string) => JSON.stringify((await api("GET", url, leo.token)).json);

  const page = await signedIn(browser, owner);
  await page.goto("/shared?tab=homy");
  await expect(items(page)).toHaveCount(2);
  await expect(items(page).filter({ hasText: "Groceries" })).toContainText("Family");

  // A list: Leo sees it no more, then again.
  await items(page)
    .filter({ hasText: "Groceries" })
    .getByRole("button", { name: "More for Groceries" })
    .click();
  await page.getByRole("menuitem", { name: "Only me" }).click();
  await expect(items(page)).toHaveCount(1);
  expect(await seen("/api/shopping/lists")).not.toContain("Groceries");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(items(page)).toHaveCount(2);
  expect(await seen("/api/shopping/lists")).toContain("Groceries");

  // A folder of Files, from its menu: it moves, and comes back to its place.
  await items(page)
    .filter({ hasText: "House" })
    .getByRole("button", { name: "More for House" })
    .click();
  await page.getByRole("menuitem", { name: "Only me" }).click();
  await expect(items(page)).toHaveCount(1);
  await page.getByRole("button", { name: "Undo" }).last().click();
  await expect(items(page)).toHaveCount(2);
  const shared = await api("GET", "/api/spaces/shared?kind=files_folder", owner.token);
  expect(shared.json.items[0].path).toBe(path);

  // With some people only.
  await items(page)
    .filter({ hasText: "Groceries" })
    .getByRole("button", { name: "Change who sees it" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Share “Groceries”" });
  await dialog.getByRole("button", { name: /^Some people/ }).click();
  await dialog.getByRole("checkbox", { name: "Leo" }).click();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(items(page).filter({ hasText: "Groceries" })).toContainText("Leo");
});

test("a child takes back what waits for a guardian", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo", child: true }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  const up = await upload(
    "/api/documents",
    leo.token,
    { name: "drawing.txt", type: "text/plain", bytes: "a cat" },
    { space: "family" },
  );
  expect(up.status, JSON.stringify(up.json)).toBe(201);
  const page = await signedIn(browser, leo);
  await page.goto("/shared?tab=homy");
  await expect(items(page)).toContainText("Waiting for approval");
  await items(page).getByRole("button", { name: "Only me" }).click();
  await expect(items(page)).toHaveCount(0);
  const asked = await api("GET", "/api/households/current/approvals", owner.token);
  expect(JSON.stringify(asked.json)).not.toContain("drawing");
});

test("a guest has no links on the page", async ({ browser }) => {
  const { owner } = await household();
  const invite = await made(owner, "/api/households/current/invites", {
    role: "member",
    profile: "guest",
    access_until: null,
  });
  const email = `guest-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@e2e.test`;
  const joined = await api("POST", "/api/auth/register", undefined, {
    email,
    name: "Mamie Rose",
    password: PASSWORD,
    invite_code: invite.code,
  });
  expect(joined.status, JSON.stringify(joined.json)).toBe(201);
  const guest = { token: joined.json.token, id: joined.json.user.id, email, name: "Mamie Rose" };
  const page = await signedIn(browser, guest);
  await page.goto("/shared");
  await expect(page.getByRole("heading", { level: 1, name: "Shared" })).toBeVisible();
  await expect(
    page.getByText("Nothing of yours is shared in Homy.", { exact: false }),
  ).toBeVisible();
  await expect(page.getByRole("tab", { name: "By link" })).toHaveCount(0);
});

test("with the keyboard: open the page, change a link, stop it; Settings leads here", async ({
  browser,
}) => {
  const { owner } = await household([]);
  await made(owner, "/api/files/shares", { path: await folder(owner, "Plans") });
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(page.locator("main")).not.toBeEmpty();
  await page.keyboard.press("g");
  await page.keyboard.press("l");
  await expect(page.getByRole("heading", { level: 1, name: "Shared" })).toBeVisible();
  await links(page).getByRole("button", { name: "Change" }).focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Change this link" });
  await dialog.getByLabel("Name of the link").focus();
  await page.keyboard.type("Architect");
  await page.keyboard.press("Enter");
  await expect(links(page)).toContainText("Architect");
  await links(page).getByRole("button", { name: "More for Architect" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Stop" }).focus();
  await page.keyboard.press("Enter");
  await expect(links(page)).toHaveCount(0);

  // The address the links had before.
  await page.goto("/settings/links");
  await expect(page).toHaveURL(/\/shared$/);
});
