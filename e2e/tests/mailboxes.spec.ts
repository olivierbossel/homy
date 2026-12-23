import { expect, type Page, test } from "@playwright/test";
import { api, deliverMail, household, IMAP_PORT, mailWithPdf, signedIn } from "./helpers";

const address = () =>
  `me-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@mail.test`;

/** Fill the "Add an address" dialog for the e2e fake IMAP server. */
async function addAddress(page: Page, email: string, password: string) {
  await page.getByRole("button", { name: "Add an address" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Email address").fill(email);
  await dialog.getByLabel("Password").fill(password);
  // An unknown domain shows the server settings.
  await dialog.getByLabel("IMAP server").fill("127.0.0.1");
  await dialog.getByLabel("Port").fill(String(IMAP_PORT));
  return dialog;
}

test("a member connects an address and bills from a sender reach their inbox", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const email = address();
  const page = await signedIn(browser, ana);
  await page.goto("/settings?tab=email");
  await expect(page.getByText(/^No address yet/)).toBeVisible();

  // A wrong password is refused and nothing is saved.
  let dialog = await addAddress(page, email, "wrong");
  await dialog.getByRole("button", { name: "Connect" }).click();
  await expect(page.getByText(/refused the login/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("mailbox")).toHaveCount(0);

  dialog = await addAddress(page, email, "app-pass");
  await expect(dialog.getByLabel("Bills")).toBeChecked();
  await dialog.getByLabel("From (words, comma-separated)").fill("assura");
  await dialog.getByRole("button", { name: "Connect" }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();
  const row = page.getByTestId("mailbox");
  await expect(row).toContainText(email);
  await expect(row).toContainText("Bills · from assura");

  await deliverMail(
    email,
    mailWithPdf("Assura <factures@assura.ch>", "Votre facture", "facture-assura.pdf"),
  );
  await deliverMail(email, mailWithPdf("Migros <news@migros.ch>", "Promo", "promo.pdf"));
  await row.getByRole("button", { name: "Check now" }).click();
  await row.getByRole("button", { name: "Picked up" }).click();
  await expect(row.getByTestId("mailbox-message")).toContainText("Votre facture", {
    timeout: 20_000,
  });
  await expect(row.getByTestId("mailbox-message")).toHaveCount(1);
  await expect(row.getByTestId("mailbox-message")).toContainText("1 file to the inbox");

  await page.goto("/inbox");
  await expect(page.getByRole("button", { name: /facture-assura\.pdf/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /promo\.pdf/ })).toHaveCount(0);

  // The owner sees none of it.
  const mine = await api("GET", "/api/mailboxes", ana.token);
  const id = mine.json.mailboxes[0].id;
  expect((await api("GET", `/api/mailboxes/${id}/messages`, owner.token)).status).toBe(404);
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/settings?tab=email");
  await expect(ownerPage.getByText(/^No address yet/)).toBeVisible();
  await expect(ownerPage.getByText(email)).toHaveCount(0);

  // Pause, then remove.
  await page.goto("/settings?tab=email");
  await row.getByRole("button", { name: "Pause" }).click();
  await expect(row).toContainText("Paused");
  await expect(row.getByRole("button", { name: "Check now" })).toHaveCount(0);
  page.once("dialog", (d) => d.accept());
  await row.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByTestId("mailbox")).toHaveCount(0);
});

test("a child can only pick up documents; Invoices is off for them", async ({ browser }) => {
  const { members } = await household([{ name: "Leo Keller", child: true }]);
  const page = await signedIn(browser, members[0]);
  await page.goto("/settings?tab=email");
  await page.getByRole("button", { name: "Add an address" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Documents")).toBeVisible();
  await expect(dialog.getByLabel("Bills")).toHaveCount(0);
});

test("@mobile settings → email works on a phone", async ({ browser }) => {
  const { owner } = await household();
  const email = address();
  const page = await signedIn(browser, owner);
  await page.goto("/settings?tab=email");
  const dialog = await addAddress(page, email, "app-pass");
  await dialog.getByRole("button", { name: "Connect" }).click();
  await expect(page.getByTestId("mailbox")).toContainText(email);
});
