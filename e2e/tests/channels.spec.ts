import { createHmac } from "node:crypto";
import { expect, test } from "@playwright/test";
import { API_URL, api, household, type Member, signedIn, TELEGRAM_URL } from "./helpers";

/** The household's WhatsApp number (no call to Meta is made when saving it). */
async function connectWhatsapp(owner: Member) {
  const r = await api("PUT", "/api/channels/whatsapp", owner.token, {
    phone_number_id: "1098765432",
    access_token: "e2e-access-token",
    app_secret: "e2e-app-secret",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
}

test("a member gets a one-time code to link their WhatsApp", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await connectWhatsapp(owner);

  const page = await signedIn(browser, members[0]);
  await page.goto("/settings/messaging");
  const whatsapp = page.locator("section", {
    has: page.getByRole("heading", { name: "WhatsApp" }),
  });
  const telegram = page.locator("section", {
    has: page.getByRole("heading", { name: "Telegram" }),
  });
  // Messaging holds my own chats only: nothing to disconnect or set up there.
  await expect(whatsapp.getByRole("button", { name: "Disconnect" })).toHaveCount(0);
  await expect(telegram.getByText(/^Not connected yet/)).toBeVisible();
  await expect(telegram.getByLabel("Bot token")).toHaveCount(0);

  await whatsapp.getByRole("button", { name: "Link my WhatsApp" }).click();
  const code = whatsapp.getByText(/^\d{6}$/);
  await expect(code).toBeVisible();
  const value = (await code.textContent())?.trim();
  await expect(
    whatsapp.getByText(`Send “link ${value}” to the household's WhatsApp number.`, {
      exact: false,
    }),
  ).toBeVisible();
  await expect(whatsapp.getByText(/^Waiting for your message/)).toBeVisible();

  // A new code replaces the old one.
  await whatsapp.getByRole("button", { name: "Link my WhatsApp" }).click();
  await expect(whatsapp.getByText(/^\d{6}$/)).toHaveCount(1);
});

test("the owner sets up a channel; a member is asked to wait for an admin", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/household/channels");
  await expect(ownerPage.getByLabel("Bot token")).toBeVisible();
  // The spare phone comes first; Meta's Business API is the second tab.
  await expect(ownerPage.getByRole("tab", { name: "With a spare phone" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await ownerPage.getByRole("tab", { name: "Business API" }).click();
  await expect(ownerPage.getByLabel("Phone number ID")).toBeVisible();
  // The owner's own Messaging page points to the setup.
  await ownerPage.goto("/settings/messaging");
  await expect(
    ownerPage.getByRole("link", { name: /Set it up in Household settings/ }),
  ).toHaveCount(2);

  const page = await signedIn(browser, members[0]);
  await page.goto("/settings/messaging");
  await expect(page.getByText(/^Not connected yet/)).toHaveCount(2);
  await expect(page.getByRole("button", { name: /^Link my/ })).toHaveCount(0);
  // Setting up the household's channels is not theirs.
  await page.goto("/household/channels");
  await expect(page).toHaveURL(/\/household\/general$/);
});

test("a member whose channels are turned off is told so and cannot get a code", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await connectWhatsapp(owner);
  const off = await api("PATCH", `/api/households/current/members/${ana.id}/policy`, owner.token, {
    channels_allowed: false,
  });
  expect(off.status, JSON.stringify(off.json)).toBe(200);

  const page = await signedIn(browser, ana);
  await page.goto("/settings/messaging");
  const whatsapp = page.locator("section", {
    has: page.getByRole("heading", { name: "WhatsApp" }),
  });
  // The page says so up front, with no link button.
  await expect(whatsapp.getByText(/Chat channels are turned off for you/)).toBeVisible();
  await expect(whatsapp.getByRole("button", { name: "Link my WhatsApp" })).toHaveCount(0);
  // The server refuses a code anyway.
  const code = await api("POST", "/api/channels/link-codes", ana.token, { channel: "whatsapp" });
  expect(code.status).toBe(403);

  // Turned back on, the same member gets a code.
  await api("PATCH", `/api/households/current/members/${ana.id}/policy`, owner.token, {
    channels_allowed: true,
  });
  await page.reload();
  await whatsapp.getByRole("button", { name: "Link my WhatsApp" }).click();
  await expect(whatsapp.getByText(/^\d{6}$/)).toBeVisible();
});

const BRIDGE_SECRET = "e2e-bridge-secret-0123456789";

/** A message from a WhatsApp chat, as the bridge forwards it (signed). */
async function fromBridge(householdId: string, body: object, secret = BRIDGE_SECRET) {
  const raw = JSON.stringify(body);
  const sig = `sha256=${createHmac("sha256", secret).update(raw).digest("hex")}`;
  const r = await fetch(`${API_URL}/api/channels/whatsapp/${householdId}/bridge`, {
    method: "POST",
    headers: { "content-type": "application/json", "x-homy-signature": sig },
    body: raw,
  });
  return r.status;
}

async function bridgeSent(householdId: string): Promise<{ to: string; text: string }[]> {
  const all = await (await fetch(`${TELEGRAM_URL}/e2e/bridge/sent`)).json();
  return all.filter((m: { household: string }) => m.household === householdId);
}

test("the owner connects Telegram step by step and links their own chat", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/channels");
  const telegram = page.locator("section", {
    has: page.getByRole("heading", { name: "Telegram" }),
  });
  await expect(telegram.getByRole("heading", { name: "Create a bot in Telegram" })).toBeVisible();
  await expect(telegram.getByRole("link", { name: "Open @BotFather" })).toHaveAttribute(
    "href",
    "https://t.me/BotFather",
  );
  // Help for the common mistakes, on demand.
  await telegram.getByRole("button", { name: "Something's wrong?" }).click();
  await expect(telegram.getByText(/Send \/token to BotFather/)).toBeVisible();

  // A wrong token is refused by Telegram.
  await telegram.getByLabel("Bot token").fill("123456:bad-token-xxxxxxxxxxxxxxxx");
  await telegram.getByRole("button", { name: "Connect" }).click();
  await expect(page.locator("[data-sonner-toast]")).toBeVisible();
  await expect(telegram.getByText(/^Connected as/)).toHaveCount(0);

  const token = `${Date.now()}:E2E${Math.random().toString(36).slice(2).padEnd(24, "x")}`;
  await telegram.getByLabel("Bot token").fill(token);
  await telegram.getByRole("button", { name: "Connect" }).click();
  await expect(telegram.getByText("Connected as @homy_e2e_bot")).toBeVisible();

  // Last step: link my own chat. Computers get a QR code that opens the bot with the code.
  await telegram.getByRole("button", { name: "Link my Telegram" }).click();
  const code = (await telegram.getByText(/^\d{6}$/).textContent())?.trim();
  const qr = telegram.getByRole("img", { name: /QR code that opens the chat/ });
  await expect(qr).toHaveAttribute("data-qr", `https://t.me/homy_e2e_bot?start=${code}`);
  await expect(telegram.getByRole("link", { name: "Open in Telegram" })).toHaveAttribute(
    "href",
    `https://t.me/homy_e2e_bot?start=${code}`,
  );

  const chatId = 700000 + Math.floor(Math.random() * 99999);
  await fetch(`${TELEGRAM_URL}/e2e/updates`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      token,
      update: {
        update_id: 1,
        message: {
          message_id: 1,
          chat: { id: chatId, type: "private" },
          from: { id: chatId, first_name: "Nora" },
          text: `/start ${code}`,
        },
      },
    }),
  });
  // The bot starts polling within ~10 s.
  await expect(telegram.getByText(/^Then try/)).toBeVisible({ timeout: 30_000 });
  await expect(telegram.getByText("Nora")).toBeVisible();
});

