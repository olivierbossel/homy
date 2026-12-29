import { deliverMail, household, IMAP_PORT, mailWith, signedIn, textPdf } from "./helpers";
import { expect, type Page, test } from "./test";

const address = () =>
  `bank-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}@mail.test`;

const CAMT = `<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
<Acct><Id><IBAN>CH9300762011623852957</IBAN></Id><Ccy>CHF</Ccy></Acct>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">2500.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-10</Dt></Dt></Bal>
<Ntry><Amt Ccy="CHF">80.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><BookgDt><Dt>2026-12-09</Dt></BookgDt><AcctSvcrRef>R1</AcctSvcrRef></Ntry>
</Stmt></BkToCstmrStmt></Document>`;

const BANK = "PostFinance <notifications@postfinance.ch>";

/** Connect the bank's address in Settings → Connected accounts, picking up its statements. */
async function connectBank(page: Page, email: string) {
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
  await dialog.getByLabel("IMAP server").fill("127.0.0.1");
  await dialog.getByLabel("Port").fill(String(IMAP_PORT));
  await dialog.getByRole("checkbox", { name: /^Bills/ }).uncheck();
  await dialog.getByRole("checkbox", { name: /^Bank statements/ }).check();
  // Every kind of mail that is picked up has its own words.
  await dialog
    .getByRole("group", { name: "Bank statements", exact: true })
    .getByLabel("From (words, comma-separated)")
    .fill("postfinance");
  await dialog.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByText(`${email} is connected`)).toBeVisible();
  const row = page.getByTestId("connection");
  const mail = row.getByTestId("mailbox");
  await expect(mail).toContainText("Bank statements · from postfinance");
  return { row, mail };
}

test("bank statements by email add the account and set its balance", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ana = members[0];
  const email = address();
  const page = await signedIn(browser, ana);
  const { row, mail } = await connectBank(page, email);

  // A camt.053 from the bank: a new account, private to Ana, with the bank's balance.
  await deliverMail(
    email,
    mailWith(BANK, "Kontoauszug", [
      { name: "statement.xml", mime: "application/xml", content: CAMT },
    ]),
  );
  await row.getByRole("button", { name: "Check now" }).click();
  await mail.getByRole("button", { name: "Picked up" }).click();
  const statement = mail.getByTestId("mailbox-statement");
  await expect(statement).toContainText("PostFinance ···2957", { timeout: 20_000 });
  await expect(statement).toContainText("2,500.00");
  await expect(statement).toContainText("1 movement");
  await expect(statement).toContainText("new account");

  await page.goto("/money/accounts");
  const card = page.getByRole("button", { name: /^PostFinance ···2957 Mine/ });
  await expect(card).toBeVisible();
  await expect(card).toContainText("2,500.00");

  // A PDF statement later: the balance the bank states replaces it.
  await deliverMail(
    email,
    mailWith(BANK, "Kontoauszug Dezember", [
      {
        name: "auszug.pdf",
        mime: "application/pdf",
        content: textPdf([
          "PostFinance AG",
          "IBAN CH93 0076 2011 6238 5295 7",
          "Neuer Saldo per 22.12.2026 CHF 1'954.90",
        ]),
      },
    ]),
  );
  await page.goto("/settings/connections");
  await row.getByRole("button", { name: "Check now" }).click();
  await mail.getByRole("button", { name: "Picked up" }).click();
  await expect(statement.first()).toContainText("1,954.90", { timeout: 20_000 });
  await page.goto("/money/accounts");
  await expect(card).toContainText("1,954.90");

  // The owner doesn't see Ana's private account.
  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/money/accounts");
  await expect(ownerPage.getByText("PostFinance ···2957")).toHaveCount(0);
});
