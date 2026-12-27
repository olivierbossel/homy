import { api, household, signedIn, switchSpace } from "./helpers";
import { expect, type Page, test } from "./test";

const row = (page: Page, name: string) =>
  page.getByTestId("calendar-row").filter({ hasText: new RegExp(`^${name}`) });

/** New events start on the selected day (today), so they show in its agenda. */
async function newEvent(page: Page, title: string, calendar: string) {
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill(title);
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: calendar }).click();
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
}

test("the owner adds Family calendars, members add their own", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  // The owner adds a shared School calendar that agents may change.
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await expect(row(page, "Family")).toBeVisible();
  await page.getByRole("button", { name: "New calendar" }).click();
  const dialog = page.getByRole("dialog", { name: "New calendar" });
  await dialog.getByLabel("Name").fill("School");
  await dialog.getByRole("button", { name: "Amber" }).click();
  await dialog.getByRole("button", { name: "Family" }).click();
  await dialog.getByRole("combobox", { name: "Assistant and agents" }).click();
  await page.getByRole("option", { name: "Read and change events" }).click();
  await dialog.getByRole("button", { name: "Add calendar" }).click();
  await expect(dialog).toBeHidden();
  await expect(row(page, "School")).toBeVisible();

  // Ana sees it, can't add a Family calendar, and adds her own.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  await expect(row(anaPage, "School")).toBeVisible();
  await anaPage.getByRole("button", { name: "New calendar" }).click();
  const anaDialog = anaPage.getByRole("dialog", { name: "New calendar" });
  await expect(
    anaDialog.getByText("Only the owner and admins can add or change Family calendars."),
  ).toBeVisible();
  await expect(anaDialog.getByRole("button", { name: "Family" })).toHaveCount(0);
  await anaDialog.getByLabel("Name").fill("Sport");
  await anaDialog.getByRole("button", { name: "Add calendar" }).click();
  await expect(anaDialog).toBeHidden();
  await expect(row(anaPage, "Sport")).toBeVisible();

  // Her events go to the calendar she picks: School is shared, Sport is hers.
  await newEvent(anaPage, "Parents' evening", "School");
  await newEvent(anaPage, "Climbing", "Sport");
  await expect(anaPage.getByRole("button", { name: /Climbing/ })).toBeVisible();

  await page.reload();
  await expect(page.getByRole("button", { name: /Parents' evening/ })).toBeVisible();
  await expect(page.getByText("Climbing")).toHaveCount(0);
  await expect(row(page, "Sport")).toHaveCount(0);

  // Ana can't change the Family calendar's settings, only hide it.
  await row(anaPage, "School").getByRole("button", { name: "Calendar actions: School" }).click();
  await anaPage.getByRole("menuitem", { name: "Calendar settings" }).click();
  const sheet = anaPage.getByRole("dialog", { name: "School" });
  await expect(sheet.getByLabel("Name")).toBeDisabled();
  await expect(sheet.getByRole("button", { name: "Delete calendar" })).toHaveCount(0);
  await sheet.getByRole("button", { name: "Hide" }).click();
  await anaPage.keyboard.press("Escape");
  await expect(anaPage.getByRole("button", { name: /Parents' evening/ })).toHaveCount(0);
  // Hiding is hers only.
  await page.reload();
  await expect(page.getByRole("button", { name: /Parents' evening/ })).toBeVisible();
  // Show it again by clicking the calendar.
  await row(anaPage, "School")
    .getByRole("button", { name: /School: Hidden/ })
    .click();
  await expect(anaPage.getByRole("button", { name: /Parents' evening/ })).toBeVisible();
});

test("a calendar's context menu sets its agent access and deletes it", async ({ browser }) => {
  const { owner } = await household();
  const created = await api("POST", "/api/calendars", owner.token, {
    name: "Surprises",
    color: "pink",
  });
  expect(created.status).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");

  // Right click opens its actions.
  await row(page, "Surprises").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Calendar settings" }).click();
  const sheet = page.getByRole("dialog", { name: "Surprises" });
  await sheet.getByRole("combobox", { name: "Assistant and agents" }).click();
  await page.getByRole("option", { name: "No access" }).click();
  await expect(page.getByText("Saved").first()).toBeVisible();
  const cals = await api("GET", "/api/calendars", owner.token);
  expect(cals.json.find((c: { name: string }) => c.name === "Surprises").agent_access).toBe("none");
  await page.keyboard.press("Escape");

  // The default calendar offers no delete; Surprises does.
  await row(page, "Family").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Delete calendar" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await row(page, "Surprises").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete calendar" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete “Surprises” and its events?" });
  await confirm.getByRole("button", { name: "Delete calendar" }).click();
  await expect(row(page, "Surprises")).toHaveCount(0);
});

test("calendars on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await expect(row(page, "Family")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  expect(overflow).toBe(false);
});

test("events wear their calendar's color, and the panel groups calendars by space", async ({
  browser,
}) => {
  const { owner } = await household();
  const day = new Date().toLocaleDateString("sv");
  for (const [title, space] of [
    ["Dinner", "family"],
    ["Dentist", "mine"],
  ]) {
    const made = await api("POST", "/api/events", owner.token, {
      title,
      space,
      starts_at: `${day}T12:00:00Z`,
      ends_at: `${day}T13:00:00Z`,
      tz: "UTC",
    });
    expect(made.status).toBe(201);
  }
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  const main = page.getByRole("main");

  // One group per space, Mine first and without an icon.
  const groups = main.locator("[data-space-group]");
  await expect(groups).toHaveCount(2);
  await expect(groups.nth(0)).toContainText("Mine");
  await expect(groups.nth(0).getByTestId("calendar-row")).toHaveText(/^Personal/);
  await expect(main.getByRole("list", { name: "Family" })).toContainText("Family");
  const dinner = main.getByRole("button", { name: /Dinner.*Family/ });
  const dentist = main.getByRole("button", { name: /Dentist.*Mine.*Personal/ });
  await expect(dinner).toBeVisible();
  // Events of other spaces have the space's icon, in the month and in the day; mine have nothing.
  await expect(groups.nth(0).locator("[data-space-icon]")).toHaveCount(0);
  await expect(dinner.locator("[data-space-icon=users]")).toBeVisible();
  await expect(dentist.locator("[data-space-icon]")).toHaveCount(0);
  const chip = (title: string) => main.getByText(title).first().locator("..");
  await expect(chip("Dinner").locator("[data-space-icon=users]")).toBeVisible();
  await expect(chip("Dentist").locator("[data-space-icon]")).toHaveCount(0);
  const square = (row: typeof dinner) =>
    row.locator("[data-color-square]").getAttribute("data-color-square");
  expect(await square(dinner)).not.toBe(await square(dentist));

  // The chip's tooltip names the calendar.
  await main.getByText("Dentist").first().hover();
  await expect(page.getByRole("tooltip")).toHaveText("Dentist · Personal");

  // Hide Family with the keyboard.
  const family = main.getByRole("button", { name: "Family: Shown" });
  await family.focus();
  await page.keyboard.press("Enter");
  await expect(dinner).toHaveCount(0);
  await expect(dentist).toBeVisible();

  // A new calendar starts on a color no other has.
  await page.getByRole("button", { name: "New calendar" }).click();
  const dialog = page.getByRole("dialog", { name: "New calendar" });
  const pressed = dialog.getByRole("group", { name: "Color" }).locator('[aria-pressed="true"]');
  await expect(pressed).toHaveAttribute("aria-label", "Teal");
  await page.keyboard.press("Escape");

  // Family alone: its color stays, and no icon is left, in the month, the day or the panel.
  await switchSpace(page, /^Family/);
  await expect(groups).toHaveCount(1);
  await main.getByRole("button", { name: "Family: Hidden from your calendar" }).click();
  await expect(dinner.locator("[data-color-square]")).toBeVisible();
  await expect(main.locator("[data-space-icon]")).toHaveCount(0);
});
