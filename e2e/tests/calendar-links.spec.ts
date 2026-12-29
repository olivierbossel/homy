import { readFileSync } from "node:fs";
import { api, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

type Member = Parameters<typeof signedIn>[1];

async function calendar(owner: Member, name: string, space: string) {
  const r = await api("POST", "/api/calendars", owner.token, { name, space });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

/** An event today, from 14:00 to 15:00 UTC. */
async function event(owner: Member, calendar_id: string, title: string, more: object = {}) {
  const day = new Date().toISOString().slice(0, 10);
  const r = await api("POST", "/api/events", owner.token, {
    calendar_id,
    title,
    starts_at: `${day}T14:00:00Z`,
    ends_at: `${day}T15:00:00Z`,
    ...more,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const row = (page: Page, name: string) =>
  page.getByTestId("calendar-row").filter({ hasText: new RegExp(`^${name}`) });

test("share two calendars by one link, open it without an account, then stop it", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const school = await calendar(owner, "School", "family");
  const club = await calendar(owner, "Club", "mine");
  const other = await calendar(owner, "Health", "mine");
  await event(owner, school, "School play", { notes: "Bring the costume", location: "Hall" });
  await event(owner, club, "Match");
  await event(owner, other, "Dentist");

  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  // From the menu of a calendar, which is picked; the second one by keyboard.
  await row(page, "School").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Share by link…" }).click();
  const dialog = page.getByRole("dialog", { name: "Share calendars" });
  await expect(dialog.getByRole("checkbox", { name: "School" })).toBeChecked();
  await dialog.getByRole("checkbox", { name: "Club" }).focus();
  await page.keyboard.press("Space");
  // Visitors only look, unless the member says otherwise.
  const edit = dialog.getByRole("switch", { name: "Allow to edit events" });
  await expect(edit).not.toBeChecked();
  await dialog.getByLabel("Name of the link").fill("Season dates");
  await dialog.getByLabel("Password").fill("cake4all");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  const made = dialog.getByTestId("calendar-links").getByRole("listitem");
  await expect(made.getByText("Season dates")).toBeVisible();
  await expect(made.getByText("School, Club")).toBeVisible();
  await expect(made.getByText("People can make changes")).toHaveCount(0);

  const links = await api("GET", "/api/calendar-shares", owner.token);
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/k/${links.json[0].token}`);
  await expect(visitor.getByText("This link is protected.", { exact: false })).toBeVisible();
  await expect(visitor.getByText("School")).toHaveCount(0);
  await expect(visitor.getByText("Season dates")).toHaveCount(0);
  await visitor.getByLabel("Password").fill("cake4all");
  await visitor.getByRole("button", { name: "Open" }).click();
  await expect(visitor.getByRole("heading", { name: "Season dates" })).toBeVisible();
  // The day selected first is today.
  const play = visitor.getByRole("button", { name: /School play.*School/ });
  const match = visitor.getByRole("button", { name: /Match.*Club/ });
  await expect(play).toBeVisible();
  await expect(match).toBeVisible();
  await expect(visitor.getByText("Dentist")).toHaveCount(0);
  await expect(visitor.getByRole("button", { name: "New event" })).toHaveCount(0);

  // One calendar out of view, and back.
  const toggle = visitor.getByRole("button", { name: "Club", exact: true });
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-pressed", "false");
  await expect(match).toHaveCount(0);
  await toggle.click();
  await expect(match).toBeVisible();

  await play.press("Enter");
  const card = visitor.getByRole("dialog", { name: "School play" });
  await expect(card.getByRole("link", { name: "Hall" })).toBeVisible();
  await expect(card.getByText("Bring the costume")).toHaveCount(0);
  await expect(card.getByRole("button", { name: "Edit" })).toHaveCount(0);
  await visitor.keyboard.press("Escape");
  const download = visitor.waitForEvent("download");
  await visitor.getByRole("link", { name: "Save the events" }).click();
  const file = readFileSync(await (await download).path(), "utf8");
  expect(file).toContain("SUMMARY:School play");
  expect(file).not.toContain("costume");
  expect(file).not.toContain("Dentist");

  // In Settings: its view counted, then stopped.
  await page.goto("/settings/links");
  const line = page.getByTestId("calendar-links").getByRole("listitem").first();
  await expect(line.getByText("1 view")).toBeVisible();
  await line.getByRole("button", { name: "Stop" }).click();
  await expect(line.getByText("Stopped")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();
});

test("visitors add, change and delete events when the link lets them", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const school = await calendar(owner, "School", "family");
  await event(owner, school, "School play", { notes: "Bring the costume" });
  await event(owner, school, "Choir", { rrule: "FREQ=WEEKLY" });

  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await row(page, "School").getByRole("button", { name: "Calendar actions: School" }).click();
  await page.getByRole("menuitem", { name: "Share by link…" }).click();
  const dialog = page.getByRole("dialog", { name: "Share calendars" });
  await dialog.getByRole("switch", { name: "Allow to edit events" }).focus();
  await page.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  const made = dialog.getByTestId("calendar-links").getByRole("listitem");
  await expect(made.getByText("People can make changes")).toBeVisible();

  const links = await api("GET", "/api/calendar-shares", owner.token);
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/k/${links.json[0].token}`);

  // Add, with the keyboard alone.
  await visitor.getByRole("button", { name: "New event", exact: true }).press("Enter");
  const form = visitor.getByRole("dialog", { name: "New event" });
  await expect(form.getByLabel("Title")).toBeFocused();
  await visitor.keyboard.type("Bake sale");
  await expect(form.getByLabel("Notes")).toHaveCount(0);
  await expect(form.getByText("Guests")).toHaveCount(0);
  await visitor.keyboard.press("Enter");
  await expect(form).toBeHidden();
  const item = (name: string) =>
    visitor.getByRole("listitem").getByRole("button", { name: new RegExp(name) });
  await expect(item("Bake sale")).toBeVisible();

  // Change, from the event.
  await item("School play").click();
  await visitor
    .getByRole("dialog", { name: "School play" })
    .getByRole("button", { name: "Edit" })
    .click();
  const editor = visitor.getByRole("dialog", { name: "School play" });
  await editor.getByLabel("Location").fill("Big hall");
  await editor.getByRole("button", { name: "Save" }).click();
  await expect(item("Big hall")).toBeVisible();

  // Skip one of a series, from the context menu; delete an event once asked.
  await item("Choir").click({ button: "right" });
  await visitor.getByRole("menuitem", { name: "Skip this one" }).click();
  await expect(item("Choir")).toHaveCount(0);
  await item("Bake sale").click({ button: "right" });
  await visitor.getByRole("menuitem", { name: "Delete" }).click();
  const confirm = visitor.getByRole("dialog", { name: "Delete “Bake sale”?" });
  await confirm.getByRole("button", { name: "Delete" }).click();
  // It closes once the event is deleted; until then the page behind it is hidden.
  await expect(confirm).toBeHidden();
  await expect(item("Bake sale")).toHaveCount(0);

  // The household has the changes, and kept what the visitor didn't see.
  const day = new Date().toISOString().slice(0, 10);
  const later = new Date(Date.now() + 8 * 86_400_000).toISOString().slice(0, 10);
  const all = (await api("GET", `/api/events?from=${day}&to=${later}&tz=UTC`, owner.token))
    .json as {
    title: string;
    ref_id: string;
  }[];
  expect(all.map((o) => o.title)).toEqual(["School play", "Choir"]);
  const play = await api("GET", `/api/events/${all[0]?.ref_id}`, owner.token);
  expect(play.json).toMatchObject({ location: "Big hall", notes: "Bring the costume" });
});

test("a child's link to calendars waits until a guardian approves it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo", child: true }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  await event(owner, await calendar(owner, "School", "family"), "School play");

  const kid = await signedIn(browser, leo);
  await kid.goto("/calendar");
  await row(kid, "School").click({ button: "right" });
  await kid.getByRole("menuitem", { name: "Share by link…" }).click();
  const dialog = kid.getByRole("dialog");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByText("Waiting for approval")).toBeVisible();
  const mine = await api("GET", "/api/calendar-shares", leo.token);
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/k/${mine.json[0].token}`);
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();

  const page = await signedIn(browser, owner);
  await page.goto("/settings/links");
  await page.getByLabel("Everyone's links").click();
  const line = page.getByTestId("calendar-links").getByRole("listitem").first();
  await line.getByRole("button", { name: "Approve" }).click();
  await expect(line.getByText("Active")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByRole("heading", { name: "School" })).toBeVisible();
});
