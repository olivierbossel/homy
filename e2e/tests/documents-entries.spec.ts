import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn, upload, useOllama } from "./helpers";

const open: { close: () => void }[] = [];
test.afterEach(() => {
  for (const server of open.splice(0)) server.close();
});

const empty = {
  tags: [],
  summary: "",
  text: "",
  people: [],
  folder: "",
  category: "",
  money: { payee: "", amount: 0, currency: "", due_date: "", reference: "", iban: "" },
  recurring: {
    name: "",
    amount: 0,
    currency: "",
    interval: "",
    start_date: "",
    notice_days: 0,
    end_date: "",
  },
  appointment: { title: "", date: "", time: "", location: "" },
};

/** How the fake AI reads each file, by its name. */
const readings: Record<string, object> = {
  "ticket.txt": {
    ...empty,
    kind: "receipt",
    title: "Migros Lausanne",
    issuer: "Migros",
    date: "2026-12-02",
    confidence: 0.8,
    category: "Groceries",
    money: { ...empty.money, payee: "Migros", amount: 54.2, currency: "CHF" },
  },
  "facture.txt": {
    ...empty,
    kind: "invoice",
    title: "Swisscom – décembre 2026",
    issuer: "Swisscom",
    date: "2026-12-01",
    confidence: 0.8,
    money: {
      ...empty.money,
      payee: "Swisscom",
      amount: 84.5,
      currency: "CHF",
      due_date: "2026-12-31",
    },
  },
  "contrat.txt": {
    ...empty,
    kind: "insurance",
    title: "Assurance ménage",
    issuer: "Vaudoise",
    date: "2026-12-10",
    confidence: 0.8,
    recurring: {
      ...empty.recurring,
      name: "Vaudoise ménage",
      amount: 32.5,
      currency: "CHF",
      interval: "month",
      start_date: "2027-01-01",
    },
  },
  "polices.txt": {
    ...empty,
    kind: "insurance",
    title: "Vos polices Vaudoise",
    issuer: "Vaudoise",
    date: "2026-12-10",
    confidence: 0.8,
    recurrings: [
      {
        ...empty.recurring,
        name: "Vaudoise ménage",
        amount: 312,
        currency: "CHF",
        interval: "year",
      },
      { ...empty.recurring, name: "Vaudoise RC", amount: 128, currency: "CHF", interval: "year" },
    ],
  },
  "rdv.txt": {
    ...empty,
    kind: "medical",
    title: "Rendez-vous dentiste",
    issuer: "Cabinet Rossi",
    date: "2026-12-20",
    confidence: 0.8,
    appointment: {
      title: "Dentiste – Dr Rossi",
      date: "2027-01-12",
      time: "14:30",
      location: "Rue du Marché 4",
    },
  },
};

