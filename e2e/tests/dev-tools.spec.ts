import { type Browser, expect, type Page, test } from "@playwright/test";
import {
  api,
  fakeOllama,
  household,
  type Member,
  png,
  signedIn,
  TELEGRAM_URL,
  useOllama,
} from "./helpers";

/** `member`'s app with the Dev button, which other tests don't see. */
async function withTools(browser: Browser, member: Member) {
  const page = await signedIn(browser, member);
  await page.context().addInitScript(() => localStorage.setItem("homy.dev-tools", "on"));
  await page.goto("/");
  return page;
}

const devButton = (page: Page) => page.getByRole("button", { name: /^Dev/ });

async function openDevice(page: Page, name: "WhatsApp" | "Telegram" | "Mail") {
  await devButton(page).click();
  await page.getByRole("menuitemcheckbox", { name }).click();
  const device = page.getByRole("region", { name: `${name} (simulated)` });
  await expect(device).toBeVisible();
  return device;
}

/** The tab the owner opens as `name`. */
async function openAs(page: Page, name: string) {
  await devButton(page).click();
  const opened = page.context().waitForEvent("page");
  await page.getByRole("menuitem", { name }).click();
  const tab = await opened;
  await expect(tab.getByRole("note")).toContainText(`Simulating ${name}`);
  return tab;
}

test("the owner opens a tab as a member, and stays the owner in their own", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller", child: true }]);
  const [ana] = members;
  await api("PATCH", "/api/me/preferences", ana.token, { language: "fr" });
  const page = await withTools(browser, owner);
  const tab = await openAs(page, "Ana Keller");

  await expect(tab.getByRole("note")).toContainText("child");
  await expect(tab).toHaveURL("/");
  await expect(tab.getByRole("link", { name: "Aujourd'hui" }).first()).toBeVisible();
  await expect(tab.getByRole("button", { name: "Ana Keller" }).first()).toBeVisible();

  // Both tabs keep who they are and their language.
  await tab.reload();
  await expect(tab.getByRole("note")).toContainText("Simulating Ana Keller");
  await expect(tab.getByRole("button", { name: "Ana Keller" }).first()).toBeVisible();
  await page.reload();
  await expect(page.getByRole("link", { name: "Today" }).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Nora Keller" }).first()).toBeVisible();
  await expect(page.getByRole("note")).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("homy.language"))).toBe("en");
});

test("a member has no Dev button", async ({ browser }) => {
  const { members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, members[0]);
  await page.context().addInitScript(() => localStorage.setItem("homy.dev-tools", "on"));
  const fakes = page.waitForResponse((r) => r.url().endsWith("/dev/status"));
  await page.goto("/");
  await fakes;
  await expect(page.getByRole("button", { name: "Ana Keller" }).first()).toBeVisible();
  await expect(devButton(page)).toHaveCount(0);
});

for (const channel of ["WhatsApp", "Telegram"] as const)
  test(`the ${channel} device: set up, link, and talk to the agent`, async ({ browser }) => {
    // The server looks for new Telegram bots every 10 s.
    test.slow();
    const ollama = await fakeOllama("Nothing is due. **Enjoy** the quiet.");
    try {
      const { owner } = await household();
      const page = await withTools(browser, owner);
      const device = await openDevice(page, channel);
      // Opening it from the menu puts the focus in the message field.
      await expect(device.getByRole("textbox")).toBeFocused();
      await device.getByRole("button", { name: `Set up ${channel}` }).click();
      await device.getByRole("button", { name: "Link this chat" }).click();
      await expect(device.getByRole("button", { name: "Link this chat" })).toHaveCount(0, {
        timeout: 20_000,
      });
      await expect(device.getByText("The agent has no AI")).toBeVisible();
      await useOllama(owner.token, ollama.url);
      await expect(device.getByText("The agent has no AI")).toHaveCount(0);

      // With the keyboard alone: write, send, close.
      const field = device.getByRole("textbox", { name: `Message on ${channel}` });
      await field.focus();
      await page.keyboard.type("Anything due?");
      await page.keyboard.press("Enter");
      await expect(device.getByText("Anything due?")).toBeVisible();
      await expect(device.getByText("Nothing is due.", { exact: false })).toBeVisible();
      // The channel's markup is drawn, not shown.
      await expect(device.getByText("Enjoy", { exact: true })).toHaveClass(/font-semibold/);
      await expect(field).toHaveValue("");

      // A message's actions.
      await device.getByText("Anything due?").click({ button: "right" });
      await page.getByRole("menuitem", { name: "Send again" }).click();
      await expect(device.getByText("Anything due?")).toHaveCount(2);

      await field.focus();
      await page.keyboard.press("Escape");
      await expect(device).toHaveCount(0);
      await expect(devButton(page)).toBeFocused();
    } finally {
      ollama.close();
    }
  });

