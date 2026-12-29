import { api, household, type Member, signedIn, textPdf, upload } from "./helpers";
import { current, field, option, palette, start, type } from "./palette";
import { expect, type Page, test } from "./test";

/** Finding things in the apps from the command palette, and coming back to them. */

const soon = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
const BILL = /Zermatt Bergbahnen.*Bill/;
/**
 * Goes to the bill with the arrows. The company of the same name is highlighted instead when it is
 * found first: what is found later never takes the place of a row that holds the words.
 */
async function toBill(page: Page) {
  await expect(option(page, BILL)).toBeVisible();
  for (let i = 0; i < 5 && !BILL.test((await current(page).textContent()) ?? ""); i++)
    await page.keyboard.press("ArrowDown");
}
const group = (page: Page, name: string) => palette(page).getByRole("group", { name });

async function made(path: string, m: Member, body: object) {
  const r = await api("POST", path, m.token, body);
  expect(r.status, `${path} ${JSON.stringify(r.json)}`).toBeLessThan(300);
  return r.json;
}

/** One thing of each kind, all called Zermatt. */
async function fill(m: Member) {
  await made("/api/contacts", m, { name: "Hôtel Zermatt", kind: "organization" });
  await made("/api/events", m, {
    title: "Zermatt weekend",
    starts_at: soon(40),
    ends_at: soon(40.05),
    all_day: false,
  });
  await made("/api/invoices", m, {
    payee: "Zermatt Bergbahnen",
    amount_minor: 8950,
    currency: "CHF",
    due_date: soon(4).slice(0, 10),
  });
  await made("/api/albums", m, { name: "Zermatt 2025" });
  const lists = await made("/api/shopping/lists", m, { name: "Trip" });
  await made(`/api/shopping/lists/${lists.id}/items`, m, { text: "Zermatt map" });
  const todo = await made("/api/todo/lists", m, { name: "Holidays" });
  await made(`/api/todo/lists/${todo.id}/tasks`, m, { tasks: [{ title: "Zermatt tickets" }] });
  await made("/api/chores", m, { title: "Pack for Zermatt", repeats: "weekly" });
  const pdf = { name: "zermatt-lease.pdf", type: "application/pdf", bytes: textPdf(["Lease"]) };
  const doc = await upload("/api/documents", m.token, pdf, { title: "Zermatt lease" });
  expect(doc.status, JSON.stringify(doc.json)).toBeLessThan(300);
}

test("finds something in each app and opens it", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  await type(page, "zermatt");
  for (const [app, name] of [
    ["Contacts", /^Hôtel Zermatt/],
    ["Calendar", /^Zermatt weekend/],
    ["Documents", /^Zermatt lease/],
    ["Photos", /^Zermatt 2025/],
    ["Money", /^Zermatt Bergbahnen.*Bill/],
    ["Shopping", /^Zermatt map/],
    ["Todo", /^Zermatt tickets/],
    ["Chores", /^Pack for Zermatt/],
  ] as const)
    await expect(group(page, app).getByRole("option", { name }), app).toBeVisible();
  // A document is in its app only, not in Files.
  await expect(option(page, /lease/)).toHaveCount(1);
  await page.keyboard.press("Escape");

  for (const [text, path, shown] of [
    ["hotel zerm", /\/contacts/, "Hôtel Zermatt"],
    ["zermatt weekend", /\/calendar/, "Zermatt weekend"],
    ["zermatt lease", /\/documents/, "Zermatt lease"],
    ["zermatt 2025", /\/photos/, "Zermatt 2025"],
    ["zermatt berg", /\/money\/bills/, "Zermatt Bergbahnen"],
    ["zermatt map", /\/shopping/, "Zermatt map"],
    ["zermatt tick", /\/todo/, "Zermatt tickets"],
    ["pack for zerm", /\/chores/, "Pack for Zermatt"],
  ] as const) {
    await expect(palette(page)).toHaveCount(0);
    await type(page, text);
    const bill = shown === "Zermatt Bergbahnen";
    if (bill) await toBill(page);
    await expect(current(page), text).toContainText(bill ? BILL : shown);
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(path);
    await expect(palette(page)).toHaveCount(0);
    await expect(page.getByText(shown).filter({ visible: true }).first(), text).toBeVisible();
    if (await page.getByRole("dialog").count()) {
      await page.keyboard.press("Escape");
      await expect(page.getByRole("dialog")).toHaveCount(0);
    }
  }
});

