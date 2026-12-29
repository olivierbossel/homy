import { API_URL } from "../playwright.config";
import { api, household, pageOption, sentMail, signedIn } from "./helpers";
import { expect, test } from "./test";

/** Tomorrow as YYYY-MM-DD in the browser's zone (late enough that invitations stay upcoming). */
function tomorrow(): string {
  const d = new Date();
  d.setDate(d.getDate() + 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** The answer link in an invitation email, whatever transfer encoding the mail uses. */
function answerLink(data: string): string {
  const texts = [data.replace(/=\r\n/g, "").replace(/=3D/gi, "=")];
  for (const block of data.match(/(?:^[A-Za-z0-9+/=]{20,}\r\n)+/gm) ?? [])
    texts.push(Buffer.from(block.replace(/\r\n/g, ""), "base64").toString("utf8"));
  for (const t of texts) {
    const m = t.match(/https?:\/\/[^\s"<>]+\/api\/calendar\/answer\/[A-Za-z0-9._~-]+/);
    if (m) return m[0];
  }
  throw new Error(`no answer link in:\n${data}`);
}

test("a member invites people, who answer in Homy or from the email", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const outside = `zoe-${Date.now()}@outside.test`;
  const day = tomorrow();

  // Nora plans a meeting with Ana and someone outside the household, with a Jitsi link.
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Planning");
  await sheet.locator('input[type="date"]').first().fill(day);
  await sheet.locator('input[type="time"][aria-label="Starts"]').fill("18:00");
  await sheet.locator('input[type="time"][aria-label="Ends"]').fill("19:00");
  // Her own calendar: Ana sees it only as a guest.
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Personal" }).click();
  const guests = sheet.getByPlaceholder("Add people by email");
  // Ana is offered by her name, with her picture, and picked with the keyboard.
  await guests.fill("ana");
  await expect(sheet.or(page).getByRole("option", { name: /^Ana Keller/ })).toBeVisible();
  await expect(page.getByRole("option").locator('[data-slot="avatar"]')).toHaveText("AK");
  await guests.press("ArrowDown");
  await guests.press("Enter");
  await guests.fill(outside);
  await sheet.getByRole("button", { name: "Invite" }).click();
  const list = sheet.getByRole("list", { name: "Guests" });
  await expect(list.getByText("Ana Keller")).toBeVisible();
  await expect(list.getByText("In Homy")).toBeVisible();
  await expect(list.getByText(outside)).toBeVisible();
  await sheet.getByRole("button", { name: "Add meeting link" }).click();
  await page.getByRole("menuitem", { name: "Jitsi Meet" }).click();
  await expect(sheet.getByRole("button", { name: "Join" })).toBeVisible();
  await expect(sheet.getByText(/meet\.jit\.si\/Homy-/)).toBeVisible();
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();

  // The outside guest gets an email invitation with the event attached.
  await expect.poll(async () => (await sentMail(outside)).length, { timeout: 20_000 }).toBe(1);
  const [mail] = await sentMail(outside);
  expect(mail.data).toContain("method=REQUEST");
  expect(mail.data).toContain("Planning");

  // Ana sees the invitation and answers from its menu, then from the event.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  const panel = anaPage.getByRole("region", { name: "Invitations" });
  await expect(panel.getByText("Planning")).toBeVisible();
  await expect(panel.getByText(/from Nora Keller/)).toBeVisible();
  await panel.getByText("Planning").click({ button: "right" });
  await anaPage.getByRole("menuitem", { name: "Maybe" }).click();
  await expect(panel).toBeHidden();
  const invited = await api("GET", `/api/events?from=${day}&to=${day}`, ana.token);
  const id = invited.json.find((o: { title: string }) => o.title === "Planning").ref_id;
  await anaPage.goto(`/calendar?open=${id}&date=${day}`);
  const anaSheet = anaPage.getByRole("dialog");
  await expect(anaSheet.getByText("Nora Keller invited you.")).toBeVisible();
  await expect(anaSheet.getByRole("button", { name: "Maybe" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(anaSheet.getByRole("button", { name: "Join" })).toBeVisible();
  await expect(anaSheet.getByRole("button", { name: "Edit" })).toHaveCount(0);
  await anaSheet.getByRole("button", { name: "Yes" }).click();
  await expect(anaSheet.getByRole("button", { name: "Yes" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  // The outside guest answers from the link in the email.
  const guestPage = await browser.newPage();
  await guestPage.goto(answerLink(mail.data).replace(/^https?:\/\/[^/]+/, API_URL));
  await expect(guestPage.getByRole("heading", { name: "Planning" })).toBeVisible();
  await guestPage.getByRole("button", { name: "No" }).click();
  await expect(guestPage.getByText("Thanks, your answer was sent.")).toBeVisible();

  // Nora sees both answers.
  await page.goto(`/calendar?open=${id}&date=${day}`);
  const own = page.getByRole("dialog").getByRole("list", { name: "Guests" });
  await expect(own.getByRole("listitem").filter({ hasText: "Ana Keller" })).toContainText("Going");
  await expect(own.getByRole("listitem").filter({ hasText: outside })).toContainText("Not going");

  // Removing the outside guest emails them a cancellation.
  await page.getByRole("dialog").getByRole("button", { name: "Edit" }).click();
  await own.getByRole("button", { name: `Remove ${outside}` }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect.poll(async () => (await sentMail(outside)).length, { timeout: 20_000 }).toBe(2);
  expect((await sentMail(outside))[1].data).toContain("method=CANCEL");
});

test("the owner chooses the meeting providers; members can't", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  // Ana's Options menu opens her own Calendar settings; the household's providers are not hers.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  await pageOption(anaPage, "Calendar settings");
  await expect(anaPage).toHaveURL(/\/settings\/calendar$/);
  await expect(anaPage.getByText(/No Zoom account connected/)).toBeVisible();
  await expect(anaPage.getByRole("switch", { name: "Jitsi Meet" })).toHaveCount(0);
  await anaPage.goto("/household/calendar");
  await expect(anaPage).toHaveURL(/\/household\/general$/);

  const page = await signedIn(browser, owner);
  await page.goto("/household/calendar");
  const settings = page.locator("section", {
    has: page.getByRole("heading", { level: 2, name: "Calendar" }),
  });
  // This server has no Google, Microsoft or Zoom keys.
  await expect(settings.getByText(/Not set up on this server yet/).first()).toBeVisible();
  await settings.getByRole("switch", { name: "Jitsi Meet" }).click();
  await expect(page.getByText("Settings saved")).toBeVisible();

  await anaPage.goto("/calendar");
  await anaPage.getByRole("button", { name: "New event" }).first().click();
  await anaPage.getByRole("dialog").getByRole("button", { name: "Add meeting link" }).click();
  await expect(anaPage.getByRole("menuitem", { name: "Jitsi Meet" })).toHaveCount(0);
  await expect(anaPage.getByRole("menuitem", { name: /Zoom/ })).toBeDisabled();
  // A link from elsewhere can still be pasted.
  await anaPage.getByRole("menuitem", { name: "Paste a link…" }).click();
  await anaPage.getByLabel("Meeting link").fill("https://example.com/room/42");
  await anaPage.getByLabel("Meeting link").press("Enter");
  await expect(anaPage.getByRole("dialog").getByRole("button", { name: "Join" })).toBeVisible();
});
