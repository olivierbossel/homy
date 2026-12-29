import { api, deliverMail, household, IMAP_PORT, mailWithPdf, signedIn } from "./helpers";
import { expect, type Locator, type Page, test } from "./test";

const address = () =>
  `me-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@mail.test`;

/**
 * An address is added the only way there is: Settings → Connected accounts → "Other server",
 * filled for the e2e fake IMAP server, mail only.
 */
async function connectMail(page: Page, email: string, password: string): Promise<Locator> {
  await page.getByRole("button", { name: "Connect an account" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /^Other server/ }).click();
  for (const name of [/^Calendars/, /^Contacts/]) {
    const box = dialog.getByRole("checkbox", { name });
    if ((await box.count()) > 0 && (await box.isChecked())) await box.click();
  }
  await expect(dialog.getByRole("checkbox", { name: /^Mail/ })).toBeChecked();
  await dialog.getByLabel("Email address or login").fill(email);
  await dialog.getByLabel("Password", { exact: true }).fill(password);
  await dialog.getByLabel("IMAP server").fill("127.0.0.1");
  await dialog.getByLabel("Port").fill(String(IMAP_PORT));
  return dialog;
}

test("Settings → Email is gone: its link opens Connected accounts", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/settings/email");
  await expect(page).toHaveURL(/\/settings\/connections$/);
  await expect(page.getByRole("link", { name: "Email", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Add an address" })).toHaveCount(0);
});

test("a member connects an address and bills from a sender reach their inbox", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const email = address();
  const page = await signedIn(browser, ana);
  await page.goto("/settings/connections");

  const dialog = await connectMail(page, email, "app-pass");
  await expect(dialog.getByRole("checkbox", { name: /^Bills/ })).toBeChecked();
  // Invitations are picked up too, unless the member says no.
  const invitations = dialog.getByRole("checkbox", { name: /^Invitations/ });
  await expect(invitations).toBeChecked();
  await invitations.uncheck();
  await dialog.getByLabel("From (words, comma-separated)").fill("assura");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();
  const row = page.getByTestId("connection");
  const mail = row.getByTestId("mailbox");
  await expect(mail).toContainText(email);
  await expect(mail).toContainText("Bills · from assura");

  await deliverMail(
    email,
    mailWithPdf("Assura <factures@assura.ch>", "Votre facture", "facture-assura.pdf"),
  );
  await deliverMail(email, mailWithPdf("Migros <news@migros.ch>", "Promo", "promo.pdf"));
  await row.getByRole("button", { name: "Check now" }).click();
  await mail.getByRole("button", { name: "Picked up" }).click();
  await expect(mail.getByTestId("mailbox-message")).toContainText("Votre facture", {
    timeout: 20_000,
  });
  await expect(mail.getByTestId("mailbox-message")).toHaveCount(1);
  await expect(mail.getByTestId("mailbox-message")).toContainText("1 file to the inbox");

  await page.goto("/inbox");
  await expect(page.getByRole("button", { name: /^facture-assura\.pdf/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /promo\.pdf/ })).toHaveCount(0);

  // The owner sees none of it.
  const mine = await api("GET", "/api/mailboxes", ana.token);
  const id = mine.json.mailboxes[0].id;
  expect((await api("GET", `/api/mailboxes/${id}/messages`, owner.token)).status).toBe(404);
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/settings/connections");
  await expect(ownerPage.getByText("No account connected yet.")).toBeVisible();
  await expect(ownerPage.getByText(email)).toHaveCount(0);

  // What it picks up, from the row's menu: documents too, from anyone.
  await page.goto("/settings/connections");
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "What to pick up" }).click();
  const edit = page.getByRole("dialog");
  await edit.getByRole("checkbox", { name: /^Documents/ }).check();
  await edit.getByRole("button", { name: "Save" }).click();
  await expect(edit).toBeHidden();
  await expect(mail).toContainText("Documents · any sender");

  // Pause, then resume.
  await mail.getByRole("button", { name: "Pause" }).click();
  await expect(mail).toContainText("Paused");
  await mail.getByRole("button", { name: "Resume" }).click();
  await expect(mail).not.toContainText("Paused");
});

test("a child can only pick up documents; Money is off for them", async ({ browser }) => {
  const { members } = await household([{ name: "Leo Keller", child: true }]);
  const page = await signedIn(browser, members[0]);
  await page.goto("/settings/connections");
  const dialog = await connectMail(page, address(), "app-pass");
  await expect(dialog.getByRole("checkbox", { name: /^Documents/ })).toBeVisible();
  await expect(dialog.getByRole("checkbox", { name: /^Bills/ })).toHaveCount(0);
});

test("@mobile an address is connected on a phone", async ({ browser }) => {
  const { owner } = await household();
  const email = address();
  const page = await signedIn(browser, owner);
  await page.goto("/settings/connections");
  const dialog = await connectMail(page, email, "app-pass");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByTestId("mailbox")).toContainText(email);
});

test("a member picks the mail folder an address reads", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/settings/connections");
  const dialog = await connectMail(page, address(), "app-pass");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  const row = page.getByTestId("connection");
  await expect(row).toBeVisible();

  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "What to pick up" }).click();
  const edit = page.getByRole("dialog").filter({ has: page.getByRole("button", { name: "Save" }) });
  await edit.getByRole("button", { name: "Browse…" }).click();
  const picker = page.getByRole("dialog", { name: "Choose a folder" });
  const choice = picker.getByTestId("folder-choice");
  await expect(choice).toHaveText("INBOX");
  // Maison only holds folders: it opens, but can't be chosen.
  await picker.getByRole("button", { name: "Open Maison" }).click();
  await expect(choice).toHaveText("Pick a folder");
  await picker.getByRole("button", { name: "Reçus" }).click();
  await picker.getByRole("button", { name: "Choose this folder" }).click();
  await expect(edit.getByLabel("Folder", { exact: true })).toHaveValue("Maison/Reçus");
  await edit.getByRole("button", { name: "Save" }).click();
  await expect(edit).toBeHidden();
  const saved = await api("GET", "/api/mailboxes", owner.token);
  expect(saved.json.mailboxes[0].folder).toBe("Maison/Reçus");
});
