import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import pg from "pg";
import { smallControls } from "./comfort";
import { api, household, type Member, pageOption, signedIn } from "./helpers";
import { addPhoto, ORANGE, openPhotos } from "./photo-helpers";
import { expect, type Page, test } from "./test";

/** The database of the e2e API, as `scripts/start-api.mjs` finds it. */
function databaseUrl() {
  if (process.env.E2E_DATABASE_URL) return process.env.E2E_DATABASE_URL;
  const file = fileURLToPath(new URL("../../.env", import.meta.url));
  const line = existsSync(file) && /^\s*DATABASE_URL\s*=\s*(.*)$/m.exec(readFileSync(file, "utf8"));
  const url = new URL(
    process.env.DATABASE_URL ?? (line ? (line[1] ?? "").trim().replace(/^["']|["']$/g, "") : ""),
  );
  url.pathname = "/homy_e2e";
  return url.toString();
}

async function inDatabase<T>(act: (db: pg.Client) => Promise<T>): Promise<T> {
  const db = new pg.Client({ connectionString: databaseUrl() });
  await db.connect();
  try {
    return await act(db);
  } finally {
    await db.end();
  }
}

const YEARS = 6;
const TOTAL = 720;

/**
 * 720 photos, ten a month over six years: copies of one uploaded photo, straight in the database
 * (uploading them would take minutes). Newest first, as the timeline shows them.
 */
async function manyPhotos(owner: Member): Promise<string[]> {
  // Nothing to analyse: thousands of copies would hold back the jobs of every other test.
  const settings = (await api("GET", "/api/photos/settings", owner.token)).json;
  const off = await api("PUT", "/api/photos/settings", owner.token, {
    ...settings,
    analysis: false,
  });
  expect(off.status, JSON.stringify(off.json)).toBe(200);
  const first = await addPhoto(owner, "garden.png", ORANGE);
  await expect
    .poll(async () => (await api("GET", `/api/photos/${first}`, owner.token)).json.status)
    .toBe("ready");
  return inDatabase(async (db) => {
    await db.query(
      `INSERT INTO photos SELECT r.* FROM photos p, generate_series(1, $2::int) i,
         LATERAL jsonb_populate_record(p, jsonb_build_object(
           'id', gen_random_uuid(),
           'taken_at', make_timestamptz(2019 + i / 120, 1 + (i / 10) % 12, 5 + i % 10, 12, 0, 0, 'UTC')
         )) r WHERE p.id = $1`,
      [first, TOTAL - 1],
    );
    await db.query("UPDATE photos SET taken_at = '2019-01-05T12:00:00Z' WHERE id = $1", [first]);
    const { rows } = await db.query(
      `SELECT id, household_id FROM photos WHERE household_id = (SELECT household_id FROM photos WHERE id = $1)
       ORDER BY taken_at DESC, id DESC`,
      [first],
    );
    made.push(rows[0].household_id);
    return rows.map((r: { id: string }) => r.id);
  });
}

/** The households with copies, to clear after each test. */
const made: string[] = [];
test.afterEach(async () => {
  const households = made.splice(0);
  if (households.length)
    await inDatabase((db) =>
      db.query("DELETE FROM photos WHERE household_id = ANY($1::uuid[])", [households]),
    );
});

const photos = (page: Page) => page.locator("main li button[data-arrow-item]");
const bar = (page: Page) => page.getByTestId("page-bar");
const month = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const viewer = (page: Page) =>
  page.getByRole("dialog").filter({ has: page.getByRole("button", { name: /^(Previous|Next)/ }) });

test("every photo can be reached by scrolling, and only some are on the page @mobile", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await expect(page.getByText(`${TOTAL} photos`)).toBeVisible();
  await expect(month(page, "December 2024")).toBeVisible();

  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const oldest = month(page, "January 2019");
  await expect(oldest.locator("button[data-arrow-item]")).toHaveCount(10);
  await expect(bar(page).getByRole("button", { name: /^Go to date: / })).toBeVisible();
  expect(await photos(page).count()).toBeLessThan(TOTAL / 2);
  // The scrollbar was right: loading the end didn't change the height of the page.
  expect(
    await page.evaluate(
      () => document.documentElement.scrollHeight - window.scrollY - window.innerHeight,
    ),
  ).toBeLessThan(5);

  await oldest.locator("button[data-arrow-item]").last().click();
  await expect(viewer(page).getByText("January 5, 2019").first()).toBeVisible();
  await expect(viewer(page).getByRole("button", { name: "Next" })).toHaveCount(0);
  await viewer(page).getByRole("button", { name: "Previous" }).click();
  await expect(viewer(page).getByText("January 6, 2019").first()).toBeVisible();
});

test("a member goes straight to a date, from the bar and from Options @mobile", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await expect(photos(page).first()).toBeVisible();

  await pageOption(page, "Go to date");
  const dates = page.getByRole("dialog", { name: "Go to date" });
  await expect(dates.getByRole("region", { name: "2019" })).toBeVisible();
  await expect(dates.getByRole("button")).toHaveCount(YEARS * 12 + 1);
  expect(await smallControls(page)).toEqual([]);
  await dates.getByRole("region", { name: "2021" }).getByRole("button", { name: /^May/ }).click();
  await expect(dates).toHaveCount(0);
  const may = month(page, "May 2021");
  await expect(may.locator("button[data-arrow-item]").first()).toBeFocused();
  await expect(may.getByRole("heading")).toBeInViewport();
  const place = bar(page).getByRole("button", { name: "Go to date: May 2021" });
  await expect(place).toBeVisible();

  // From the bar, with the keyboard.
  await place.focus();
  await page.keyboard.press("Enter");
  await dates.getByRole("region", { name: "2019" }).getByRole("button").first().press("Enter");
  await expect(
    month(page, "December 2019").locator("button[data-arrow-item]").first(),
  ).toBeFocused();
});

test("the keyboard walks the whole timeline", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await photos(page).first().focus();
  await page.keyboard.press("End");
  const last = month(page, "January 2019").locator("button[data-arrow-item]").last();
  await expect(last).toBeFocused();
  await expect(last).toBeInViewport({ ratio: 1 });
  await page.keyboard.press("Home");
  await expect(photos(page).first()).toBeFocused();
  // Down, row after row, further than what was rendered at first.
  for (let i = 0; i < 25; i++) {
    await page.keyboard.press("ArrowDown");
    await expect(page.locator("main li button[data-arrow-item]:focus")).toBeInViewport({
      ratio: 1,
    });
  }
  // Scrolled away with the mouse: focus stays in the timeline, and an arrow goes on from there.
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await expect(page.locator("[data-focus-target][data-arrow-nav]")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("main li button[data-arrow-item]:focus")).toBeInViewport();
});

