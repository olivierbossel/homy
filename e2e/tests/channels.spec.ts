import { expect, test } from "@playwright/test";
import { api, household, type Member, signedIn } from "./helpers";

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
