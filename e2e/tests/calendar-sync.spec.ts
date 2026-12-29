import { API_URL, api, household, pageOption, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const row = (page: Page, name: string) =>
  page.getByTestId("calendar-row").filter({ hasText: new RegExp(`^${name}`) });

/** A CalDAV PROPFIND as a device sends it, signed in with email and app password. */
async function propfind(email: string, password: string) {
  const r = await fetch(`${API_URL}/dav/`, {
    method: "PROPFIND",
    headers: {
      authorization: `Basic ${Buffer.from(`${email}:${password}`).toString("base64")}`,
      depth: "0",
      "content-type": "application/xml",
    },
    body: '<propfind xmlns="DAV:"><prop><current-user-principal/></prop></propfind>',
  });
  return r.status;
}

async function openSettings(page: Page, name: string) {
  await row(page, name).getByRole("button", { name: "Calendar actions" }).click();
  await page.getByRole("menuitem", { name: "Calendar settings" }).click();
  return page.getByRole("dialog", { name: name });
}

test("a member connects a device with an app password and revokes it", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await pageOption(page, "Sync");
  const dialog = page.getByRole("dialog", { name: "Sync with your devices" });

  // The CalDAV details a device asks for.
  await expect(dialog.getByRole("textbox", { name: "Server", exact: true })).toHaveValue(
    `${API_URL}/dav/`,
  );
  await expect(dialog.getByRole("textbox", { name: "User name", exact: true })).toHaveValue(
    owner.email,
  );
  await expect(dialog.getByText("No app password yet.")).toBeVisible();

  // One app password per device; the secret shows once and signs a device in.
  await dialog.getByLabel("Device name").fill("My iPhone");
  await dialog.getByRole("button", { name: "Create app password" }).click();
  const secret = await dialog.getByRole("textbox", { name: "Password", exact: true }).inputValue();
  expect(secret).toMatch(/^hdav_/);
  await expect(dialog.getByTestId("app-password")).toHaveText(/My iPhone/);
  expect(await propfind(owner.email, secret)).toBe(207);
  // The Homy password or an API token doesn't open CalDAV.
  expect(await propfind(owner.email, owner.token)).toBe(401);

  // The read-only link is still here.
  await expect(dialog.getByRole("button", { name: "Create link" })).toBeVisible();

  // Revoking turns the device off.
  await dialog.getByRole("button", { name: "Revoke My iPhone" }).click();
  await expect(dialog.getByTestId("app-password")).toHaveCount(0);
  expect(await propfind(owner.email, secret)).toBe(401);
});

test("reminders: calendar defaults, per event, and only managers change Family defaults", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  // The owner gives the Family calendar a default reminder of 15 minutes.
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  const settings = await openSettings(page, "Family");
  await settings.getByRole("combobox", { name: "Default reminders" }).click();
  await page.getByRole("option", { name: "15 minutes before" }).click();
  await expect(page.getByText("Saved").first()).toBeVisible();
  await expect(settings.getByTestId("reminder")).toHaveText(["15 minutes before"]);
  await page.keyboard.press("Escape");

  // A new Family event starts with it; the owner adds a custom one, 3 hours before.
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Dentist");
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(sheet.getByTestId("reminder")).toHaveText(["15 minutes before"]);
  // The list moves into place as it opens, so a click right then can miss: retry until the
  // custom fields show.
  const custom = page.getByRole("option", { name: "Custom…" });
  await expect(async () => {
    if (!(await custom.isVisible()))
      await sheet.getByRole("combobox", { name: "Reminders" }).click();
    await custom.click({ timeout: 2_000 });
    await expect(sheet.getByLabel("How long before")).toBeVisible({ timeout: 1_000 });
  }).toPass();
  await sheet.getByLabel("How long before").fill("3");
  await sheet.getByRole("button", { name: "Add", exact: true }).click();
  await expect(sheet.getByTestId("reminder")).toHaveText(["15 minutes before", "3 hours before"]);
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();

  const day = (d: number) => new Date(Date.now() + d * 86400000).toISOString().slice(0, 10);
  const [from, to] = [day(-1), day(2)];
  const { json } = await api(
    "GET",
    `/api/events?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`,
    owner.token,
  );
  const dentist = json.find((o: { title: string }) => o.title === "Dentist");
  const event = await api("GET", `/api/events/${dentist.ref_id}`, owner.token);
  expect(event.json.reminders).toEqual([15, 180]);

  // Removing one on the event keeps the other.
  await page
    .getByRole("button", { name: /Dentist/ })
    .first()
    .click();
  const edit = page.getByRole("dialog");
  await edit.getByRole("button", { name: "Edit" }).click();
  await edit.getByRole("button", { name: "Remove reminder 15 minutes before" }).click();
  await edit.getByRole("button", { name: "Save" }).click();
  await expect(edit).toBeHidden();
  await expect
    .poll(
      async () => (await api("GET", `/api/events/${dentist.ref_id}`, owner.token)).json.reminders,
    )
    .toEqual([180]);

  // Ana sees the Family defaults but can't change them.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  const anaSettings = await openSettings(anaPage, "Family");
  await expect(anaSettings.getByTestId("reminder")).toHaveText(["15 minutes before"]);
  await expect(anaSettings.getByRole("combobox", { name: "Default reminders" })).toHaveCount(0);
  await expect(
    anaSettings.getByRole("button", { name: "Remove reminder 15 minutes before" }),
  ).toBeDisabled();
});