test("looks in one app: @, >, and Tab on an app", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  await type(page, "@zermatt");
  await expect(field(page)).toHaveValue("zermatt");
  await expect(option(page, /^Hôtel Zermatt/)).toBeVisible();
  await expect(group(page, "Money")).toHaveCount(0);
  await expect(option(page, /^Ask Homy/)).toHaveCount(0);

  // Backspace in the empty field looks everywhere again.
  await field(page).fill("");
  await page.keyboard.press("Backspace");
  await expect(palette(page).getByRole("button", { name: /Stop looking/ })).toHaveCount(0);
  await page.keyboard.type("money");
  await expect(current(page)).toContainText("Money");
  await page.keyboard.press("Tab");
  await expect(
    palette(page).getByRole("button", { name: "Stop looking only in Money" }),
  ).toBeVisible();
  await page.keyboard.type("zermatt");
  await expect(option(page, /^Zermatt Bergbahnen.*Bill/)).toBeVisible();
  await expect(group(page, "Contacts")).toHaveCount(0);

  await page.keyboard.press("Escape");
  await expect(palette(page)).toHaveCount(0);
  await type(page, ">zermatt");
  await expect(palette(page).getByText("Nothing found.")).toBeVisible();
});

test("what was opened is one key away, until sign-out", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  await type(page, "zermatt berg");
  await toBill(page);
  await expect(current(page)).toContainText(BILL);
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/money\/bills/);
  await page.goto("/");
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await type(page, "");
  await expect(group(page, "Opened lately").getByRole("option")).toContainText([
    "Zermatt Bergbahnen",
  ]);

  // Deleted since: the palette says so, and forgets it.
  const bills = await api("GET", "/api/invoices?status=all", owner.token);
  await api("DELETE", `/api/invoices/${bills.json.items[0].id}`, owner.token);
  await option(page, /^Zermatt Bergbahnen/).click();
  await expect(page.getByText("“Zermatt Bergbahnen” is no longer there.")).toBeVisible();
  await type(page, "");
  await expect(field(page)).toBeVisible();
  await expect(group(page, "Opened lately")).toHaveCount(0);
  await page.keyboard.type("hotel zerm");
  await expect(current(page)).toContainText("Hôtel Zermatt");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/contacts/);
  const kept = () => page.evaluate(() => localStorage.getItem("homy.palette.recents"));
  await expect.poll(kept).toContain("Hôtel Zermatt");

  await page.goto("/");
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await type(page, "sign out");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  expect(await kept()).toBeNull();
});

test("shows a member only what is theirs, in the apps that are on", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Lea" }], ["contacts", "calendar"]);
  await made("/api/contacts", owner, { name: "Zermatt mine", space: "mine" });
  await made("/api/contacts", owner, { name: "Zermatt ours", space: "family" });
  await made("/api/events", owner, {
    title: "Zermatt secret",
    starts_at: soon(3),
    ends_at: soon(3.05),
    all_day: false,
    space: "mine",
  });
  const page = await signedIn(browser, members[0] as Member, { language: "fr" });
  await page.goto("/");
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  const dialog = page.getByRole("dialog", { name: "Recherche et commandes" });
  await expect(dialog.getByRole("combobox")).toBeFocused();
  await page.keyboard.type("zermatt");
  await expect(dialog.getByRole("option", { name: /^Zermatt ours/ })).toBeVisible();
  await expect(dialog.getByRole("option", { name: /mine|secret/ })).toHaveCount(0);
  await expect(dialog.getByRole("group", { name: "Argent" })).toHaveCount(0);
});

test("Enter pressed before the apps answer waits for them", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  await page.route("**/api/contacts?q=*", async (r) => {
    await new Promise((done) => setTimeout(done, 600));
    await r.continue();
  });
  await type(page, "@hotel zermatt");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog").getByText("Hôtel Zermatt").first()).toBeVisible();
  await expect(page.getByRole("dialog", { name: "Ask Homy" })).toHaveCount(0);

  // Nothing found: it is for Homy.
  await page.goto("/");
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await type(page, "xyzzy plugh");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Ask Homy" })).toBeVisible();
});

test("a look-alike found first gives way to what holds the words", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  // "Zermatt lease" looks like it, and the calendar takes its time.
  await page.route("**/api/events/search?*", async (r) => {
    await new Promise((done) => setTimeout(done, 1000));
    await r.continue();
  });
  await type(page, "zermatt weekend");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/calendar/);
});

test("one app that fails doesn't stop the others", async ({ browser }) => {
  const { owner } = await household();
  await fill(owner);
  const page = await start(browser, owner);
  await page.route("**/api/contacts?q=*", (r) => r.fulfill({ status: 500, body: "{}" }));
  await type(page, "zermatt");
  await expect(option(page, /^Zermatt weekend/)).toBeVisible();
  await expect(palette(page).getByText("Contacts couldn't be searched. Try again.")).toBeVisible({
    timeout: 15_000,
  });
});
