import { sideways, smallControls } from "./comfort";
import { api, household, type Member, signedIn, upload } from "./helpers";
import { expect, type Locator, type Page, test } from "./test";

/** Every page with a bar: its title, and the main action it shows (nothing to add on some). */
const PAGES = [
  { path: "/photos", title: "Photos", main: "Add photos" },
  { path: "/documents", title: "Documents", main: "Upload" },
  { path: "/contacts", title: "Contacts", main: "New contact" },
  { path: "/calendar", title: "Calendar", main: "New event" },
  { path: "/shopping", title: "Shopping", main: "New list" },
  { path: "/todo", title: "Todo", main: "New to-do list" },
  { path: "/chores", title: "Chores", main: "New chore" },
  { path: "/inbox", title: "Inbox", main: "Upload" },
  { path: "/files?path=shared/Files", title: "Files", main: "Add" },
  { path: "/shared", title: "Shared" },
  { path: "/money", title: "Money" },
  { path: "/money/accounts", title: "Money", main: "Add account" },
  { path: "/money/budget", title: "Money" },
  { path: "/money/bills", title: "Money", main: "New bill" },
  { path: "/money/recurring", title: "Money", main: "Add subscription" },
  { path: "/money/goals", title: "Money", main: "New goal" },
  { path: "/money/shared", title: "Money", main: "Add expense" },
  { path: "/money/taxes", title: "Money" },
  { path: "/money/companies", title: "Money" },
];

const bar = (page: Page) => page.getByTestId("page-bar");
const top = (page: Page) => page.evaluate(() => Math.round(window.scrollY));

/** Open a page as if it had a lot in it, so it scrolls. */
async function openLong(page: Page, path: string, title: string) {
  await page.goto(path);
  await page.addStyleTag({ content: "main { min-height: 400vh }" });
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  await page.waitForLoadState("networkidle");
}

/** Scroll, and let the bar finish its slide: Playwright scrolls the page to reach a moving button. */
const scrollTo = (page: Page, y: number) =>
  page.evaluate(async (to) => {
    window.scrollTo({ top: to, behavior: "instant" });
    // The bar comes or goes a frame or two after the scroll.
    for (let i = 0; i < 4; i++) await new Promise(requestAnimationFrame);
    const slides = document.querySelector("[data-testid=page-bar]")?.getAnimations() ?? [];
    await Promise.allSettled(slides.map((a) => a.finished));
  }, y);

/** Contacts from A to Z, enough to fill several screens. */
async function manyContacts(owner: Member) {
  const names = Array.from({ length: 40 }, (_, i) => String.fromCharCode(65 + (i % 26)) + i);
  const made = await Promise.all(
    names.map((n) =>
      api("POST", "/api/contacts", owner.token, {
        kind: "person",
        given_name: n,
        family_name: "Keller",
      }),
    ),
  );
  for (const r of made) expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
}

for (const part of [0, 1, 2]) {
  test(`the tools of every page follow the member (${part + 1}) @mobile`, async ({ browser }) => {
    test.setTimeout(90_000);
    const { owner } = await household();
    const page = await signedIn(browser, owner);
    for (const { path, title, main } of PAGES.filter((_, i) => i % 3 === part)) {
      await test.step(path, async () => {
        await openLong(page, path, title);
        await expect(bar(page)).toHaveCount(0);
        await scrollTo(page, 900);
        await expect(bar(page)).toBeInViewport({ ratio: 1 });
        // One main action, for the keyboard and screen readers too: the header's own is out.
        const header = page.locator("main header").first();
        await expect(header.locator("[inert]")).toHaveCount(1);
        if (main) await expect(bar(page).getByRole("button", { name: main })).toBeVisible();
        expect(await smallControls(page)).toEqual([]);
        expect(await sideways(page)).toBe(0);

        await bar(page).getByRole("button", { name: "Back to top" }).click();
        await expect(bar(page)).toHaveCount(0);
        expect(await top(page)).toBeLessThan(200);
        await expect(header.locator("[inert]")).toHaveCount(0);
      });
    }
  });
}