test("a photo sent from a simulated member's chat is in their Inbox", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const page = await withTools(browser, owner);
  await (await openDevice(page, "WhatsApp")).getByRole("button", { name: "Set up" }).click();
  const tab = await openAs(page, "Ana Keller");
  const device = await openDevice(tab, "WhatsApp");
  await device.getByRole("button", { name: "Link this chat" }).click();
  await expect(device.getByRole("button", { name: "Link this chat" })).toHaveCount(0);
  await device
    .getByLabel("Files for WhatsApp")
    .setInputFiles({ name: "receipt.png", mimeType: "image/png", buffer: Buffer.from(png()) });
  await device.getByRole("button", { name: "Send" }).click();
  await expect(device.getByRole("img", { name: "receipt.png" })).toBeVisible();

  const inbox = async (m: Member) =>
    JSON.stringify((await api("GET", "/api/inbox", m.token)).json).includes("receipt.png");
  await expect.poll(() => inbox(members[0])).toBe(true);
  expect(await inbox(owner)).toBe(false);
});

test("a mail delivered from the mail device reaches the Inbox", async ({ browser }) => {
  const { owner } = await household();
  const page = await withTools(browser, owner);
  const device = await openDevice(page, "Mail");
  await device.getByRole("button", { name: "Connect fake mailbox" }).click();
  await expect(device.getByRole("button", { name: "Connect fake mailbox" })).toHaveCount(0);
  await device.getByRole("tab", { name: "Deliver a mail" }).click();
  await device.getByLabel("Subject").fill("Votre facture");
  await device.getByLabel("Text").fill("Votre facture est en annexe.");
  await device.getByLabel("Attachments").setInputFiles({
    name: "facture-88.png",
    mimeType: "image/png",
    buffer: Buffer.from(png()),
  });
  await device.getByRole("button", { name: "Deliver" }).click();
  await expect(page.getByText("Delivered: Homy is reading it")).toBeVisible();
  await expect
    .poll(async () => JSON.stringify((await api("GET", "/api/inbox", owner.token)).json), {
      timeout: 20_000,
    })
    .toContain("facture-88.png");
});

test("the dev API refuses other websites and people outside the household", async () => {
  const { owner } = await household();
  const other = await household();
  const me = (await api("GET", "/api/me", owner.token)).json;
  const ask = (user: string, headers: Record<string, string> = {}) =>
    fetch(`${TELEGRAM_URL}/dev/sessions`, {
      method: "POST",
      headers: { "content-type": "application/json", ...headers },
      body: JSON.stringify({ household: me.current_household_id, user }),
    });
  expect((await ask(owner.id)).status).toBe(200);
  expect((await ask(owner.id, { origin: "https://evil.example" })).status).toBe(403);
  expect((await ask(other.owner.id)).status).toBe(404);
});

