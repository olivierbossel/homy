import { sideways, smallControls } from "./comfort";
import { api, household, type Member, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The 15th of the current month, as `YYYY-MM-DD` and as the month grid labels its cell. */
function midMonth() {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth(), 15);
  const pad = (n: number) => String(n).padStart(2, "0");
  return {
    iso: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`,
    label: d.toLocaleDateString("en", { dateStyle: "full" }),
  };
}

const dayCell = (page: Page, label: string) => page.getByRole("button", { name: label });

test("create an event, see it in the month, edit it and delete it", async ({ browser }) => {
  const { owner } = await household();
  const day = midMonth();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await expect(page.getByRole("heading", { name: /\d{4}/ }).first()).toBeVisible();

  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Dentist");
  await sheet.locator('input[type="date"]').first().fill(day.iso);
  // The end moves with the start: still one day.
  await expect(sheet.locator('input[type="date"]').last()).toHaveValue(day.iso);
  await sheet.locator('input[type="time"][aria-label="Starts"]').fill("14:30");
  await sheet.locator('input[type="time"][aria-label="Ends"]').fill("15:15");
  await sheet.getByLabel("Location").fill("Rue du Lac 4");
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();

  // In the month grid, on the 15th, with its time.
  const cell = dayCell(page, day.label);
  await expect(cell).toContainText("Dentist");
  await expect(cell).toContainText(/2:30|14:30/);

  // Open it from the day's agenda and rename it.
  await cell.click();
  await page.getByRole("button", { name: /Dentist/ }).click();
  await sheet.getByRole("button", { name: "Edit" }).click();
  await expect(sheet.getByLabel("Title")).toHaveValue("Dentist");
  await expect(sheet.getByLabel("Location")).toHaveValue("Rue du Lac 4");
  await sheet.getByLabel("Title").fill("Dentist (Léo)");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(sheet).toBeHidden();
  await expect(cell).toContainText("Dentist (Léo)");

  // Delete it after confirming.
  await page.getByRole("button", { name: /Dentist \(Léo\)/ }).click();
  await sheet.getByRole("button", { name: "Delete" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete “Dentist (Léo)”?" });
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(confirm).toBeHidden();
  await expect(cell).not.toContainText("Dentist");
  await expect(page.getByText("Nothing planned this day.")).toBeVisible();
});

test("an event opens to be read; Edit changes it, Cancel goes back", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await addEvent(owner, "Piano", thisWeek(1, 17), thisWeek(1, 18), {
    rrule: "FREQ=WEEKLY",
    location: "Rue du Lac 4",
    notes: "Bring the scores",
    reminders: [15],
    guests: [{ email: ana.email, name: "Ana Keller" }],
  });
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  await view(page, "Week").click();
  await page.getByRole("button", { name: "Next week" }).click();
  const block = page.getByTestId("time-grid").getByRole("button", { name: /^Piano/ });

  // With the keyboard alone. The occurrence opened, not the first one of the series.
  await block.press("Enter");
  const sheet = page.getByRole("dialog");
  const edit = sheet.getByRole("button", { name: "Edit" });
  await expect(edit).toBeVisible();
  await expect(sheet.locator("[data-slot=dialog-description]")).toContainText(
    new RegExp(`\\b${thisWeek(8).getDate()}\\b`),
  );
  await expect(sheet.getByText("Every week")).toBeVisible();
  await expect(sheet.getByRole("link", { name: "Rue du Lac 4" })).toBeVisible();
  await expect(sheet.getByText("Bring the scores")).toBeVisible();
  await expect(sheet.getByText("15 minutes before")).toBeVisible();
  await expect(sheet.getByRole("list", { name: "Guests" })).toContainText("Ana Keller");
  await expect(sheet.getByRole("textbox")).toHaveCount(0);
  await expect(sheet.getByRole("button", { name: "Save" })).toHaveCount(0);
  expect(await smallControls(page)).toEqual([]);

  // Nothing runs off its side on a small phone.
  await page.setViewportSize({ width: 360, height: 740 });
  const body = sheet.locator("[data-slot=dialog-body]");
  await expect.poll(() => body.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
  await page.setViewportSize({ width: 1440, height: 900 });

  // Cancel forgets what was typed.
  await edit.press("Enter");
  await sheet.getByLabel("Title").fill("Violin");
  await sheet.getByRole("button", { name: "Cancel" }).press("Enter");
  await expect(sheet.getByRole("heading", { name: "Piano" })).toBeVisible();
  await edit.press("Enter");
  await expect(sheet.getByLabel("Title")).toHaveValue("Piano");
  await sheet.getByLabel("Title").fill("Piano lesson");
  await sheet.getByRole("button", { name: "Save" }).press("Enter");
  await expect(sheet).toBeHidden();

  // Opened again, it is read first.
  await expect(block).toContainText("Piano lesson");
  await block.press("Enter");
  await expect(edit).toBeVisible();
  await expect(sheet.getByLabel("Title")).toHaveCount(0);
});

test("a Family event is in every member's calendar", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const day = midMonth();

  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Grandma's birthday dinner");
  await sheet.locator('input[type="date"]').first().fill(day.iso);
  // New events start in my own calendar; sharing one is a choice.
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Personal/);
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Family/);
  await expect(sheet.getByText("Everyone in the household can see it.")).toBeVisible();
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
  await expect(dayCell(page, day.label)).toContainText("Grandma's birthday dinner");

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  const cell = dayCell(anaPage, day.label);
  await expect(cell).toContainText("Grandma's birthday dinner");
  await cell.click();
  const row = anaPage.getByRole("button", { name: /Grandma's birthday dinner/ });
  await expect(row).toBeVisible();
  // It wears the Family badge.
  await expect(row.getByRole("img", { name: /^Family · Everyone/ })).toBeVisible();
});

test("a new event opened before the spaces load still starts in Mine", async ({ browser }) => {
  const { owner } = await household([]);
  const page = await signedIn(browser, owner);
  let release = () => {};
  const held = new Promise<void>((done) => {
    release = done;
  });
  await page.route("**/api/spaces", async (route) => {
    await held;
    await route.continue();
  });
  const calendars = page.waitForResponse("**/api/calendars");
  await page.goto("/calendar");
  await (await calendars).finished();
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Doctor");
  release();
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Personal/);
  await expect(sheet.getByLabel("Title")).toHaveValue("Doctor");
});

// ---------------------------------------------------------------- day and week

const pad = (n: number) => String(n).padStart(2, "0");
const iso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const full = (d: Date) => d.toLocaleDateString("en", { dateStyle: "full" });
const view = (page: Page, name: "Day" | "Week" | "Month") => page.getByRole("tab", { name });

/** Day `i` (0 is Monday) of this week, at an hour. */
function thisWeek(i: number, hour = 0, minute = 0): Date {
  const d = new Date();
  const monday = d.getDate() - ((d.getDay() + 6) % 7);
  return new Date(d.getFullYear(), d.getMonth(), monday + i, hour, minute);
}

async function addEvent(member: Member, title: string, from: Date, to: Date, more = {}) {
  const r = await api("POST", "/api/events", member.token, {
    title,
    starts_at: from.toISOString(),
    ends_at: to.toISOString(),
    tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
    space: "mine",
    ...more,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("the week and the day show events at their hours", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await addEvent(owner, "Dentist", thisWeek(1, 10), thisWeek(1, 11), { space: "family" });
  await addEvent(owner, "Call the bank", thisWeek(1, 10, 30), thisWeek(1, 11, 30));
  await addEvent(owner, "Lunch", thisWeek(2, 12), thisWeek(2, 13));
  await addEvent(owner, "Ski camp", thisWeek(2), thisWeek(5), { all_day: true });
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  // Later in the day the hours open further down, past the events of the morning.
  await page.clock.setFixedTime(new Date(new Date().setHours(9, 0, 0, 0)));
  await page.goto("/calendar");
  await view(page, "Week").click();

  const block = (name: string) => page.getByTestId("time-grid").getByRole("button", { name });
  const box = async (name: string) => {
    const b = await block(name).boundingBox();
    if (!b) throw new Error(`${name} is not shown`);
    return b;
  };
  await expect(block("Dentist")).toBeInViewport();
  const [dentist, bank, lunch, camp] = [
    await box("Dentist"),
    await box("Call the bank"),
    await box("Lunch"),
    await box("Ski camp"),
  ];
  // Half an hour later is lower, beside the event it overlaps; the next day is to the right.
  expect(bank.y).toBeGreaterThan(dentist.y);
  expect(bank.x).toBeGreaterThanOrEqual(dentist.x + dentist.width);
  expect(lunch.x).toBeGreaterThanOrEqual(bank.x + bank.width);
  expect(lunch.width).toBeGreaterThan(dentist.width * 1.8);
  // The camp is one piece over its three days, above the hours.
  expect(camp.width).toBeGreaterThan(lunch.width * 2.8);
  expect(camp.y + camp.height).toBeLessThanOrEqual(dentist.y);

  // One click opens an event.
  await block("Dentist").click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByRole("heading", { name: "Dentist" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  // A right click has its menu.
  await block("Lunch").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open" }).click();
  await expect(sheet.getByRole("heading", { name: "Lunch" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  // Another week, and back.
  await page.getByRole("button", { name: "Next week" }).click();
  await expect(block("Dentist")).toHaveCount(0);
  await page.getByRole("button", { name: "Today", exact: true }).click();
  await expect(block("Dentist")).toBeVisible();

  // A day of the week opens alone; the arrows go day by day.
  await page.getByRole("button", { name: `Show ${full(thisWeek(1))}` }).click();
  await expect(view(page, "Day")).toHaveAttribute("aria-selected", "true");
  await expect(block("Dentist")).toBeVisible();
  await expect(block("Lunch")).toHaveCount(0);
  await page.getByRole("button", { name: "Next day" }).click();
  await expect(block("Lunch")).toBeVisible();
  await expect(block("Ski camp")).toBeVisible();

  // The device remembers the view.
  await page.reload();
  await expect(view(page, "Day")).toHaveAttribute("aria-selected", "true");

  // Another member sees what is shared at its hour, not the rest.
  const [ana] = members;
  const anaPage = await signedIn(browser, ana, { viewport: { width: 1440, height: 900 } });
  await anaPage.goto("/calendar");
  await view(anaPage, "Week").click();
  const hers = anaPage.getByTestId("time-grid");
  await expect(hers.getByRole("button", { name: "Dentist" })).toBeVisible();
  await expect(hers.getByRole("button", { name: "Call the bank" })).toHaveCount(0);
});

test("free time adds an event then", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  await view(page, "Week").click();
  const thursday = thisWeek(3);
  const free = page.getByRole("button", { name: `New event on ${full(thursday)}` });
  const height = (await free.boundingBox())?.height ?? 0;
  await free.click({ position: { x: 20, y: (height / 24) * 14 + 4 } });
  const sheet = page.getByRole("dialog");
  await expect(sheet.locator('input[type="date"]').first()).toHaveValue(iso(thursday));
  await expect(sheet.locator('input[type="time"][aria-label="Starts"]')).toHaveValue("14:00");
  await expect(sheet.locator('input[type="time"][aria-label="Ends"]')).toHaveValue("15:00");
  await sheet.getByLabel("Title").fill("Haircut");
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
  await expect(
    page.getByTestId("time-grid").getByRole("button", { name: "Haircut" }),
  ).toBeVisible();
});

test("a drag over free time chooses the start and the end", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  const sheet = page.getByRole("dialog");
  const preview = page.getByTestId("drag-time");
  const starts = sheet.locator('input[type="time"][aria-label="Starts"]');
  const ends = sheet.locator('input[type="time"][aria-label="Ends"]');
  const dates = sheet.locator('input[type="date"]');

  for (const [name, day] of [
    ["Week", thisWeek(3)],
    ["Day", thisWeek(4)],
  ] as const) {
    if (name === "Week") await view(page, "Week").click();
    else await page.getByRole("button", { name: `Show ${full(day)}` }).click();
    const free = page.getByRole("button", { name: `New event on ${full(day)}` });
    // 14:00 in the middle of the hours, so that nothing scrolls under the pointer.
    await free.evaluate((el) => {
      const pane = el.closest("[data-hours]");
      if (pane) pane.scrollTop = (el.clientHeight / 24) * 14 - pane.clientHeight / 2;
    });
    const at = async (hour: number) => {
      const box = await free.boundingBox();
      if (!box) throw new Error("the day is not shown");
      return [box.x + 20, box.y + (box.height / 24) * hour] as const;
    };

    // Down, from 14:00 to 15:45.
    await page.mouse.move(...(await at(14.1)));
    await page.mouse.down();
    await page.mouse.move(...(await at(15.7)), { steps: 5 });
    await expect(preview, name).toHaveText(/0?2:00 PM – 0?3:45 PM/);
    await page.mouse.up();
    await expect(preview).toHaveCount(0);
    await expect(dates.first()).toHaveValue(iso(day));
    await expect(starts).toHaveValue("14:00");
    await expect(ends).toHaveValue("15:45");
    if (name === "Week") {
      await sheet.getByLabel("Title").fill("Haircut");
      await sheet.getByRole("button", { name: "Add event" }).click();
      await expect(sheet).toBeHidden();
      await expect(
        page.getByTestId("time-grid").getByRole("button", { name: "Haircut" }),
      ).toBeVisible();
    } else {
      await page.keyboard.press("Escape");
      await expect(sheet).toBeHidden();
    }

    // Up, from 13:30 to 12:15.
    await page.mouse.move(...(await at(13.6)));
    await page.mouse.down();
    await page.mouse.move(...(await at(12.3)), { steps: 5 });
    await page.mouse.up();
    await expect(starts).toHaveValue("12:15");
    await expect(ends).toHaveValue("14:00");
    await page.keyboard.press("Escape");
    await expect(sheet).toBeHidden();

    // Escape gives up: letting go adds nothing.
    await page.mouse.move(...(await at(12.1)));
    await page.mouse.down();
    await page.mouse.move(...(await at(13.2)), { steps: 5 });
    await expect(preview).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(preview).toHaveCount(0);
    await page.mouse.up();
    await expect(sheet).toBeHidden();
  }

  // Held at the bottom, the hours scroll to the end of the day: midnight is the next day's.
  const free = page.getByRole("button", { name: `New event on ${full(thisWeek(4))}` });
  const pane = await page.locator("[data-hours]").boundingBox();
  const box = await free.boundingBox();
  if (!pane || !box) throw new Error("the hours are not shown");
  await page.mouse.move(box.x + 20, pane.y + pane.height - 80);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, pane.y + pane.height + 20, { steps: 5 });
  await expect(preview).toHaveText(/– 12:00 AM/);
  await page.mouse.up();
  await expect(ends).toHaveValue("00:00");
  await expect(dates.first()).toHaveValue(iso(thisWeek(4)));
  await expect(dates.nth(1)).toHaveValue(iso(thisWeek(5)));
});

test("the views work with the keyboard alone", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  // In the month, arrows go from day to day.
  const mid = midMonth();
  await dayCell(page, mid.label).focus();
  await page.keyboard.press("ArrowRight");
  const next = new Date(new Date().getFullYear(), new Date().getMonth(), 16);
  await expect(dayCell(page, full(next))).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dayCell(page, full(next))).toHaveAttribute("aria-pressed", "true");

  await view(page, "Month").focus();
  await page.keyboard.press("ArrowLeft");
  await expect(view(page, "Week")).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowLeft");
  await expect(view(page, "Day")).toHaveAttribute("aria-selected", "true");

  // The free time of the day opens a new event at 9.
  await page.getByRole("button", { name: `New event on ${full(next)}` }).focus();
  await page.keyboard.press("Enter");
  const sheet = page.getByRole("dialog");
  await expect(sheet.locator('input[type="date"]').first()).toHaveValue(iso(next));
  await expect(sheet.locator('input[type="time"][aria-label="Starts"]')).toHaveValue("09:00");
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();
});

test("on a phone the week is a list of days @mobile", async ({ browser }) => {
  const { owner } = await household();
  await addEvent(owner, "Dentist", thisWeek(1, 10), thisWeek(1, 10, 30));
  const page = await signedIn(browser, owner, {
    viewport: { width: 360, height: 740 },
    touch: true,
  });
  await page.goto("/calendar");
  for (const name of ["Month", "Week", "Day"] as const) {
    await view(page, name).click();
    await expect(view(page, name)).toHaveAttribute("aria-selected", "true");
    if (name === "Week") {
      const list = page.getByTestId("week-list");
      await expect(list.getByRole("button", { name: /Dentist/ })).toBeVisible();
      await list.getByRole("button", { name: `Show ${full(thisWeek(1))}` }).click();
      await expect(
        page.getByTestId("time-grid").getByRole("button", { name: "Dentist" }),
      ).toBeVisible();
      expect(await smallControls(page)).toEqual([]);
      await view(page, "Week").click();
      await expect(list).toBeVisible();
    }
    expect(await smallControls(page), name).toEqual([]);
    expect(await sideways(page), name).toBe(0);
  }
});

// ---------------------------------------------------------------- context menus

test("in the month, a double-click adds an event on the day, or opens the event", async ({
  browser,
}) => {
  const { owner } = await household();
  const month = new Date().toLocaleDateString("sv").slice(0, 7);
  const made = await api("POST", "/api/events", owner.token, {
    title: "Dentist",
    starts_at: `${month}-14T12:00:00Z`,
    ends_at: `${month}-14T13:00:00Z`,
    tz: "UTC",
  });
  expect(made.status).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  const day = (d: string) =>
    page.getByRole("button", {
      name: new Date(`${d}T12:00:00`).toLocaleDateString("en", { dateStyle: "full" }),
      exact: true,
    });
  const modal = page.getByRole("dialog");

  await day(`${month}-15`).dblclick();
  await expect(modal.getByRole("heading", { name: "New event" })).toBeVisible();
  await expect(modal.getByLabel("Starts").first()).toHaveValue(`${month}-15`);
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);

  await day(`${month}-14`).getByText("Dentist").dblclick();
  await expect(modal.getByRole("heading", { name: "Dentist" })).toBeVisible();
  await page.keyboard.press("Escape");

  // One click only selects the day.
  await day(`${month}-16`).click();
  await expect(day(`${month}-16`)).toHaveAttribute("aria-pressed", "true");
  await expect(modal).toHaveCount(0);
});

test("the month has context menus on its events and days", async ({ browser }) => {
  const { owner } = await household();
  const day = midMonth();
  const at = (hour: number, plus = 0) => {
    const d = new Date(`${day.iso}T00:00`);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + plus, hour);
  };
  await addEvent(owner, "Dentist", at(10), at(11));
  await addEvent(owner, "Piano", at(17), at(18), { rrule: "FREQ=WEEKLY" });
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  const cell = dayCell(page, day.label);
  const menu = page.getByRole("menu");
  const item = (name: string) => menu.getByRole("menuitem", { name, exact: true });
  const sheet = page.getByRole("dialog");

  // An event opens from its menu.
  await cell.getByText("Dentist").click({ button: "right" });
  await item("Open").click();
  await expect(sheet.getByRole("heading", { name: "Dentist" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  // Delete asks first; an event that doesn't repeat has nothing to skip.
  await cell.getByText("Dentist").click({ button: "right" });
  await expect(item("Skip this one")).toHaveCount(0);
  await item("Delete").click();
  const confirm = page.getByRole("dialog", { name: "Delete “Dentist”?" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await expect(cell).toContainText("Dentist");
  await cell.getByText("Dentist").click({ button: "right" });
  await item("Delete").click();
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(cell).not.toContainText("Dentist");

  // Skipping one occurrence keeps the others.
  const next = dayCell(page, full(at(0, 7)));
  await cell.getByText("Piano").click({ button: "right" });
  await expect(item("Delete all")).toBeVisible();
  await item("Skip this one").click();
  await expect(cell).not.toContainText("Piano");
  await expect(next).toContainText("Piano");

  // The day's own menu, with the keyboard alone.
  await cell.focus();
  await page.keyboard.press("Shift+F10");
  await expect(item("New event in Personal")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(sheet.locator('input[type="date"]').first()).toHaveValue(day.iso);
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  await cell.click({ button: "right", position: { x: 20, y: 20 } });
  await item(`Show ${day.label}`).click();
  await expect(view(page, "Day")).toHaveAttribute("aria-selected", "true");
});

test("an event the member is only invited to can't be deleted from its menu", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await addEvent(owner, "Board meeting", thisWeek(2, 10), thisWeek(2, 12), {
    guests: [{ email: ana.email }],
  });
  const page = await signedIn(browser, ana, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  await view(page, "Week").click();
  await page
    .getByTestId("time-grid")
    .getByRole("button", { name: /Board meeting/ })
    .click({ button: "right" });
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem", { name: "Open", exact: true })).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: /Delete/ })).toHaveCount(0);
});

/** The free time of a day in the week or the day, with 14:00 in the middle of the hours. */
async function freeTime(page: Page, day: Date) {
  const free = page.getByRole("button", { name: `New event on ${full(day)}` });
  await free.evaluate((el) => {
    const pane = el.closest("[data-hours]");
    if (pane) pane.scrollTop = (el.clientHeight / 24) * 14 - pane.clientHeight / 2;
  });
  const height = (await free.boundingBox())?.height ?? 0;
  /** A point in the free time, at an hour. */
  const at = (hour: number) => ({ x: 20, y: (height / 24) * hour + 4 });
  return { free, at };
}

const menuItem = (page: Page, name: string | RegExp) =>
  page.getByRole("menuitem", { name, exact: true });

test("free time has a menu: a new event in a calendar, all day, other views, calendars", async ({
  browser,
}) => {
  const { owner } = await household();
  const work = await api("POST", "/api/calendars", owner.token, {
    name: "Work",
    color: "amber",
    space: "mine",
  });
  expect(work.status).toBe(201);
  const wednesday = thisWeek(2);
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.goto("/calendar");
  await view(page, "Week").click();
  const { free, at } = await freeTime(page, wednesday);
  const menu = page.getByRole("menu").first();
  const sheet = page.getByRole("dialog");
  const starts = sheet.locator('input[type="time"][aria-label="Starts"]');

  // The calendars by space, at the half hour pointed at.
  await free.click({ button: "right", position: at(14.5) });
  await expect(menu.getByText("Family", { exact: true })).toBeVisible();
  await expect(menuItem(page, "New event in Personal")).toBeVisible();
  await expect(menuItem(page, "New event in Family")).toBeVisible();
  await expect(menuItem(page, /^Paste/)).toHaveCount(0);
  await expect(menuItem(page, "Show the week")).toHaveCount(0);
  // The mark stays on the time while the menu is open.
  await expect(free).toContainText("02:30 PM");
  await menuItem(page, "New event in Work").click();
  await expect(sheet.locator('input[type="date"]').first()).toHaveValue(iso(wednesday));
  await expect(starts).toHaveValue("14:30");
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Work/);
  await sheet.getByLabel("Title").fill("Stand-up");
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
  const standUp = page.getByTestId("time-grid").getByRole("button", { name: /Stand-up/ });
  await expect(standUp).toBeVisible();

  // A click beside the menu only closes it.
  await free.click({ button: "right", position: at(12) });
  await expect(menu).toBeVisible();
  await free.click({ position: at(10.5) });
  await expect(menu).toBeHidden();
  await expect(sheet).toHaveCount(0);

  await free.click({ button: "right", position: at(12) });
  await menuItem(page, "New all-day event").click();
  await expect(sheet.getByRole("checkbox", { name: "All day" })).toBeChecked();
  await expect(sheet.locator('input[type="date"]').nth(1)).toHaveValue(iso(wednesday));
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();

  // Hiding a calendar hides its events, and it is no longer offered for new ones.
  await free.click({ button: "right", position: at(12) });
  await menuItem(page, "Show calendars").click();
  const tick = page.getByRole("menuitemcheckbox", { name: "Work" });
  await expect(tick).toBeChecked();
  await tick.click();
  await expect(tick).not.toBeChecked();
  await expect(standUp).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await free.click({ button: "right", position: at(12) });
  await expect(menuItem(page, "New event in Personal")).toBeVisible();
  await expect(menuItem(page, "New event in Work")).toHaveCount(0);

  // The day alone, then its week.
  await menuItem(page, `Show ${full(wednesday)}`).click();
  await expect(view(page, "Day")).toHaveAttribute("aria-selected", "true");
  const day = await freeTime(page, wednesday);
  await day.free.click({ button: "right", position: day.at(14) });
  await menuItem(page, "Show the week").click();
  await expect(view(page, "Week")).toHaveAttribute("aria-selected", "true");

  // The heading of a day has the menu too.
  await page.getByRole("button", { name: `Show ${full(wednesday)}` }).click({ button: "right" });
  await expect(menuItem(page, "New event in Personal")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);

  // From the keyboard: the day, at 9.
  await free.focus();
  await page.keyboard.press("Shift+F10");
  await expect(menuItem(page, "New event in Personal")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(starts).toHaveValue("09:00");
});

test("an event is copied, duplicated and moved from its menu", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await addEvent(owner, "Review", thisWeek(1, 10), thisWeek(1, 11, 30), {
    location: "Rue du Lac 1, Vevey",
    meeting_url: "https://meet.example/review",
    rrule: "FREQ=WEEKLY",
    guests: [{ email: ana.email, name: "Ana Keller" }],
  });
  const page = await signedIn(browser, owner, { viewport: { width: 1440, height: 900 } });
  await page.addInitScript(() => {
    const opened: string[] = [];
    Object.assign(window, { opened });
    window.open = (url) => {
      opened.push(String(url));
      return null;
    };
  });
  await page.goto("/calendar");
  await view(page, "Week").click();
  const thursday = thisWeek(3);
  const { free, at } = await freeTime(page, thursday);
  const review = page.getByTestId("time-grid").getByRole("button", { name: /^Review/ });
  const sheet = page.getByRole("dialog");
  const events = async () => {
    const r = await api(
      "GET",
      `/api/events?from=${iso(thisWeek(0))}&to=${iso(thisWeek(6))}&tz=${Intl.DateTimeFormat().resolvedOptions().timeZone}`,
      owner.token,
    );
    return (r.json as Record<string, unknown>[]).filter((o) => o.title === "Review");
  };

  // Its call and its place.
  await review.click({ button: "right" });
  await menuItem(page, "Join meeting").click();
  await review.click({ button: "right" });
  await menuItem(page, "Open map").click();
  expect(await page.evaluate(() => (window as unknown as { opened: string[] }).opened)).toEqual([
    "https://meet.example/review",
    "https://www.google.com/maps/search/?api=1&query=Rue%20du%20Lac%201%2C%20Vevey",
  ]);

  // Copy, then paste at 14:00: as long, once, and nobody is invited again.
  await review.click({ button: "right" });
  await menuItem(page, "Copy").click();
  await expect(page.getByText("“Review” copied.")).toBeVisible();
  await free.click({ button: "right", position: at(14) });
  await menuItem(page, "Paste “Review”").click();
  await expect(review).toHaveCount(2);
  const pasted = (await events()).find((o) => o.date === iso(thursday));
  expect(pasted).toMatchObject({
    starts_at: thisWeek(3, 14).toISOString().replace(".000", ""),
    ends_at: thisWeek(3, 15, 30).toISOString().replace(".000", ""),
    recurring: false,
    meeting_url: "https://meet.example/review",
  });
  const details = await api("GET", `/api/events/${pasted?.ref_id}`, owner.token);
  expect(details.json.guests).toEqual([]);

  // The toast takes it back.
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(review).toHaveCount(1);

  // On the selected day, from the page's options: at its own time.
  await page.getByRole("button", { name: "Options" }).first().click();
  await menuItem(page, "Paste “Review”").click();
  await expect
    // On a Tuesday the series itself is today: only the pasted one doesn't repeat.
    .poll(async () => (await events()).filter((o) => !o.recurring).map((o) => o.date))
    .toEqual([iso(new Date())]);
  const today = (await events()).find((o) => !o.recurring);
  expect(new Date(String(today?.starts_at)).getHours()).toBe(10);
  await api("DELETE", `/api/events/${today?.ref_id}`, owner.token);
  await page.reload();
  await expect(review).toHaveCount(1);

  // A duplicate opens filled, guests included, and is saved on its own.
  await review.click({ button: "right" });
  await menuItem(page, "Duplicate").click();
  await expect(sheet.getByRole("heading", { name: "New event" })).toBeVisible();
  await expect(sheet.getByLabel("Title")).toHaveValue("Review");
  await expect(sheet.locator('input[type="date"]').first()).toHaveValue(iso(thisWeek(1)));
  await expect(sheet.locator('input[type="time"][aria-label="Ends"]')).toHaveValue("11:30");
  await expect(sheet.getByRole("list", { name: "Guests" }).getByText("Ana Keller")).toBeVisible();
  await sheet.getByLabel("Title").fill("Second look");
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
  const second = page.getByTestId("time-grid").getByRole("button", { name: /^Second look/ });
  await expect(second).toBeVisible();
  await expect(review).toHaveCount(1);

  // Moved to the Family's calendar, everyone sees it.
  await second.click({ button: "right" });
  await menuItem(page, "Move to calendar").click();
  await menuItem(page, "Family").click();
  await expect(page.getByText("Moved to Family")).toBeVisible();

  // The same actions without a right click.
  await review.click();
  await sheet.getByRole("button", { name: "Actions for Review" }).click();
  await menuItem(page, "Duplicate").click();
  await expect(sheet.getByRole("heading", { name: "New event" })).toBeVisible();
  await expect(sheet.getByLabel("Title")).toHaveValue("Review");
  await page.keyboard.press("Escape");

  // A guest can copy it, not move it.
  const anaPage = await signedIn(browser, ana, { viewport: { width: 1440, height: 900 } });
  await anaPage.goto("/calendar");
  await view(anaPage, "Week").click();
  await anaPage
    .getByTestId("time-grid")
    .getByRole("button", { name: /^Review/ })
    .click({ button: "right" });
  await expect(menuItem(anaPage, "Copy")).toBeVisible();
  await expect(menuItem(anaPage, "Move to calendar")).toHaveCount(0);
});

test("on a phone, a long press on free time opens its menu @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, {
    viewport: { width: 360, height: 740 },
    touch: true,
  });
  await page.goto("/calendar");
  await view(page, "Day").click();
  const { free, at } = await freeTime(page, new Date());
  const box = await free.boundingBox();
  const press = {
    bubbles: true,
    pointerType: "touch",
    isPrimary: true,
    button: 0,
    clientX: (box?.x ?? 0) + 20,
    clientY: (box?.y ?? 0) + at(14).y,
  };
  await free.dispatchEvent("pointerdown", press);
  await expect(menuItem(page, "New event in Personal")).toBeVisible();
  await free.dispatchEvent("pointerup", press);
  expect(await smallControls(page)).toEqual([]);
  await menuItem(page, "New event in Personal").click();
  await expect(
    page.getByRole("dialog").locator('input[type="time"][aria-label="Starts"]'),
  ).toHaveValue("14:00");
});
