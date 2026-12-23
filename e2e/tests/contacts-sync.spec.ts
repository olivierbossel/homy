import { expect, type Page, test } from "@playwright/test";
import { API_URL, household, signedIn } from "./helpers";

type Kind = "apple" | "android";
type Config = { serverUrl: string; username: string; password: string } & Record<string, unknown>;

declare global {
  interface Window {
    __HOMY_FAKE_CALENDAR_DEVICE__?: unknown;
    __deviceLog?: { opened: string[]; connected: Config[] };
  }
}

/** The platform's part, played in the page: one "Homy" account syncing calendars and contacts. */
async function fakeDevice(page: Page, kind: Kind) {
  await page.addInitScript((kind: Kind) => {
    const key = "fake-calendar-device";
    const state = () => JSON.parse(sessionStorage.getItem(key) ?? '{"connected":null}');
    const save = (s: unknown) => sessionStorage.setItem(key, JSON.stringify(s));
    const log = JSON.parse(sessionStorage.getItem(`${key}-log`) ?? '{"opened":[],"connected":[]}');
    window.__deviceLog = log;
    const keep = () => sessionStorage.setItem(`${key}-log`, JSON.stringify(log));
    window.__HOMY_FAKE_CALENDAR_DEVICE__ = {
      kind,
      name: async () => (kind === "apple" ? "iPhone" : "Pixel 8"),
      status: async () => {
        const c = state().connected;
        return {
          connected: !!c,
          account: c?.username ?? null,
          device: "Pixel 8",
          calendars: !!c?.calendars,
          contacts: !!c?.contacts,
        };
      },
      connect: async (c: Config) => {
        log.connected.push(c);
        keep();
        save({ connected: c });
      },
      disconnect: async () => save({ connected: null }),
      sync: async () => true,
      open: async (url: string) => {
        log.opened.push(url);
        keep();
      },
    };
  }, kind);
}

async function propfind(path: string, email: string, password: string) {
  const r = await fetch(`${API_URL}${path}`, {
    method: "PROPFIND",
    headers: {
      authorization: `Basic ${Buffer.from(`${email}:${password}`).toString("base64")}`,
      depth: "1",
    },
  });
  return r.status;
}

const last = (page: Page) =>
  page.evaluate(() => {
    const c = window.__deviceLog?.connected ?? [];
    return c[c.length - 1];
  });

test("an iPhone gets one profile with contacts and calendars", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await fakeDevice(page, "apple");
  await page.goto("/contacts");

  const offer = page.getByTestId("device-offer");
  await expect(offer).toContainText("Add Homy contacts to this iPhone");
  await offer.getByRole("button", { name: "Add contacts" }).click();
  await expect(page.getByText("Profile opened. Install it to finish.")).toBeVisible();
  await expect(offer).toBeHidden();
  const [url] = await page.evaluate(() => window.__deviceLog?.opened ?? []);
  expect(url).toMatch(new RegExp(`^${API_URL}/api/contacts/profile/.+\\.mobileconfig$`));

  // Opened without the app's session: a CardDAV and a CalDAV account, working once.
  const profile = await fetch(url);
  expect(profile.status).toBe(200);
  const body = await profile.text();
  expect(body).toContain("<string>com.apple.carddav.account</string>");
  expect(body).toContain("<string>com.apple.caldav.account</string>");
  const secret = /<key>CardDAVPassword<\/key>\s*<string>([^<]+)<\/string>/.exec(body)?.[1] ?? "";
  expect(await propfind("/dav/addressbooks/", owner.email, secret)).toBe(207);
  expect((await fetch(url)).status).toBe(404);

  // The profile carried calendars too: Calendar doesn't offer it again.
  await page.reload();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);
  await page.goto("/calendar");
  await expect(page.getByRole("heading", { name: "Calendars" })).toBeVisible();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);

  // The Sync dialog lists the device's app password and can add it again.
  await page.goto("/contacts");
  await page.getByRole("button", { name: "Sync", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Sync with your devices" });
  await expect(dialog.getByText("Contacts apps (CardDAV)")).toBeVisible();
  await expect(dialog.getByTestId("app-password")).toHaveText(/iPhone/);
  await expect(dialog.getByRole("button", { name: "Add to this iPhone" })).toBeVisible();
});

test("an Android phone syncs contacts and calendars apart on one account", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await fakeDevice(page, "android");
  await page.goto("/contacts");

  // Dismissing the offer keeps it away; the Sync dialog still has it.
  await page.getByTestId("device-offer").getByRole("button", { name: "Not now" }).last().click();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("button", { name: "Sync", exact: true })).toBeVisible();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);

  await page.getByRole("button", { name: "Sync", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Sync with your devices" });
  const here = dialog.getByTestId("this-device");
  await here.getByRole("button", { name: "Add to this Pixel 8" }).click();
  await expect(here).toContainText("On this phone");
  let config = await last(page);
  expect(config).toMatchObject({
    serverUrl: API_URL,
    username: owner.email,
    contacts: true,
    calendars: false,
  });
  expect(await propfind("/dav/addressbooks/", owner.email, config.password)).toBe(207);

  // Calendar still offers its part, and adding it keeps contacts.
  await page.goto("/calendar");
  const offer = page.getByTestId("device-offer");
  await expect(offer).toContainText("Pixel 8");
  await page.getByRole("button", { name: "Sync", exact: true }).click();
  const calHere = page.getByRole("dialog").getByTestId("this-device");
  await calHere.getByRole("button", { name: "Add to this Pixel 8" }).click();
  await expect(calHere).toContainText("On this phone");
  config = await last(page);
  expect(config).toMatchObject({ calendars: true, contacts: true });

  // Stopping contacts keeps calendars.
  await page.goto("/contacts");
  await page.getByRole("button", { name: "Sync", exact: true }).click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Stop syncing contacts here" })
    .click();
  await expect(
    page.getByRole("dialog").getByRole("button", { name: "Add to this Pixel 8" }),
  ).toBeVisible();
  config = await last(page);
  expect(config).toMatchObject({ calendars: true, contacts: false });
});