test("two members side by side: one sees what the other added", async ({ browser }) => {
  // Three copies of the app load.
  test.slow();
  const { owner } = await household([{ name: "Ana Keller" }]);
  const page = await withTools(browser, owner);
  await devButton(page).click();
  const opened = page.context().waitForEvent("page");
  await page.getByRole("menuitem", { name: "Side by side" }).click();
  const both = await opened;
  // Wide enough for each side to have the desktop layout.
  await both.setViewportSize({ width: 2200, height: 900 });
  const nora = both.frameLocator('iframe[title="Nora Keller"]');
  const ana = both.frameLocator('iframe[title="Ana Keller"]');
  await expect(nora.getByRole("note")).toContainText("Simulating Nora Keller");
  await expect(ana.getByRole("note")).toContainText("Simulating Ana Keller");

  await nora.getByRole("link", { name: "Shopping" }).first().click();
  await nora.getByRole("textbox", { name: "Add" }).fill("Oat milk");
  await nora.getByRole("button", { name: "Add", exact: true }).click();
  await expect(nora.locator('button[aria-pressed][aria-label="Oat milk"]')).toBeVisible();
  await ana.getByRole("link", { name: "Shopping" }).first().click();
  await expect(ana.locator('button[aria-pressed][aria-label="Oat milk"]')).toBeVisible();

  // One less, and it stays so.
  await both.getByRole("button", { name: "Nora Keller" }).first().click();
  await expect(both.locator("iframe")).toHaveCount(1);
  await both.reload();
  await expect(both.locator("iframe")).toHaveCount(1);
  await expect(ana.getByRole("note")).toContainText("Simulating Ana Keller");
});

test("run now and a WhatsApp outage", async ({ browser }) => {
  const { owner } = await household();
  const page = await withTools(browser, owner);
  const device = await openDevice(page, "WhatsApp");
  await device.getByRole("button", { name: "Set up WhatsApp" }).click();
  await device.getByRole("button", { name: "Link this chat" }).click();
  await expect(device.getByRole("button", { name: "Link this chat" })).toHaveCount(0);
  const messages = device.getByRole("list", { name: "Messages" }).getByRole("listitem");
  await expect(messages).toHaveCount(2);

  const choose = async (menu: string, item: string) => {
    await devButton(page).click();
    await page.getByRole("menuitem", { name: menu }).press("ArrowRight");
    await page
      .getByRole(/is |refuse/.test(item) ? "menuitemcheckbox" : "menuitem", { name: item })
      .click();
  };
  // Nothing to tell yet: Homy's own words are shown.
  await choose("Run now", "Send my digest");
  await expect(page.getByText("nothing to tell you right now")).toBeVisible();
  const event = await api("POST", "/api/events", owner.token, {
    title: "Piano recital",
    starts_at: new Date().toISOString(),
    reminders: [],
  });
  expect(event.status, JSON.stringify(event.json)).toBe(201);
  await choose("Run now", "Send my digest");
  await expect(messages).toHaveCount(3);
  await expect(messages.last()).toContainText("Piano recital");

  await choose("Outages", "WhatsApp is down");
  await expect(page.getByRole("button", { name: /1 simulated outages/ })).toBeVisible();
  await device.getByRole("textbox", { name: "Message on WhatsApp" }).fill("Hello?");
  await device.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("WhatsApp is down (simulated)").first()).toBeVisible();
  await expect(messages).toHaveCount(3);

  await choose("Outages", "WhatsApp is down");
  await device.getByRole("button", { name: "Send" }).click();
  await expect(messages).toHaveCount(5);
});

test("Telegram down: no answer until it is back", async ({ browser }) => {
  test.slow();
  const { owner } = await household();
  const me = (await api("GET", "/api/me", owner.token)).json;
  const who = { household: me.current_household_id, user: owner.id };
  const dev = async (path: string, body: object) =>
    expect(
      (
        await fetch(`${TELEGRAM_URL}/dev/${path}`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ ...who, ...body }),
        })
      ).status,
    ).toBe(200);
  await api("PUT", "/api/channels/telegram", owner.token, {
    token: `7000000003:E2E-${who.household}`,
  });
  await dev("failures", { kind: "telegram", on: true });
  const page = await withTools(browser, owner);
  await expect(page.getByRole("button", { name: /1 simulated outages/ })).toBeVisible();
  const device = await openDevice(page, "Telegram");
  await device.getByRole("textbox", { name: "Message on Telegram" }).fill("Hello?");
  await page.keyboard.press("Enter");
  const messages = device.getByRole("list", { name: "Messages" }).getByRole("listitem");
  await expect(messages).toHaveCount(1);
  await page.waitForTimeout(3000);
  await expect(messages).toHaveCount(1);
  await dev("failures", { kind: "telegram", on: false });
  // Homy looks for new bots every 10 s, and waits longer after each failure.
  await expect(messages).toHaveCount(2, { timeout: 45_000 });
});