test("the bar fits a small phone in French @mobile", async ({ browser }) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  const page = await signedIn(browser, owner, {
    language: "fr",
    viewport: { width: 360, height: 740 },
  });
  const cut: string[] = [];
  for (const { path } of PAGES) {
    await page.goto(path);
    await page.addStyleTag({ content: "main { min-height: 400vh }" });
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await page.waitForLoadState("networkidle");
    await scrollTo(page, 900);
    await expect(bar(page)).toBeVisible();
    const problem = await bar(page).evaluate((el) => {
      const edge = el.getBoundingClientRect();
      const items = [...el.children].map((c) => c.getBoundingClientRect());
      if (items.some((r) => r.left < edge.left || r.right > edge.right + 0.5)) return "overflows";
      // The place keeps enough room to be read.
      return (items[1]?.width ?? 0) < 40 ? `place ${items[1]?.width}px` : null;
    });
    if (problem) cut.push(`${path}: ${problem}`);
  }
  expect(cut).toEqual([]);
});

test("a member adds a contact from the middle of the list @mobile", async ({ browser }) => {
  const { owner } = await household();
  await manyContacts(owner);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(page.getByText("A0 Keller")).toBeVisible();
  await scrollTo(page, 1200);
  const at = await top(page);
  await bar(page).getByRole("button", { name: "New contact" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await top(page)).toBe(at);
  await bar(page).getByRole("button", { name: "Options" }).click();
  await expect(page.getByRole("menuitem", { name: "Export" })).toBeVisible();
});

test("searching from the bar shows the results from the top @mobile", async ({ browser }) => {
  const { owner } = await household();
  await manyContacts(owner);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(page.getByText("A0 Keller")).toBeVisible();
  await scrollTo(page, 1200);
  const find = bar(page).getByRole("button", { name: /^Search/ });
  await find.click();
  await expect(bar(page).getByRole("searchbox")).toBeFocused();
  // Esc puts the bar back as it was.
  await page.keyboard.press("Escape");
  await expect(find).toBeFocused();
  await page.keyboard.press("Enter");
  await page.keyboard.type("Z", { delay: 30 });
  await expect(bar(page)).toHaveCount(0);
  // The page's own field goes on with the same words.
  const field = page.locator("main").getByRole("textbox", { name: /^Search/ });
  await expect(field).toBeFocused();
  await page.keyboard.type("25");
  await expect(field).toHaveValue("Z25");
  await expect(page.getByText("Z25 Keller")).toBeVisible();
  await expect(page.getByText("A0 Keller")).toHaveCount(0);
});

test("the bar works with the keyboard and never covers what has focus", async ({ browser }) => {
  const { owner } = await household();
  await manyContacts(owner);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(page.getByText("A0 Keller")).toBeVisible();
  await scrollTo(page, 1600);
  await expect(bar(page)).toBeVisible();

  // Going back up the list with Shift+Tab, each item stops under the bar.
  const last = page.locator("[data-arrow-nav] button").last();
  await last.focus();
  for (let i = 0; i < 25; i++) {
    await page.keyboard.press("Shift+Tab");
    if ((await bar(page).count()) === 0) break;
    const clear = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement;
      const shown = document.querySelector("[data-testid=page-bar]");
      if (!shown || shown.contains(el)) return true;
      return el.getBoundingClientRect().top >= shown.getBoundingClientRect().bottom;
    });
    expect(clear).toBe(true);
  }

  await scrollTo(page, 1600);
  await bar(page).getByRole("button", { name: "Back to top" }).focus();
  await page.keyboard.press("Tab");
  await expect(bar(page).getByRole("button", { name: /^Search/ })).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Contacts" })).toBeFocused();
  await expect(bar(page)).toHaveCount(0);
});

test("the place in the bar opens the other sections @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await openLong(page, "/money/goals", "Money");
  await scrollTo(page, 900);
  await bar(page).getByRole("button", { name: "Goals", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "Accounts" }).click();
  await expect(page).toHaveURL(/\/money\/accounts$/);
  await expect(page.getByRole("button", { name: "Add account" }).first()).toBeVisible();
});

