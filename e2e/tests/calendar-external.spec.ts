import { API_URL, api, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const row = (page: Page, name: string) =>
  page.getByTestId("calendar-row").filter({ hasText: new RegExp(`^${name}`) });

async function openSettings(page: Page, name: string) {
  await row(page, name).getByRole("button", { name: "Calendar actions" }).click();
  await page.getByRole("menuitem", { name: "Calendar settings" }).click();
  return page.getByRole("dialog", { name });
}

/** Today at `hour`:00 local time, as the API takes it. */
function today(hour: number): string {
  const d = new Date();
  d.setHours(hour, 0, 0, 0);
  return d.toISOString();
}

/** Another household on the same server, with one calendar and an event in it: the "outside"
 * calendar service the tests connect to. */
async function otherHousehold(calendar: string, event: string) {
  const { owner } = await household();
  const cal = await api("POST", "/api/calendars", owner.token, {
    name: calendar,
    color: "green",
    space: "mine",
  });
  expect(cal.status, JSON.stringify(cal.json)).toBe(201);
  const ev = await api("POST", "/api/events", owner.token, {
    title: event,
    starts_at: today(10),
    ends_at: today(11),
    all_day: false,
    tz: Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
    calendar_id: cal.json.id,
  });
  expect(ev.status, JSON.stringify(ev.json)).toBe(201);
  return { owner, calendarId: cal.json.id as string };
}

test("a member subscribes to an .ics link: a read-only calendar", async ({ browser }) => {
  const bea = await otherHousehold("Bea club", "Club dinner");
  const feed = await api("POST", "/api/calendar/feed", bea.owner.token);
  const link = `${API_URL}/api/calendar/feed.ics?token=${feed.json.token}`;

  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await page.getByRole("button", { name: "New calendar" }).click();
  const dialog = page.getByRole("dialog", { name: "New calendar" });
  await dialog.getByRole("combobox", { name: "Source" }).click();
  await page.getByRole("option", { name: "Subscription (.ics link)" }).click();
  await dialog.getByLabel("Address").fill(link);
  await dialog.getByLabel("Name").fill("Club");
  await dialog.getByRole("button", { name: "Subscribe" }).click();
  await expect(page.getByText("Subscription added")).toBeVisible();
  await expect(dialog).toBeHidden();

  // Its events show; they can't be changed here.
  await expect(row(page, "Club")).toBeVisible();
  await page.getByRole("button", { name: /Club dinner/ }).click();
  const sheet = page.getByRole("dialog", { name: "Club dinner" });
  await expect(sheet.getByText("comes from a read-only calendar")).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Edit" })).toHaveCount(0);
  await expect(sheet.getByRole("button", { name: "Delete" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // Its events can be copied, not moved.
  await page.getByRole("button", { name: /Club dinner/ }).click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Copy", exact: true })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Move to calendar" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Delete" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // A subscription isn't offered for new events.
  await page.getByRole("button", { name: "New event" }).first().click();
  await page.getByRole("dialog").getByRole("combobox", { name: "Calendar" }).click();
  await expect(page.getByRole("option", { name: "Club" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  // Its settings tell where it comes from.
  const settings = await openSettings(page, "Club");
  await expect(settings.getByText("Subscription (.ics link) · Read only")).toBeVisible();
  await expect(settings.getByRole("button", { name: "Sync now" })).toBeVisible();
});

test("a member connects a CalDAV account in Connected accounts and syncs its calendar both ways", async ({
  browser,
}) => {
  const bea = await otherHousehold("Bea club", "Club dinner");
  const pw = await api("POST", "/api/calendar/app-passwords", bea.owner.token, {
    name: "Homy e2e",
  });
  expect(pw.status, JSON.stringify(pw.json)).toBe(201);

  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");

  // Calendar has no connect form of its own: it sends the member to Connected accounts.
  await page.getByRole("button", { name: "New calendar" }).click();
  let dialog = page.getByRole("dialog", { name: "New calendar" });
  await dialog.getByRole("combobox", { name: "Source" }).click();
  await expect(page.getByRole("option", { name: /CalDAV|Google|Microsoft/ })).toHaveCount(0);
  await page.getByRole("option", { name: "From a connected account" }).click();
  await expect(dialog.getByText(/None of your connected accounts has calendars yet/)).toBeVisible();
  await dialog.getByRole("link", { name: "Connect an account" }).click();
  // It opens beside Calendar, over the dialog, which waits under it.
  await expect(page).toHaveURL(/\/settings\/connections$/);
  await expect(page.getByRole("dialog", { name: "Settings · Connected accounts" })).toBeVisible();

  // "Other server" with calendars only. A wrong password is refused and nothing is saved.
  await page.getByRole("button", { name: "Connect an account" }).click();
  dialog = page.getByRole("dialog").last();
  await dialog.getByRole("button", { name: /^Other server/ }).click();
  for (const name of [/^Mail/, /^Contacts/]) {
    const box = dialog.getByRole("checkbox", { name });
    if ((await box.count()) > 0 && (await box.isChecked())) await box.click();
  }
  const cal = dialog.getByRole("checkbox", { name: /^Calendars/ });
  if (!(await cal.isChecked())) await cal.click();
  await dialog.getByLabel("Email address or login").fill(bea.owner.email);
  await dialog.getByLabel("Password", { exact: true }).fill("not-the-password");
  await dialog.getByLabel("CalDAV address").fill(`${API_URL}/dav/`);
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText("refused this user name and password")).toBeVisible();
  await dialog.getByLabel("Password", { exact: true }).fill(pw.json.secret);
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();

  // Connected: pick the account's calendars; adding one reads its events.
  dialog = page.getByRole("dialog", { name: "Add calendars" });
  const remote = dialog.getByTestId("remote-calendar").filter({ hasText: "Bea club" });
  await remote.getByRole("button", { name: "Add: Bea club" }).click();
  // Adding reads the calendar's events first, which takes a moment on a busy test server.
  await expect(page.getByText("“Bea club” added")).toBeVisible({ timeout: 20_000 });
  await dialog.getByRole("button", { name: "Done" }).click();

  await page.goto("/calendar");
  await expect(row(page, "Bea club")).toBeVisible();
  await expect(page.getByRole("button", { name: /Club dinner/ })).toBeVisible();

  // The account now shows under "From a connected account", with what is already added.
  await page.getByRole("button", { name: "New calendar" }).click();
  dialog = page.getByRole("dialog", { name: "New calendar" });
  await dialog.getByRole("combobox", { name: "Source" }).click();
  await page.getByRole("option", { name: "From a connected account" }).click();
  await dialog.getByRole("button", { name: bea.owner.email }).click();
  dialog = page.getByRole("dialog", { name: new RegExp(`^Calendars on ${bea.owner.email}`) });
  await expect(
    dialog.getByTestId("remote-calendar").filter({ hasText: "Bea club" }).getByText("Added"),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Done" }).click();

  // An event added in Homy goes to the account on the next sync.
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Rehearsal");
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Bea club" }).click();
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();

  const settings = await openSettings(page, "Bea club");
  await expect(settings.getByText(bea.owner.email)).toBeVisible();
  await settings.getByRole("button", { name: "Sync now" }).click();
  await expect(page.getByText("Synced", { exact: true })).toBeVisible({ timeout: 20_000 });
  const from = new Date(Date.now() - 86_400_000).toISOString().slice(0, 10);
  const to = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  const theirs = await api("GET", `/api/events?from=${from}&to=${to}&tz=UTC`, bea.owner.token);
  expect(JSON.stringify(theirs.json)).toContain("Rehearsal");

  // The account is managed in Connected accounts: disconnecting removes its calendars from
  // Homy, not from the account.
  await settings.getByRole("link", { name: "Manage in Connected accounts" }).click();
  await expect(page).toHaveURL(/\/settings\/connections$/);
  page.once("dialog", (d) => d.accept());
  await page
    .getByTestId("connection")
    .getByRole("button", { name: `Actions for ${bea.owner.email}` })
    .click();
  await page.getByRole("menuitem", { name: "Disconnect" }).click();
  await expect(page.getByTestId("connection")).toHaveCount(0);
  await page.goto("/calendar");
  await expect(row(page, "Bea club")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /Club dinner/ })).toHaveCount(0);
  const still = await api("GET", `/api/events?from=${from}&to=${to}&tz=UTC`, bea.owner.token);
  expect(JSON.stringify(still.json)).toContain("Club dinner");
});