/** An Ollama that reads files as `readings` says, from the file name in the request. */
async function fakeAi() {
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => {
      body += c;
    });
    req.on("end", () => {
      res.setHeader("content-type", "application/json");
      if (req.url === "/api/embed") {
        res.end(JSON.stringify({ embeddings: [[0.1, 0.2, 0.3]] }));
        return;
      }
      const name = Object.keys(readings).find((n) => body.includes(`File name: ${n}`));
      const content = JSON.stringify(name ? readings[name] : { ...empty, kind: "other" });
      res.end(JSON.stringify({ message: { content }, done_reason: "stop" }));
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  open.push(server);
  return `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
}

async function read(token: string, name: string) {
  const r = await upload(
    "/api/documents",
    token,
    { name, type: "text/plain", bytes: `${name}: a page with enough text to be read by Homy.` },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const id = r.json.id as string;
  await expect
    .poll(async () => (await api("GET", `/api/documents/${id}`, token)).json.status, {
      timeout: 15_000,
    })
    .toBe("indexed");
  return id;
}

async function openDocument(page: Page, title: RegExp) {
  await page.goto("/documents");
  await page.getByRole("button", { name: title }).first().click();
  return page.getByRole("dialog");
}

test("documents become a bill, an expense and an appointment", async ({ browser }) => {
  const { owner } = await household([]);
  await useOllama(owner.token, await fakeAi());
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "Compte courant",
    kind: "checking",
    opening_balance_minor: 0,
  });
  const tx = await api("POST", "/api/transactions", owner.token, {
    account_id: acc.json.id,
    booked_on: "2026-12-03",
    amount_minor: -5420,
    description: "MIGROS LAUSANNE",
  });
  expect(tx.status, JSON.stringify(tx.json)).toBe(201);
  const ticket = await read(owner.token, "ticket.txt");
  const facture = await read(owner.token, "facture.txt");
  await read(owner.token, "rdv.txt");
  const page = await signedIn(browser, owner);

  // The receipt goes with the bank transaction it matches.
  let sheet = await openDocument(page, /^Migros Lausanne/);
  const expense = sheet.getByRole("form", { name: "Expense" });
  await expect(expense.getByText(/Matches Migros Lausanne, .*54\.20/)).toBeVisible();
  await expense.getByRole("button", { name: "Attach to this transaction" }).click();
  await expect(page.getByText("Receipt attached to the transaction")).toBeVisible();
  await expect(sheet.getByRole("link", { name: "Open Migros Lausanne" })).toBeVisible();
  const src = await api("GET", `/api/documents/sources/expense/${tx.json.id}`, owner.token);
  expect(src.json.id).toBe(ticket);

  // The invoice becomes a bill, with the amount the member corrected.
  sheet = await openDocument(page, /^Swisscom/);
  const bill = sheet.getByRole("form", { name: "Bill to pay" });
  await expect(bill.getByLabel("Payee")).toHaveValue("Swisscom");
  await bill.getByLabel("Amount (CHF)").fill("90.00");
  await bill.getByLabel("Amount (CHF)").blur();
  await bill.getByRole("button", { name: "Add the bill" }).click();
  await expect(page.getByText("Bill added")).toBeVisible();
  const invoices = (await api("GET", "/api/invoices", owner.token)).json;
  const made = (invoices.items ?? invoices).find(
    (i: { document_id: string }) => i.document_id === facture,
  );
  expect(made).toMatchObject({ payee: "Swisscom", amount_minor: 9000, due_date: "2026-12-31" });

  // The letter's appointment goes to the calendar, which links back to the letter.
  sheet = await openDocument(page, /^Rendez-vous dentiste/);
  const event = sheet.getByRole("form", { name: "Appointment" });
  await expect(event.getByLabel("Time")).toHaveValue("14:30");
  await event.getByRole("button", { name: "Add to the calendar" }).click();
  await expect(page.getByText("Added to the calendar")).toBeVisible();
  await sheet.getByRole("link", { name: "Open Dentiste – Dr Rossi" }).click();
  await expect(page).toHaveURL(/\/calendar/);
  const source = page.getByRole("link", { name: /Source document.*Rendez-vous dentiste/ });
  await expect(source).toBeVisible();
  await source.click();
  await expect(page.getByRole("dialog", { name: "Rendez-vous dentiste" })).toBeVisible();
});

/** Adds the document's suggested entry for `target`, as its sheet would. */
async function add(token: string, id: string, target: string) {
  const entries = (await api("GET", `/api/documents/${id}/entries`, token)).json;
  const entry = entries.suggestions.find((e: { target: string }) => e.target === target);
  expect(entry, JSON.stringify(entries)).toBeTruthy();
  const r = await api("POST", `/api/documents/${id}/entries`, token, entry);
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
}

test("Money's sheets open the document an entry came from", async ({ browser }) => {
  const { owner } = await household([]);
  await useOllama(owner.token, await fakeAi());
  const acc = await api("POST", "/api/accounts", owner.token, {
    name: "Compte courant",
    kind: "checking",
    opening_balance_minor: 0,
  });
  await api("POST", "/api/transactions", owner.token, {
    account_id: acc.json.id,
    booked_on: "2026-12-03",
    amount_minor: -5420,
    description: "MIGROS LAUSANNE",
  });
  await add(owner.token, await read(owner.token, "ticket.txt"), "expense");
  await add(owner.token, await read(owner.token, "contrat.txt"), "subscription");
  await add(owner.token, await read(owner.token, "facture.txt"), "bill");
  const page = await signedIn(browser, owner);

  await page.goto("/money/accounts");
  await page.getByRole("button", { name: /^Migros Lausanne/ }).click();
  await page.getByRole("link", { name: /Source document.*Migros Lausanne/ }).click();
  await expect(page.getByRole("dialog", { name: "Migros Lausanne" })).toBeVisible();

  await page.goto("/money/recurring");
  await page.getByRole("button", { name: /Vaudoise ménage/ }).click();
  await page.getByRole("link", { name: /Source document.*Assurance ménage/ }).click();
  await expect(page.getByRole("dialog", { name: "Assurance ménage" })).toBeVisible();

  await page.goto("/money/bills");
  await page
    .getByRole("button", { name: /Swisscom/ })
    .first()
    .click();
  await page.getByRole("link", { name: "Open document" }).click();
  await expect(page.getByRole("dialog", { name: /^Swisscom/ })).toBeVisible();
});

test("a letter about two policies suggests both, and each is added on its own", async ({
  browser,
}) => {
  const { owner } = await household([]);
  await useOllama(owner.token, await fakeAi());
  await read(owner.token, "polices.txt");
  const page = await signedIn(browser, owner);

  const sheet = await openDocument(page, /^Vos polices Vaudoise/);
  const policies = sheet.getByRole("form", { name: "Subscription" });
  await expect(policies).toHaveCount(2);
  await expect(policies.nth(0).getByLabel("Name")).toHaveValue("Vaudoise ménage");
  await expect(policies.nth(1).getByLabel("Name")).toHaveValue("Vaudoise RC");

  await policies.nth(1).getByRole("button", { name: "Add the subscription" }).click();
  await expect(page.getByText("Subscription added")).toBeVisible();
  await expect(sheet.getByRole("link", { name: "Open Vaudoise RC" })).toBeVisible();
  await expect(policies).toHaveCount(1);
  await expect(policies.getByLabel("Name")).toHaveValue("Vaudoise ménage");

  await policies.getByRole("button", { name: "Not needed" }).click();
  await expect(policies).toHaveCount(0);
  await expect(sheet.getByRole("link", { name: "Open Vaudoise RC" })).toBeVisible();
});

test("a member says no to a suggestion; only admins choose what is made on its own", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  await useOllama(owner.token, await fakeAi());
  await read(owner.token, "facture.txt");

  const anaPage = await signedIn(browser, ana);
  const sheet = await openDocument(anaPage, /^Swisscom/);
  await sheet
    .getByRole("form", { name: "Bill to pay" })
    .getByRole("button", { name: "Not needed" })
    .click();
  await expect(sheet.getByRole("form", { name: "Bill to pay" })).toHaveCount(0);

  await anaPage.goto("/documents?open=settings");
  const anaSettings = anaPage.getByRole("dialog", { name: "Documents settings" });
  await expect(
    anaSettings.getByRole("combobox", { name: "Create them on their own" }),
  ).toBeDisabled();

  const page = await signedIn(browser, owner);
  await page.goto("/documents?open=settings");
  const settings = page.getByRole("dialog", { name: "Documents settings" });
  await settings.getByRole("combobox", { name: "Create them on their own" }).click();
  await page.getByRole("option", { name: "When the AI is sure" }).click();
  await expect(page.getByText("Documents settings saved")).toBeVisible();
  await settings.getByRole("switch", { name: "Bills from invoices" }).click();
  await expect
    .poll(async () => (await api("GET", "/api/documents/settings", owner.token)).json.entries)
    .toMatchObject({ auto: "confident", bills: false });
});