test("a child's Chores has no New chore in the bar", async ({ browser }) => {
  const { members } = await household([{ name: "Léo", child: true }]);
  const page = await signedIn(browser, members[0] as Member);
  await openLong(page, "/chores", "Chores");
  await scrollTo(page, 900);
  await expect(bar(page)).toBeVisible();
  await expect(bar(page).getByRole("button", { name: "New chore" })).toHaveCount(0);
});

test("the bar slides down and back up, out of use while it leaves @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await openLong(page, "/contacts", "Contacts");
  // Each slide of the bar: from and to how far above its place, and whether it can be used.
  await page.evaluate(() => {
    const slides: { from: number; to: number; inert: boolean }[] = [];
    Object.assign(window, { slides });
    document.addEventListener("transitionrun", (e) => {
      const el = e.target as HTMLElement;
      if (e.propertyName !== "translate" || el.dataset.testid !== "page-bar") return;
      const run = el
        .getAnimations()
        .find((a) => (a as CSSTransition).transitionProperty === "translate");
      const at = (progress: number) => {
        const time = run?.effect?.getComputedTiming().endTime as number;
        if (run) run.currentTime = time * progress;
        return Math.round(el.getBoundingClientRect().bottom);
      };
      const to = at(0.999);
      slides.push({ from: at(0), to, inert: el.inert });
    });
  });
  const slides = () =>
    page.evaluate(
      () =>
        (window as unknown as { slides: { from: number; to: number; inert: boolean }[] }).slides,
    );

  await scrollTo(page, 900);
  await expect(bar(page)).toBeInViewport({ ratio: 1 });
  await expect.poll(async () => (await slides()).length).toBe(1);
  await scrollTo(page, 0);
  await expect(bar(page)).toHaveCount(0);
  const [down, up] = await slides();
  expect(down?.from, "comes from above the window").toBeLessThanOrEqual(0);
  expect(down?.to).toBeGreaterThan(40);
  expect(down?.inert).toBe(false);
  expect(up?.from).toBeGreaterThan(40);
  expect(up?.to, "leaves above the window").toBeLessThanOrEqual(0);
  expect(up?.inert).toBe(true);

  // Reduced motion: there and gone, without a slide.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await scrollTo(page, 900);
  await expect(bar(page)).toBeInViewport({ ratio: 1 });
  await scrollTo(page, 0);
  await expect(bar(page)).toHaveCount(0);
  expect(await slides()).toHaveLength(2);
});

test("the folders of Documents move with the bar", async ({ browser }) => {
  const { owner } = await household();
  const made = await api("POST", "/api/folders", owner.token, { name: "Assurances" });
  expect(made.status, JSON.stringify(made.json)).toBeLessThan(300);
  const page = await signedIn(browser, owner);
  await openLong(page, "/documents", "Documents");
  const folders = page.getByRole("navigation", { name: "Folders" });
  await expect(folders).toBeVisible();
  // Long enough to stay beside it all the way down.
  await page.addStyleTag({ content: "main .grid:has(> nav) { min-height: 350vh }" });
  // Each move, next to the slide of the bar that starts with it.
  await page.evaluate(() => {
    const moves: Record<string, string> = {};
    Object.assign(window, { moves });
    document.addEventListener("transitionrun", (e) => {
      const el = e.target as HTMLElement;
      const who =
        el.dataset.testid === "page-bar" ? "bar" : el.matches("main nav") ? "folders" : "";
      if (!who || (e.propertyName !== "translate" && e.propertyName !== "top")) return;
      const { transitionDuration, transitionTimingFunction } = getComputedStyle(el);
      const way = document.documentElement.dataset.pageBar === undefined ? "out" : "in";
      const one = (list: string) => list.split(/,(?![^(]*\))/)[0];
      moves[`${who} ${way}`] = `${one(transitionDuration)} ${one(transitionTimingFunction)}`;
    });
  });
  const moves = () =>
    page.evaluate(() => (window as unknown as { moves: Record<string, string> }).moves);

  await scrollTo(page, 900);
  await expect(bar(page)).toBeInViewport({ ratio: 1 });
  await expect
    .poll(async () => {
      const [a, b] = [await bar(page).boundingBox(), await folders.boundingBox()];
      return !!a && !!b && b.y >= a.y + a.height;
    })
    .toBe(true);
  await scrollTo(page, 0);
  await expect(bar(page)).toHaveCount(0);
  const seen = await moves();
  expect(Object.keys(seen).sort()).toEqual(["bar in", "bar out", "folders in", "folders out"]);
  expect(seen["folders in"]).toBe(seen["bar in"]);
  expect(seen["folders out"]).toBe(seen["bar out"]);

  await page.emulateMedia({ reducedMotion: "reduce" });
  expect(await folders.evaluate((el) => getComputedStyle(el).transitionDuration)).toBe("0s");
});