test("the owner links a spare phone for WhatsApp and a member links their chat to it", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const hid = (await api("GET", "/api/me", owner.token)).json.current_household_id as string;

  const page = await signedIn(browser, owner);
  await page.goto("/household/channels");
  const whatsapp = page.locator("section", {
    has: page.getByRole("heading", { name: "WhatsApp" }),
  });
  await expect(whatsapp.getByText(/Never use your own number/)).toBeVisible();

  // A pairing code for a phone number…
  await whatsapp.getByRole("button", { name: "Link with a phone number instead" }).click();
  await whatsapp.getByLabel("Spare phone's number").fill("+41 79 000 11 22");
  await whatsapp.getByRole("button", { name: "Get a code" }).click();
  await expect(whatsapp.getByText("E2EC-0DE1")).toBeVisible();
  // …or the QR code, scanned from the spare phone.
  await whatsapp.getByRole("button", { name: "Scan a QR code instead" }).click();
  await expect(
    whatsapp.getByRole("img", { name: "QR code to scan from WhatsApp" }),
  ).toHaveAttribute("data-qr", "2@e2e-qr-code");
  await expect(whatsapp.getByText("Waiting for the phone…")).toBeVisible();
  await fetch(`${TELEGRAM_URL}/e2e/bridge/link`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ household: hid }),
  });
  await expect(whatsapp.getByText("Connected · +41790001122")).toBeVisible();
  await expect(whatsapp.getByRole("button", { name: "Link my WhatsApp" })).toBeVisible();

  // Ana links her own chat: the link opens WhatsApp with the message typed in.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/settings/messaging");
  await expect(anaPage.getByText("Your chat is private")).toBeVisible();
  const mine = anaPage.locator("section", {
    has: anaPage.getByRole("heading", { name: "WhatsApp" }),
  });
  await mine.getByRole("button", { name: "Link my WhatsApp" }).click();
  const code = (await mine.getByText(/^\d{6}$/).textContent())?.trim();
  await expect(
    mine.getByText(`Send “link ${code}” to +41790001122`, { exact: false }),
  ).toBeVisible();
  await expect(mine.getByRole("link", { name: "Open in WhatsApp" })).toHaveAttribute(
    "href",
    `https://wa.me/41790001122?text=link%20${code}`,
  );

  // A forged message is refused; hers links the chat, and the bridge sends the confirmation.
  const from = `4178${Math.floor(1000000 + Math.random() * 8999999)}`;
  const link = { from, name: "Ana", text: `link ${code}` };
  expect(await fromBridge(hid, link, "forged")).toBe(401);
  expect(await fromBridge(hid, link)).toBe(200);
  await expect(mine.getByText(/^Then try/)).toBeVisible();
  await expect(mine.getByText("Ana", { exact: true })).toBeVisible();
  await expect
    .poll(async () => (await bridgeSent(hid)).map((m) => `${m.to}: ${m.text}`))
    .toContainEqual(expect.stringMatching(new RegExp(`^${from}: Done: this chat is linked`)));
  // The link acts as Ana only: the owner has no linked chat.
  expect((await api("GET", "/api/channels/links", owner.token)).json).toHaveLength(0);

  // The invite box tells the admin how new members link their chat.
  await page.goto("/household/members");
  await page.getByRole("button", { name: "Invite" }).click();
  await expect(page.getByText(/Settings → Messaging and tap Link/)).toBeVisible();
});
