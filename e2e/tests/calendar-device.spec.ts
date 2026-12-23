import { expect, type Page, test } from "@playwright/test";
import { API_URL, household, signedIn } from "./helpers";

type Kind = "apple" | "android";

declare global {
  interface Window {
    __HOMY_FAKE_CALENDAR_DEVICE__?: unknown;
    __deviceLog?: { opened: string[]; connected: Record<string, string>[] };
  }
}

/** The platform's part, played in the page: what the app asks of the device is recorded. */
async function fakeDevice(page: Page, kind: Kind) {
  await page.addInitScript((kind: Kind) => {
    const key = "fake-calendar-device";
    const state = () => JSON.parse(sessionStorage.getItem(key) ?? '{"connected":null}');
    const save = (s: unknown) => sessionStorage.setItem(key, JSON.stringify(s));
    window.__deviceLog = { opened: [], connected: [] };
    window.__HOMY_FAKE_CALENDAR_DEVICE__ = {
      kind,
      name: async () => (kind === "apple" ? "iPhone" : "Pixel 8"),
      status: async () => {
        const s = state();
        return {
          connected: !!s.connected,
          account: s.connected?.username ?? null,
          device: "Pixel 8",
        };
      },
      connect: async (c: Record<string, string>) => {
        window.__deviceLog?.connected.push(c);
        save({ connected: c });
      },
      disconnect: async () => save({ connected: null }),
      sync: async () => true,
      open: async (url: string) => {
        window.__deviceLog?.opened.push(url);
      },
    };
  }, kind);
}

async function propfind(email: string, password: string) {
  const r = await fetch(`${API_URL}/dav/`, {
    method: "PROPFIND",
    headers: {
      authorization: `Basic ${Buffer.from(`${email}:${password}`).toString("base64")}`,
      depth: "0",
    },
  });
  return r.status;
}

test("an iPhone gets a profile with its own app password", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await fakeDevice(page, "apple");
  await page.goto("/calendar");

  // The Calendar page offers it once.
  const offer = page.getByTestId("device-offer");
  await expect(offer).toContainText("Add Homy calendars to this iPhone");
  await offer.getByRole("button", { name: "Add calendars" }).click();
  await expect(page.getByText("Profile opened. Install it to finish.")).toBeVisible();
  await expect(offer).toBeHidden();
  const [url] = await page.evaluate(() => window.__deviceLog?.opened ?? []);
  expect(url).toMatch(new RegExp(`^${API_URL}/api/calendar/profile/.+\\.mobileconfig$`));

  // Safari downloads it without the app's session; it works once.
  const profile = await fetch(url);
  expect(profile.status).toBe(200);
  expect(profile.headers.get("content-type")).toBe("application/x-apple-aspen-config");
  const body = await profile.text();
  expect(body).toContain("<string>com.apple.caldav.account</string>");
  expect(body).toContain(`<string>${owner.email}</string>`);
  const secret = /<key>CalDAVPassword<\/key>\s*<string>([^<]+)<\/string>/.exec(body)?.[1] ?? "";
  expect(await propfind(owner.email, secret)).toBe(207);
  expect((await fetch(url)).status).toBe(404);

  // The app password is named after the device; the offer doesn't come back.
  await page.reload();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);
  await page.getByRole("button", { name: "Sync" }).click();
  const dialog = page.getByRole("dialog", { name: "Sync with your devices" });
  await expect(dialog.getByTestId("app-password")).toHaveText(/iPhone/);
  await expect(dialog.getByRole("button", { name: "Add to this iPhone" })).toBeVisible();
});

test("an Android phone adds the Homy account, and signing out removes it", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await fakeDevice(page, "android");
  await page.goto("/calendar");

  // Dismissing the offer keeps it away; the Sync dialog still has it.
  await page.getByTestId("device-offer").getByRole("button", { name: "Not now" }).first().click();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("heading", { name: "Calendars" })).toBeVisible();
  await expect(page.getByTestId("device-offer")).toHaveCount(0);

  await page.getByRole("button", { name: "Sync" }).click();
  const dialog = page.getByRole("dialog", { name: "Sync with your devices" });
  const here = dialog.getByTestId("this-device");
  await here.getByRole("button", { name: "Add to this Pixel 8" }).click();
  await expect(here).toContainText("On this phone");
  const [config] = await page.evaluate(() => window.__deviceLog?.connected ?? []);
  expect(config.serverUrl).toBe(API_URL);
  expect(config.username).toBe(owner.email);
  expect(await propfind(owner.email, config.password)).toBe(207);
  await expect(dialog.getByTestId("app-password")).toHaveText(/Pixel 8/);

  // Removing it from the phone.
  await here.getByRole("button", { name: "Remove from this phone" }).click();
  await expect(here.getByRole("button", { name: "Add to this Pixel 8" })).toBeVisible();

  // Signing out takes the account off the phone too.
  await here.getByRole("button", { name: "Add to this Pixel 8" }).click();
  await expect(here).toContainText("On this phone");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: owner.name }).first().click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login/);
  await expect
    .poll(() =>
      page.evaluate(
        () => JSON.parse(sessionStorage.getItem("fake-calendar-device") ?? "{}").connected,
      ),
    )
    .toBeNull();
});
