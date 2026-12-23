import { expect, type Page, test } from "@playwright/test";
import { api, household, IMAP_PORT, SMTP_PORT, sentMail, signedIn } from "./helpers";

const address = () =>
  `me-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@mail.test`;

/** Open the assistant panel: the dock button on phones, the ⌘K palette on desktop. */
async function openAssistant(page: Page, mobile: boolean) {
  if (mobile) {
    await page.getByRole("button", { name: "Ask Homy", exact: true }).click();
  } else {
    await page.getByRole("button", { name: "Ask Homy anything…" }).click();
    await page.getByRole("dialog").getByRole("combobox").fill("hello");
    await page.getByRole("option", { name: "Ask Homy “hello”" }).click();
  }
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet).toBeVisible();
  return sheet;
}

/** What the member's agent (MCP) asks: a message to send, which waits for the member. */
async function prepare(token: string, to: string, subject: string, body: string) {
  const r = await api("POST", "/mcp", token, {
    jsonrpc: "2.0",
    id: 1,
    method: "tools/call",
    params: { name: "mail_send", arguments: { to: [to], subject, body } },
  });
  expect(r.status).toBe(200);
  expect(r.json.result.isError, JSON.stringify(r.json)).toBe(false);
  expect(JSON.parse(r.json.result.content[0].text).status).toBe("waiting_for_confirmation");
}

test("a member sends or cancels the mail their assistant prepared @mobile", async ({
  browser,
}, info) => {
  // Two members signed in, and an account connected through the UI.
  test.slow();
  const mobile = info.project.name === "mobile";
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const email = address();
  const page = await signedIn(browser, ana);

  // Connect an account whose mail the assistant may send, with its outgoing server.
  await page.goto("/settings/connections");
  await page.getByRole("button", { name: "Connect an account" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /^Other server/ }).click();
  for (const name of [/^Calendars/, /^Contacts/]) {
    const box = dialog.getByRole("checkbox", { name });
    if ((await box.count()) > 0 && (await box.isChecked())) await box.click();
  }
  await dialog.getByLabel("Email address or login").fill(email);
  await dialog.getByLabel("Password", { exact: true }).fill("app-pass");
  await dialog.getByRole("radio", { name: /^Read, draft and send/ }).check();
  await dialog.getByLabel("IMAP server").fill("127.0.0.1");
  await dialog.getByLabel("Port", { exact: true }).fill(String(IMAP_PORT));
  await dialog.getByLabel("SMTP server (to send)").fill("127.0.0.1");
  await dialog.getByLabel("SMTP port").fill(String(SMTP_PORT));
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();

  const tok = await api("POST", "/api/tokens", ana.token, { name: "agent" });
  const agent = tok.json.secret as string;
  const anna = address();
  await prepare(agent, anna, "Samedi", "Samedi me va très bien.");

  // The message waits in the assistant panel; nothing left yet.
  const sheet = await openAssistant(page, mobile);
  const card = sheet.getByTestId("pending-mail");
  await expect(card).toHaveCount(1);
  await expect(card).toContainText(`From ${email}`);
  await expect(card).toContainText(`To ${anna}`);
  await expect(card).toContainText("Samedi me va très bien.");
  expect(await sentMail(anna)).toHaveLength(0);

  await card.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.getByText("Message sent")).toBeVisible();
  await expect(card).toHaveCount(0);
  await expect.poll(async () => (await sentMail(anna)).length).toBe(1);
  const [mail] = await sentMail(anna);
  expect(mail.data).toContain("Subject: Samedi");
  expect(mail.data).toContain(`From: ${email}`);

  // Another one, cancelled from its menu: it never leaves.
  const ben = address();
  await prepare(agent, ben, "Dimanche", "Pas dimanche.");
  await page.keyboard.press("Escape");
  await openAssistant(page, mobile);
  await expect(card).toHaveCount(1);
  if (mobile) {
    await card.getByRole("button", { name: "Message actions" }).click();
    await page.getByRole("menuitem", { name: "Don't send" }).click();
  } else {
    await card.click({ button: "right" });
    await page.getByRole("menuitem", { name: "Don't send" }).click();
  }
  await expect(page.getByText("Message not sent")).toBeVisible();
  await expect(card).toHaveCount(0);
  expect(await sentMail(ben)).toHaveLength(0);

  // The owner sees none of Ana's messages, and can't send them.
  await prepare(agent, ben, "Encore", "Toujours pas.");
  const outbox = await api("GET", "/api/mail/outbox", ana.token);
  const id = outbox.json[0].id as string;
  const r = await api("POST", `/api/mail/outbox/${id}/send`, owner.token);
  expect(r.status).toBe(404);
  const nora = await signedIn(browser, owner);
  await nora.goto("/");
  const noraSheet = await openAssistant(nora, mobile);
  await expect(noraSheet.getByRole("textbox")).toBeVisible();
  await expect(noraSheet.getByTestId("pending-mail")).toHaveCount(0);
});