test("photos picked far apart are deleted together", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  const ids = await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await photos(page).first().click();
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await month(page, "January 2019").locator("button[data-arrow-item]").last().click();
  await expect(page.getByText("2 selected")).toBeVisible();
  // The way out of selecting is in the bar, at the bottom of the page too.
  await expect(bar(page).getByRole("button", { name: "Cancel" })).toBeVisible();
  await page.getByRole("button", { name: "Delete", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("2 selected")).toHaveCount(0);
  await expect(month(page, "January 2019").locator("button[data-arrow-item]")).toHaveCount(9);
  for (const id of [ids[0], ids.at(-1)])
    expect((await api("GET", `/api/photos/${id}`, owner.token)).status).toBe(404);
  await bar(page).getByRole("button", { name: "Back to top" }).click();
  await expect(page.getByText(`${TOTAL - 2} photos`)).toBeVisible();
});

test("Shift+click picks years of photos that were never shown", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await photos(page)
    .nth(2)
    .click({ modifiers: ["ControlOrMeta"] });
  await expect(page.getByText("1 selected")).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const oldest = month(page, "January 2019").locator("button[data-arrow-item]");
  await oldest.nth(8).click({ modifiers: ["Shift"] });
  // All but two at the start and one at the end.
  await expect(page.getByText(`${TOTAL - 3} selected`)).toBeVisible();
  await expect(oldest.last()).toHaveAttribute("aria-pressed", "false");
  // The range ends earlier: what is past it is dropped.
  await oldest.nth(5).click({ modifiers: ["Shift"] });
  await expect(page.getByText(`${TOTAL - 6} selected`)).toBeVisible();
});

test("a link opens a photo of any age, among its neighbours", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  const ids = await manyPhotos(owner);
  const page = await signedIn(browser, owner);
  await page.goto(`/photos?open=${ids[600]}`);
  await expect(viewer(page)).toBeVisible();
  await expect(viewer(page).getByRole("button", { name: "Previous" })).toBeVisible();
  await expect(viewer(page).getByRole("button", { name: "Next" })).toBeVisible();
  await expect(viewer(page).getByText("December 14, 2019").first()).toBeVisible();
});