test("a side panel stays in view, and scrolls by itself when it is too tall", async ({
  browser,
}) => {
  const { owner } = await household();
  for (let i = 0; i < 6; i++) {
    const r = await upload("/api/inbox", owner.token, {
      name: `letter-${i}.txt`,
      type: "text/plain",
      bytes: Buffer.from(`letter ${i}`),
    });
    expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  }
  const page = await signedIn(browser, owner);
  const stays = async (panel: Locator) => {
    // Long content beside it.
    await page.addStyleTag({
      content: "main .grid:has(> * > .side-panel, > .side-panel) { min-height: 350vh }",
    });
    await page.setViewportSize({ width: 1280, height: 900 });
    await scrollTo(page, 900);
    await expect(panel).toBeInViewport({ ratio: 1 });
    const under = (await bar(page).count()) ? await bar(page).boundingBox() : null;
    await expect
      .poll(async () => (await panel.boundingBox())?.y ?? 0)
      .toBeGreaterThanOrEqual(under ? under.y + under.height : 0);
    // Taller than the window: its last item is within reach, without the page moving.
    await page.setViewportSize({ width: 1280, height: 320 });
    await scrollTo(page, 900);
    // Its height moves to the new window: let it land before looking for the last item.
    await panel.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    const at = await top(page);
    const last = panel.getByRole(panel === sections ? "link" : "button").last();
    await last.focus();
    await expect(last).toBeInViewport({ ratio: 0.9 });
    expect(await top(page)).toBe(at);
  };
  const sections = page.getByRole("navigation", { name: "Settings", exact: true });

  await page.goto("/inbox");
  const queue = page.locator("main ul.side-panel");
  await expect(queue.getByRole("listitem").or(queue.getByRole("button")).first()).toBeVisible();
  await stays(queue);
  await page.goto("/settings");
  await expect(sections).toBeVisible();
  await stays(sections);

  await page.goto("/calendar");
  const side = page.getByTestId("calendar-side");
  await expect(side.getByRole("button", { name: /^Personal/ })).toBeVisible();
  await stays(side);
});

test("the address books stay beside the contacts", async ({ browser }) => {
  const { owner } = await household();
  await manyContacts(owner);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(page.getByText("A0 Keller")).toBeVisible();
  const books = page.getByRole("region", { name: "Address books" });
  await scrollTo(page, 1200);
  await expect(bar(page)).toBeInViewport({ ratio: 1 });
  // Whole in the window, clear of the bar.
  await expect(books).toBeInViewport({ ratio: 1 });
  await expect
    .poll(async () => {
      const [a, b] = [await bar(page).boundingBox(), await books.boundingBox()];
      return !!a && !!b && b.y >= a.y + a.height;
    })
    .toBe(true);

  // Taller than the window: it scrolls by itself, down to its last control.
  await page.setViewportSize({ width: 1280, height: 260 });
  await scrollTo(page, 1200);
  // Its height moves with the bar: let it settle.
  await books.evaluate((el) => Promise.allSettled(el.getAnimations().map((a) => a.finished)));
  expect(await books.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  const last = books.getByRole("button").last();
  await last.focus();
  await expect(last).toBeInViewport({ ratio: 1 });
});
