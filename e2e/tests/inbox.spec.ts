import type { Page } from "@playwright/test";
import {
  api,
  deliverMail,
  fakeOllama,
  household,
  IMAP_PORT,
  pageOption,
  signedIn,
  textPdf,
  upload,
  useOllama,
} from "./helpers";
import { expect, test } from "./test";

/** A small valid one-page PDF with a line of text. */
function pdf(text = "Lease agreement") {
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    "",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  const stream = `BT /F1 18 Tf 20 100 Td (${text}) Tj ET`;
  objects[3] = `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`;
  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  objects.forEach((body, i) => {
    offsets.push(out.length);
    out += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) out += `${String(o).padStart(10, "0")} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}

/** The inbox page's own Upload picker (not the dock's camera input). */
const inboxPicker = 'input[type=file][accept="image/*,application/pdf,text/plain"]';

/** The row of a document or an invitation. */
const row = (page: Page, name: string) => page.getByRole("listitem").filter({ hasText: name });

/** Long enough to be read as text; a shorter page is taken for a scan. */
const LEASE = "Lease agreement for the flat at Rue du Lac 4, from 1 December";

/** What a fake AI reads in every file. */
const lease = {
  kind: "contract",
  title: "Flat lease",
  issuer: "Régie du Lac",
  date: "2026-12-01",
  tags: ["home"],
  summary: "The lease of the flat.",
  text: "",
  confidence: 0.92,
  people: [],
  folder: "",
  money: { payee: "", amount: 0, currency: "", due_date: "", reference: "", iban: "" },
};

const send = async (token: string, name: string, text = LEASE) => {
  const file = { name, type: "application/pdf", bytes: pdf(text) };
  expect((await upload("/api/inbox", token, file)).status).toBe(201);
};

test("an uploaded PDF is previewed, corrected and accepted", async ({ browser }) => {
  const { owner } = await household();
  await upload(
    "/api/documents",
    owner.token,
    { name: "flat.txt", type: "text/plain", bytes: "The flat." },
    { tags: "logement" },
  );
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await expect(page.getByText("Inbox zero")).toBeVisible();
  await page.locator(inboxPicker).setInputFiles({
    name: "lease.pdf",
    mimeType: "application/pdf",
    buffer: pdf(),
  });
  await expect(page.getByText(/1 file sent/)).toBeVisible();

  // Without AI, and too short for the simple rules: nothing is known of it.
  await expect(row(page, "lease.pdf")).toContainText("Not recognized");
  await expect(page.getByText("1 waiting")).toBeVisible();
  // Nothing is open until it is clicked.
  const panel = page.getByRole("complementary", { name: "Preview" });
  await expect(panel).toHaveCount(0);
  await page.getByRole("button", { name: /^lease\.pdf/ }).click();
  await expect(panel.getByText("Homy couldn't tell what this is.", { exact: false })).toBeVisible();
  await panel.getByRole("button", { name: "Close the preview" }).click();
  await expect(panel).toHaveCount(0);

  await page.getByRole("button", { name: "Edit: lease.pdf" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Title").fill("Flat lease");
  await form.getByLabel("Type").click();
  await page.getByRole("option", { name: "Contract" }).click();
  // The tags of the other documents are proposed.
  await form.getByRole("combobox", { name: "Tags" }).fill("log");
  await page.getByRole("option", { name: /^#logement/ }).click();
  // Kept for later, the changes show in the list.
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toHaveCount(0);
  await expect(row(page, "Flat lease")).toContainText("Contract");

  await page.getByRole("button", { name: "Accept: Flat lease" }).click();
  await expect(page.getByText("Added to Documents")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();
  const docs = await api("GET", "/api/documents?q=Flat%20lease", owner.token);
  expect(docs.json.items[0]).toMatchObject({
    title: "Flat lease",
    kind: "contract",
    tags: ["logement"],
  });
});

test("rejecting asks first, then deletes the file", async ({ browser }) => {
  const { owner } = await household();
  await send(owner.token, "flyer.pdf", "Pizza 2 for 1");
  await send(owner.token, "coupon.pdf", "Pizza 3 for 1");
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await page.getByRole("button", { name: "Reject: flyer.pdf" }).click();
  const ask = page.getByRole("dialog", { name: "Reject “flyer.pdf”?" });
  await expect(ask).toContainText("deleted for good");
  await ask.getByRole("button", { name: "Cancel" }).click();
  await expect(row(page, "flyer.pdf")).toBeVisible();

  await page.getByRole("button", { name: "Reject: flyer.pdf" }).click();
  await ask.getByRole("button", { name: "Reject" }).click();
  await expect(page.getByText("Rejected and deleted")).toBeVisible();
  await expect(row(page, "flyer.pdf")).toHaveCount(0);

  // From the window of the document too.
  await page.getByRole("button", { name: "Edit: coupon.pdf" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Reject" }).click();
  await page
    .getByRole("dialog", { name: "Reject “coupon.pdf”?" })
    .getByRole("button", { name: "Reject" })
    .click();
  await expect(page.getByText("Inbox zero")).toBeVisible();
  const all = await api("GET", "/api/inbox?status=all", owner.token);
  expect(all.json.items).toEqual([]);
  expect((await api("GET", "/api/documents", owner.token)).json.total).toBe(0);
});

test("documents above the member's confidence are accepted without them", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const ai = await fakeOllama(JSON.stringify(lease));
  try {
    await useOllama(owner.token, ai.url);
    const page = await signedIn(browser, owner);
    await page.goto("/inbox");
    // Nothing is accepted by itself until the member says so.
    await send(owner.token, "one.pdf");
    await page.reload();
    await expect(row(page, "Flat lease").getByTestId("confidence")).toContainText("92% sure");
    // Pointing at it says why; the preview says it in words, without a pointer.
    await row(page, "Flat lease").getByTestId("confidence").hover();
    await expect(page.getByRole("tooltip")).toContainText("Homy is 92% sure of what it read");
    await expect(page.getByRole("tooltip")).toContainText("Nothing is missing.");
    await page.getByRole("button", { name: /^Flat lease/ }).focus();
    await page.keyboard.press("Enter");
    const panel = page.getByRole("complementary", { name: "Preview" });
    await expect(panel.getByText("Nothing is missing.", { exact: false })).toBeVisible();
    await panel.getByRole("button", { name: "Close the preview" }).click();
    // It has its own Options, there until it has slid away.
    await expect(panel).toBeHidden();

    await pageOption(page, "Accept automatically…");
    const settings = page.getByRole("dialog");
    const auto = settings.getByRole("switch", { name: "Accept without asking me" });
    await expect(auto).not.toBeChecked();
    await auto.click();
    const from = settings.getByRole("slider", { name: "From this confidence" });
    await expect(from).toHaveAttribute("aria-valuenow", "90");
    // With the keyboard, higher than what Homy is sure of, then back.
    await from.press("ArrowRight");
    await expect
      .poll(async () => (await api("GET", "/api/inbox/settings", owner.token)).json.accept_from)
      .toBe(95);
    await from.press("ArrowLeft");
    await expect
      .poll(async () => (await api("GET", "/api/inbox/settings", owner.token)).json.accept_from)
      .toBe(90);
    await page.keyboard.press("Escape");

    await send(owner.token, "two.pdf");
    // Ana's own Inbox keeps everything: the threshold is each member's.
    await send(members[0].token, "ana.pdf");
    await page.reload();
    const accepted = page.getByRole("button", { name: "Accepted by Homy: 1" });
    await accepted.click();
    await page.getByRole("link", { name: /^Flat lease/ }).click();
    await expect(page).toHaveURL(/\/documents/);
    await expect(page.getByRole("dialog")).toContainText("Flat lease");
    const hers = await api("GET", "/api/inbox/feed", members[0].token);
    await expect
      .poll(async () => (await api("GET", "/api/inbox", members[0].token)).json.counts.review)
      .toBe(1);
    expect(hers.json.accepted).toEqual([]);
  } finally {
    ai.close();
  }
});

test("a member's inbox is their own", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await send(owner.token, "owner-bill.pdf");
  const page = await signedIn(browser, members[0]);
  await page.goto("/inbox");
  await expect(page.getByText("Inbox zero")).toBeVisible();
  await expect(page.getByText("owner-bill.pdf")).toHaveCount(0);
});

test("an invitation is answered in the Inbox, with the keyboard", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const invite = async (title: string, day: string) => {
    const r = await api("POST", "/api/events", owner.token, {
      title,
      starts_at: `2099-01-${day}T18:00:00Z`,
      location: "Pully",
      guests: [{ email: ana.email }],
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
    return r.json.id as string;
  };
  const dinner = await invite("Dinner", "05");
  const concert = await invite("Concert", "06");
  await send(ana.token, "letter.pdf");
  const page = await signedIn(browser, ana);
  await page.goto("/inbox");

  // Only one kind at a time, when asked.
  await page.getByRole("combobox", { name: "Show" }).click();
  await page.getByRole("option", { name: "Invitations" }).click();
  await expect(row(page, "letter.pdf")).toHaveCount(0);
  await page.getByRole("button", { name: /^Dinner/ }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("complementary", { name: "Preview" })).toContainText("Pully");
  await page.getByRole("listitem").getByRole("button", { name: "Accept: Dinner" }).focus();
  await page.keyboard.press("Enter");
  await expect(row(page, "Dinner")).toHaveCount(0);
  // The keyboard goes on from the next one.
  await expect(page.getByRole("button", { name: /^Concert/ })).toBeFocused();

  await page.getByRole("button", { name: "Decline: Concert" }).focus();
  await page.keyboard.press("Enter");
  const ask = page.getByRole("dialog", { name: "Decline “Concert”?" });
  await ask.getByRole("button", { name: "Decline" }).focus();
  await page.keyboard.press("Enter");
  await expect(row(page, "Concert")).toHaveCount(0);
  await expect(row(page, "letter.pdf")).toBeVisible();

  const said = async (id: string) =>
    (await api("GET", `/api/events/${id}`, owner.token)).json.guests.find(
      (g: { email: string }) => g.email === ana.email,
    ).partstat;
  expect(await said(dinner)).toBe("accepted");
  expect(await said(concert)).toBe("declined");
});

test("review in the drawer on a phone, and accept @mobile", async ({ browser }) => {
  const { owner } = await household();
  await send(owner.token, "warranty.pdf", "Warranty");
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/inbox");
  // The answers are on the row, at its right, large enough for a finger.
  const reject = row(page, "warranty.pdf").getByRole("button", { name: "Reject: warranty.pdf" });
  const box = await reject.boundingBox();
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(390);
  await page.getByRole("button", { name: /^warranty\.pdf/ }).click();
  const drawer = page.getByRole("dialog", { name: "warranty.pdf" });
  await expect(
    drawer.getByText("Homy couldn't tell what this is.", { exact: false }),
  ).toBeVisible();
  await drawer.getByRole("button", { name: "Edit: warranty.pdf" }).click();
  const form = page.getByRole("dialog", { name: "Edit before accepting" });
  await form.getByLabel("Title").fill("Fridge warranty");
  await form.getByLabel("Type").click();
  await page.getByRole("option", { name: "Warranty" }).click();
  await form.getByRole("button", { name: "Accept" }).click();
  await expect(page.getByText("Added to Documents")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();
  const scroll = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(scroll).toBeLessThanOrEqual(390);
});

test("without AI, simple rules suggest what a bill says and the member accepts it", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await page.locator(inboxPicker).setInputFiles({
    name: "bill.pdf",
    mimeType: "application/pdf",
    buffer: textPdf([
      "Electricite Romande SA",
      "Rue du Lac 4",
      "Lausanne, le 3 mars 2026",
      "Facture n 1187",
      "Total a payer CHF 1'243.15",
      "Payable jusqu'au 02.04.2026",
    ]),
  });
  const bill = page.getByRole("listitem").filter({ hasText: "Invoice" });
  await expect(bill).toContainText(/1.243\.15/);
  await bill.getByRole("button", { name: /^Edit/ }).click();
  const form = page.getByRole("dialog");
  await expect(form.getByLabel("Amount")).toHaveValue("1243.15");
  await expect(form.getByLabel("Goes to")).toHaveText("Bills to pay");
  // Without its amount it can't be a bill to pay.
  await form.getByLabel("Amount").fill("");
  await expect(form.getByLabel("Goes to")).toHaveText("Documents");
  await form.getByLabel("Amount").fill("1243.15");
  await form.getByLabel("Pay to").fill("Romande");
  // With the keyboard, the member accepts it.
  await form.getByLabel("Title").fill("Electricity");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Added to your bills")).toBeVisible();
  const bills = await api("GET", "/api/invoices", owner.token);
  expect(JSON.stringify(bills.json)).toContain('"amount_minor":124315');
});

test("a chore to approve and a payment to follow wait with the rest", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo Keller", child: true }]);
  const chore = await api("POST", "/api/chores", owner.token, {
    title: "Feed the cat",
    reward_minor: 200,
  });
  await api("POST", `/api/chores/${chore.json.id}/done`, members[0].token);
  const day = (months: number) => {
    const d = new Date();
    d.setMonth(d.getMonth() - months, 10);
    return d.toISOString().slice(0, 10);
  };
  for (const payee of ["Swisscom", "Fitness Pully"])
    for (const months of [1, 2, 3])
      await api("POST", "/api/invoices", owner.token, {
        payee,
        amount_minor: 8450,
        issue_date: day(months),
      });
  const page = await signedIn(browser, owner);
  await page.goto("/inbox");

  // With the keyboard: open the chore, then approve it.
  await row(page, "Feed the cat")
    .getByRole("button", { name: /^Feed the cat/ })
    .press("Enter");
  const preview = page.getByRole("complementary", { name: "Preview" });
  await expect(preview.getByText("Léo Keller")).toBeVisible();
  await preview.getByRole("button", { name: "Approve: Feed the cat" }).press("Enter");
  await expect(page.getByText("Approved", { exact: true })).toBeVisible();
  await expect(row(page, "Feed the cat")).toHaveCount(0);

  await row(page, "Swisscom").getByRole("button", { name: "Add: Swisscom" }).click();
  await expect(row(page, "Swisscom")).toHaveCount(0);
  await row(page, "Fitness Pully").getByRole("button", { name: "Ignore: Fitness Pully" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Ignore" }).click();
  await expect(page.getByText("Inbox zero")).toBeVisible();
  const subs = await api("GET", "/api/subscriptions", owner.token);
  expect(subs.json.map((s: { name: string }) => s.name)).toEqual(["Swisscom"]);
});

/** A mail of Ana's with an invitation to a lunch in three days, or its cancellation. */
function lunch(to: string, method: "REQUEST" | "CANCEL", sequence: number) {
  const at = (hours: number) =>
    `${new Date(Date.now() + hours * 3_600_000).toISOString().replace(/[-:]/g, "").slice(0, 15)}Z`;
  return [
    "From: Ana Keller <ana@mail.test>",
    `To: ${to}`,
    "Subject: Lunch",
    `Message-ID: <${method}-${sequence}-${to}>`,
    `Date: ${new Date().toUTCString()}`,
    "MIME-Version: 1.0",
    'Content-Type: multipart/alternative; boundary="b"',
    "",
    "--b",
    "Content-Type: text/plain",
    "",
    "Lunch?",
    "--b",
    `Content-Type: text/calendar; charset=utf-8; method=${method}`,
    "",
    "BEGIN:VCALENDAR",
    "VERSION:2.0",
    `METHOD:${method}`,
    "BEGIN:VEVENT",
    `UID:lunch-${to}`,
    `SEQUENCE:${sequence}`,
    `DTSTAMP:${at(0)}`,
    `DTSTART:${at(72)}`,
    `DTEND:${at(73)}`,
    "SUMMARY:Lunch by the lake",
    "ORGANIZER;CN=Ana Keller:mailto:ana@mail.test",
    `ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:${to}`,
    "END:VEVENT",
    "END:VCALENDAR",
    "--b--",
    "",
  ].join("\r\n");
}

test("an invitation by email is answered in the Inbox, then cancelled", async ({ browser }) => {
  const { owner } = await household();
  const address = `lunch-${Date.now().toString(36)}@mail.test`;
  const connected = await api("POST", "/api/connections", owner.token, {
    provider: "other",
    account: address,
    password: "app-pass",
    services: ["mail"],
    servers: { imap: { host: "127.0.0.1", port: IMAP_PORT, tls: false } },
    mail: { lookback_days: 0, monitors: [{ kind: "invitations" }] },
  });
  expect(connected.status).toBe(201);
  const check = () => api("POST", `/api/connections/${connected.json.id}/check`, owner.token);
  const connection = async () => {
    const all = await api("GET", "/api/mailboxes", owner.token);
    return all.json.mailboxes[0].last_checked_at;
  };
  // The first check decides where "new mail" starts.
  await expect.poll(connection).toBeTruthy();

  await deliverMail(address, lunch(address, "REQUEST", 0));
  await check();
  const waits = async () => {
    const feed = await api("GET", "/api/inbox/feed", owner.token);
    return feed.json.entries.length;
  };
  await expect.poll(waits).toBe(1);

  const page = await signedIn(browser, owner);
  await page.goto("/inbox");
  await row(page, "Lunch by the lake").getByRole("button").first().click();
  const panel = page.getByRole("complementary", { name: "Preview" });
  await expect(panel).toContainText("Ana Keller");
  // Without a server to send with, the member knows it before they answer.
  await expect(panel).toContainText("Homy can't tell the organizer.");
  await panel.getByRole("button", { name: "Accept" }).click();
  await expect(page.getByText("You're going")).toBeVisible();
  await expect(row(page, "Lunch by the lake")).toHaveCount(0);

  await deliverMail(address, lunch(address, "CANCEL", 1));
  await check();
  await expect.poll(waits).toBe(1);
  await page.reload();
  const cancelled = row(page, "Lunch by the lake");
  await expect(cancelled).toContainText("Cancelled by the organizer");
  await cancelled.getByRole("button", { name: "Remove from calendar" }).click();
  await expect(page.getByText("Removed from your calendar")).toBeVisible();
  await expect(cancelled).toHaveCount(0);
});

test("what is shared with me, and a space I am added to, are told", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Max Keller" }]);
  const [ana] = members;
  const list = await api("POST", "/api/shopping/lists", owner.token, {
    name: "Party",
    space: "mine",
  });
  await api("POST", "/api/spaces", owner.token, {
    name: "Book club",
    members: [{ user_id: ana.id, role: "edit" }],
  });
  const us = await api("POST", "/api/spaces/for", owner.token, { members: [ana.id] });
  const shared = await api("POST", "/api/spaces/share", owner.token, {
    kind: "shopping_list",
    id: list.json.id,
    space: us.json.id,
  });
  expect(shared.status, JSON.stringify(shared.json)).toBe(200);

  const page = await signedIn(browser, ana);
  await page.goto("/inbox");
  await expect(row(page, "Party").getByText(/^Shared by Nora/)).toBeVisible();
  await row(page, "Party").getByRole("button", { name: "Got it: Party" }).click();
  await expect(row(page, "Party")).toHaveCount(0);

  await row(page, "Book club")
    .getByRole("button", { name: /^Book club/ })
    .click();
  const preview = page.getByRole("complementary", { name: "Preview" });
  await preview.getByRole("button", { name: "Leave: Book club" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Leave" }).click();
  await expect(page.getByText("You left the space")).toBeVisible();
  await expect(page.getByText("Inbox zero")).toBeVisible();
});

test("a task given to me opens from the Inbox, and is read then", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const list = await api("POST", "/api/todo/lists", owner.token, {
    name: "House",
    space: "family",
  });
  const given = await api("POST", `/api/todo/lists/${list.json.id}/tasks`, owner.token, {
    tasks: [{ title: "Order the cake", assignee_id: ana.id }],
  });
  expect(given.status, JSON.stringify(given.json)).toBeLessThan(300);

  const page = await signedIn(browser, ana);
  await page.goto("/inbox");
  await expect(row(page, "Order the cake").getByText(/gave you this task/)).toBeVisible();
  await page.getByRole("button", { name: "Open: Order the cake" }).click();
  await expect(page).toHaveURL(/\/todo/);
  await expect(page.getByRole("dialog")).toContainText("Order the cake");
  await page.goto("/inbox");
  await expect(page.getByText("Inbox zero")).toBeVisible();
});
