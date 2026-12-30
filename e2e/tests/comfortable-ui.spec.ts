import { sideways, smallControls } from "./comfort";
import { admin, api, externalApp, household, type Member, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

/** Every module, settings and administration page a household owner opens. */
const PAGES = [
  "/",
  "/inbox",
  "/files",
  "/files?path=shared/Files",
  "/jobs",
  "/shared",
  "/shared?tab=homy",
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
  "/money/accounts",
  "/money/budget",
  "/money/bills",
  "/money/recurring",
  "/money/goals",
  "/money/companies",
  "/settings/account",
  "/settings/tokens",
  "/settings/calendar",
  "/settings/documents",
  "/settings/photos",
  "/household/general",
  "/household/members",
  "/household/apps",
  "/household/spaces",
  "/household/ai",
  "/household/logs",
];

/** A household with something to show in its lists. */
async function furnished() {
  const { owner, members } = await household([
    { name: "Ana Keller" },
    { name: "Léo", child: true },
  ]);
  const put = (path: string, name: string, bytes: string, form: Record<string, string>) =>
    upload(path, owner.token, { name, type: "text/plain", bytes }, form);
  const made = [
    await put("/api/documents", "lease.txt", "The lease of the flat.", { space: "family" }),
    await put("/api/files/upload", "plan.txt", "The plan.", {
      path: "shared/Files",
      relative: "plan.txt",
    }),
    await api("POST", "/api/files/folders", owner.token, {
      parent: "shared/Files",
      name: "Garden",
    }),
    await api("POST", "/api/contacts", owner.token, { kind: "person", given_name: "Claire" }),
    await externalApp(owner),
  ];
  for (const r of made) expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return { owner, members };
}

/** Open a page and wait until its content is there. */
async function open(page: Page, path: string) {
  await page.goto(path);
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await page.waitForLoadState("networkidle");
}

const nav = (page: Page) =>
  page.getByRole("navigation", { name: "Modules" }).filter({ visible: true });
const options = (page: Page) => page.getByRole("button", { name: "Options", exact: true });
const file = (page: Page, name: string) =>
  page.getByTestId("files-pane-1").getByRole("option", { name: new RegExp(`^${name}`) });

/** Look at every page: controls are big enough and nothing scrolls sideways. */
async function comfortable(page: Page, paths: string[]) {
  const problems: string[] = [];
  for (const path of paths) {
    await open(page, path);
    for (const c of await smallControls(page)) problems.push(`${path}: ${c}`);
    const over = await sideways(page);
    if (over > 0) problems.push(`${path}: ${over}px sideways`);
  }
  expect(problems).toEqual([]);
}

const third = Math.ceil(PAGES.length / 3);
const PARTS = [0, 1, 2].map((i) => PAGES.slice(i * third, (i + 1) * third));
for (const [i, paths] of PARTS.entries()) {
  test(`every control is easy to click or tap, on every page (${i + 1}) @mobile`, async ({
    browser,
  }) => {
    test.setTimeout(120_000);
    const { owner } = await furnished();
    await comfortable(await signedIn(browser, owner), paths);
  });
}

test("menus, windows and the palette are easy to use too @mobile", async ({
  browser,
  isMobile,
}) => {
  test.setTimeout(120_000);
  const { owner } = await furnished();
  const page = await signedIn(browser, owner);
  const problems: string[] = [];
  /** Measure what `act` opened, then close it. */
  const check = async (what: string, role: "menu" | "dialog", act: () => Promise<void>) => {
    await act();
    const opened = page.getByRole(role).first();
    await expect(opened, what).toBeVisible();
    for (const c of await smallControls(page)) problems.push(`${what}: ${c}`);
    await page.keyboard.press("Escape");
    await expect(page.getByRole(role), what).toHaveCount(0);
  };

  await open(page, "/");
  await check("profile", "menu", () =>
    page.getByRole("button", { name: owner.name }).filter({ visible: true }).first().click(),
  );
  await check("palette", "dialog", () => page.keyboard.press("ControlOrMeta+k"));
  if (isMobile) {
    await check("More", "dialog", () => nav(page).getByRole("button", { name: "More" }).click());
  } else {
    await check("spaces", "menu", () => page.getByRole("button", { name: /^Spaces/ }).click());
  }

  for (const path of ["/files", "/documents", "/calendar", "/contacts", "/photos"]) {
    await open(page, path);
    await check(`${path} Options`, "menu", () => options(page).click());
  }
  for (const [path, name] of [
    ["/calendar", "New event"],
    ["/contacts", "New contact"],
    ["/documents", "Upload"],
    ["/photos", "Add photos"],
  ] as const) {
    await open(page, path);
    await check(`${path} ${name}`, "dialog", () =>
      page.locator("main").getByRole("button", { name }).first().click(),
    );
  }
  if (!isMobile) {
    await open(page, "/files?path=shared/Files");
    await check("a file's menu", "menu", () => file(page, "plan").click({ button: "right" }));
  }
  expect(problems).toEqual([]);
});

test("administration is comfortable @mobile", async ({ browser }) => {
  const { owner } = await household();
  await api("PATCH", `/api/instance/users/${owner.id}`, await admin(), { is_admin: true });
  await comfortable(
    await signedIn(browser, owner),
    ["households", "users", "models", "remote", "settings"].map((tab) => `/admin?tab=${tab}`),
  );
});

test("a visitor's shared link is comfortable @mobile", async ({ browser }) => {
  const { owner } = await furnished();
  await upload(
    "/api/files/upload",
    owner.token,
    { name: "seeds.txt", type: "text/plain", bytes: "Beans." },
    { path: "shared/Files/Garden", relative: "seeds.txt" },
  );
  const share = await api("POST", "/api/files/shares", owner.token, {
    path: "shared/Files/Garden",
  });
  expect(share.status, JSON.stringify(share.json)).toBeLessThan(300);
  const page = await (await browser.newContext()).newPage();
  await page.goto(`/s/${share.json.token}`);
  await expect(page.getByTestId("shared-items").getByText("seeds.txt")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
});

test("a visitor's link to contacts is comfortable @mobile", async ({ browser }) => {
  const { owner } = await furnished();
  const books = await api("GET", "/api/contact-books", owner.token);
  const share = await api("POST", "/api/contact-shares", owner.token, {
    address_book_ids: books.json.map((b: { id: string }) => b.id),
    allow_edit: true,
  });
  expect(share.status, JSON.stringify(share.json)).toBe(201);
  const page = await (await browser.newContext()).newPage();
  await page.goto(`/c/${share.json.token}`);
  const list = page.getByTestId("shared-contacts");
  await expect(list.getByRole("button").first()).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
  await list.getByRole("button").first().click();
  await expect(page.getByRole("dialog").getByRole("button", { name: "Edit" })).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  await page.getByRole("dialog").getByRole("button", { name: "Edit" }).click();
  await expect(page.getByRole("dialog").getByRole("button", { name: "Save" })).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
});

test("a visitor's link to calendars is comfortable @mobile", async ({ browser }) => {
  const { owner } = await furnished();
  const calendars = await api("GET", "/api/calendars", owner.token);
  const share = await api("POST", "/api/calendar-shares", owner.token, {
    calendar_ids: calendars.json.map((c: { id: string }) => c.id),
    allow_edit: true,
  });
  expect(share.status, JSON.stringify(share.json)).toBe(201);
  const page = await (await browser.newContext()).newPage();
  await page.goto(`/k/${share.json.token}`);
  const add = page.getByRole("button", { name: "New event", exact: true }).first();
  await expect(add).toBeVisible();
  for (const view of ["Day", "Week", "Month"]) {
    await page.getByRole("tab", { name: view }).click();
    await expect(page.getByRole("tab", { name: view })).toHaveAttribute("aria-selected", "true");
    expect(await smallControls(page)).toEqual([]);
    expect(await sideways(page)).toBe(0);
  }
  await add.click();
  await expect(page.getByRole("dialog").getByRole("button", { name: "Add event" })).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
});

test("signing in is comfortable @mobile", async ({ browser }) => {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  await page.goto("/login");
  await expect(page.locator("form")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  expect(await sideways(page)).toBe(0);
});

for (const [i, paths] of PARTS.entries()) {
  test(`small phones fit every page, in French too (${i + 1}) @mobile`, async ({ browser }) => {
    test.setTimeout(120_000);
    const { owner } = await furnished();
    const page = await signedIn(browser, owner, {
      language: "fr",
      viewport: { width: 360, height: 740 },
    });
    const wide: string[] = [];
    for (const path of paths) {
      await open(page, path);
      const over = await sideways(page);
      if (over > 0) wide.push(`${path}: ${over}px`);
    }
    expect(wide).toEqual([]);
    // The dock's words are inside it, and none runs into the next.
    const words = await nav(page).evaluate((dock) => {
      const edge = dock.getBoundingClientRect();
      const boxes = [...dock.querySelectorAll("a, button")].map((el) => ({
        text: el.textContent,
        item: el.getBoundingClientRect(),
        word: el.querySelector("span:last-child")?.getBoundingClientRect(),
      }));
      return boxes
        .filter(
          ({ item, word }) =>
            item.left < edge.left ||
            item.right > edge.right ||
            (word && (word.left < item.left - 0.5 || word.right > item.right + 0.5)),
        )
        .map(({ text }) => text);
    });
    expect(words).toEqual([]);
  });
}

test("one click opens a folder, two a file; Ctrl or Cmd selects @mobile", async ({
  browser,
  isMobile,
}) => {
  const { owner } = await furnished();
  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  await file(page, "plan").dblclick();
  await expect(page.getByRole("dialog").getByText("The plan.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  if (!isMobile) {
    await file(page, "Garden").click({ modifiers: ["ControlOrMeta"] });
    await expect(page.getByRole("button", { name: "Download 2 items" })).toBeVisible();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  } else {
    // A finger selects in Select mode, which Cmd or Ctrl + click starts too; Done leaves it.
    await options(page).click();
    await page.getByRole("menuitem", { name: "Select" }).click();
    await file(page, "plan").click();
    await file(page, "Garden").click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  }
  await page.getByRole("button", { name: "Done" }).click();

  await file(page, "Garden").click();
  await expect(page.getByTestId("files-pane-1").getByText("This folder is empty.")).toBeVisible();
});

test("a page's header shows its main action; the rest is in Options, by keyboard too", async ({
  browser,
}) => {
  const { owner } = await furnished();
  const page = await signedIn(browser, owner);
  await open(page, "/contacts");
  await expect(page.getByRole("button", { name: "New contact" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Import", exact: true })).toHaveCount(0);

  await options(page).focus();
  await page.keyboard.press("Enter");
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem").first()).toBeFocused();
  await menu.getByRole("menuitem", { name: "Sync" }).press("Enter");
  await expect(page.getByRole("dialog", { name: "Sync with your devices" })).toBeVisible();
  await page.keyboard.press("Escape");

  // The Details panel is closed until asked for, and stays as the member left it.
  await open(page, "/files?path=shared/Files");
  const info = page.getByTestId("files-info");
  await expect(info).toHaveCount(0);
  await options(page).click();
  await page.getByRole("menuitemcheckbox", { name: "Details" }).click();
  await expect(info).toBeVisible();
  await page.reload();
  await expect(info).toBeVisible();
});

test("a child's Files offers Add only where they may add", async ({ browser }) => {
  const { members } = await furnished();
  const leo = members[1] as Member;
  const page = await signedIn(browser, leo);
  await page.goto("/files");
  await file(page, "Mine").click();
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "New folder" })).toBeVisible();
});
