import { expect, test } from "@playwright/test";
import { api, household, linkTelegram, type Member, signedIn, telegramSent } from "./helpers";

/**
 * An event at 11:00 UTC on today's date in `timeZone`: the member's digest time zone (UTC without
 * a linked chat, the chat's own once linked). Around midnight the dates differ.
 */
async function eventToday(member: Member, title: string, timeZone = "UTC") {
  const day = new Intl.DateTimeFormat("en-CA", { timeZone }).format(new Date());
  const r = await api("POST", "/api/events", member.token, {
    title,
    starts_at: `${day}T11:00:00Z`,
    tz: "Europe/Zurich",
    space: "family",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("without a linked chat, the digest explains how to get one and shows today's preview", async ({
  browser,
}) => {
  const { owner } = await household();
  await eventToday(owner, "Piano lesson");
  const page = await signedIn(browser, owner);
  await page.goto("/settings?tab=account");
  const digest = page.locator("section", { has: page.getByRole("heading", { name: "Digest" }) });
  await expect(digest.getByText(/Link a chat in Settings → Channels first/)).toBeVisible();
  await expect(digest.getByRole("combobox", { name: "Send it" })).toBeDisabled();
  await expect(digest.getByTestId("digest-preview")).toContainText("Piano lesson");
  await expect(digest.getByRole("button", { name: "Send me one now" })).toHaveCount(0);
});

test("a member links Telegram, sets a weekly digest and gets one now", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const chat = await linkTelegram(owner, ana);
  await eventToday(ana, "Dentist", "Europe/Zurich");

  const page = await signedIn(browser, ana);
  await page.goto("/settings?tab=account");
  const digest = page.locator("section", { has: page.getByRole("heading", { name: "Digest" }) });
  await digest.getByRole("combobox", { name: "Send it" }).click();
  await page.getByRole("option", { name: "Every week" }).click();
  await expect(page.getByText("Digest saved")).toBeVisible();
  await digest.getByRole("combobox", { name: "At" }).click();
  await page.getByRole("option", { name: "08:00" }).click();
  await digest.getByRole("combobox", { name: "On" }).click();
  await page.getByRole("option", { name: "Friday" }).click();

  // Saved on the server.
  await expect
    .poll(async () => (await api("GET", "/api/me/digest", ana.token)).json)
    .toMatchObject({ every: "weekly", hour: 8, weekday: 5, linked_chats: 1 });
  await page.reload();
  await expect(digest.getByRole("combobox", { name: "On" })).toHaveText("Friday");

  // The weekly preview, then the real thing in the chat.
  await expect(digest.getByTestId("digest-preview")).toContainText("Your week, Ana");
  await expect(digest.getByTestId("digest-preview")).toContainText("Dentist");
  await digest.getByRole("button", { name: "Send me one now" }).click();
  await expect(page.getByText("Sent to your chat")).toBeVisible();
  const texts = (await telegramSent(chat)).map((m) => m.text);
  const sent = texts.find((t) => t.includes("Your week"));
  expect(sent, texts.join("\n---\n")).toContain("<b>Calendar</b>");
  expect(sent).toContain("Dentist");

  // Off again.
  await digest.getByRole("combobox", { name: "Send it" }).click();
  await page.getByRole("option", { name: "Never" }).click();
  await expect(digest.getByRole("combobox", { name: "At" })).toHaveCount(0);
  expect((await api("GET", "/api/me/digest", ana.token)).json.every).toBe("off");
});

test("a member whose chat apps are off is told so", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members;
  await api("PATCH", `/api/households/current/members/${leo.id}/policy`, owner.token, {
    channels_allowed: false,
  });
  const page = await signedIn(browser, leo);
  await page.goto("/settings?tab=account");
  await expect(page.getByText(/Chat apps are turned off for you/)).toBeVisible();
  const r = await api("PUT", "/api/me/digest", leo.token, { every: "daily" });
  expect(r.status).toBe(403);
});
