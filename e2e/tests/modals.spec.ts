import type { Locator, Page } from "@playwright/test";
import { api, household, type Member, signedIn, textPdf, upload } from "./helpers";
import { expect, test } from "./test";

const modal = (page: Page) => page.locator("[data-slot=dialog-content][data-state=open]");

/** Where an element is once it has stopped moving. */
async function settled(el: Locator) {
  await expect(el).toBeVisible();
  await el.evaluate((e) => Promise.allSettled(e.getAnimations().map((a) => a.finished)));
  const box = await el.boundingBox();
  if (!box) throw new Error("not on the page");
  return box;
}

/** One of each: the pages that open it by its address. */
async function items(owner: Member) {
  const contact = await api("POST", "/api/contacts", owner.token, { name: "Garage Moser" });
  const event = await api("POST", "/api/events", owner.token, {
    title: "Dentist",
    starts_at: new Date(Date.now() + 3_600_000).toISOString(),
    ends_at: new Date(Date.now() + 7_200_000).toISOString(),
    all_day: false,
    tz: "UTC",
  });
  const invoice = await api("POST", "/api/invoices", owner.token, {
    payee: "Swisscom",
    amount_minor: 8900,
    currency: "CHF",
  });
  const doc = await upload("/api/documents", owner.token, {
    name: "lease.pdf",
    type: "application/pdf",
    bytes: textPdf(["Lease"]),
  });
  for (const r of [contact, event, invoice, doc])
    expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return [
    `/contacts?open=${contact.json.id}`,
    `/calendar?open=${event.json.id}`,
    `/money/bills?open=${invoice.json.id}`,
    `/documents?open=${doc.json.id}`,
  ];
}

test("an item opens over the content, centred on it", async ({ browser }) => {
  const { owner } = await household();
  const urls = await items(owner);
  const page = await signedIn(browser, owner);
  for (const width of [1280, 1024]) {
    await page.setViewportSize({ width, height: 800 });
    for (const url of urls) {
      await test.step(`${url} at ${width}`, async () => {
        await page.goto(url);
        const box = await settled(modal(page));
        const main = await settled(page.locator("main"));
        const off = box.x + box.width / 2 - (main.x + main.width / 2);
        expect(Math.abs(off)).toBeLessThanOrEqual(2);
        expect(box.x).toBeGreaterThanOrEqual(main.x - 1);
        await page.keyboard.press("Escape");
        await expect(modal(page)).toHaveCount(0);
      });
    }
  }
});

test("on a phone, an item is a sheet that floats at the bottom @mobile", async ({ browser }) => {
  const { owner } = await household();
  const urls = await items(owner);
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  for (const url of urls) {
    await test.step(url, async () => {
      await page.goto(url);
      const box = await settled(modal(page));
      expect(box.x).toBeCloseTo(12, 0);
      expect(390 - box.x - box.width).toBeCloseTo(12, 0);
      expect(844 - box.y - box.height).toBeCloseTo(12, 0);
      expect(box.y).toBeGreaterThanOrEqual(11.5);
    });
  }
});

test("a long form scrolls between its title and its buttons, and keeps its place", async ({
  browser,
}) => {
  const { owner } = await household();
  await api("POST", "/api/contacts", owner.token, { name: "Garage Moser" });
  const page = await signedIn(browser, owner, { viewport: { width: 1280, height: 640 } });
  await page.goto("/contacts");
  // With the keyboard alone.
  const row = page.getByRole("button", { name: /Garage Moser/ }).first();
  await row.focus();
  await page.keyboard.press("Enter");
  const reading = await settled(modal(page));
  await modal(page).getByRole("button", { name: "Edit" }).press("Enter");
  const save = modal(page).getByRole("button", { name: "Save" });
  await expect(save).toBeVisible();
  const editing = await settled(modal(page));
  expect(editing.y).toBeCloseTo(reading.y, 0);

  const body = modal(page).locator("[data-slot=dialog-body]");
  await body.evaluate((el) => el.scrollTo(0, el.scrollHeight));
  expect(await body.evaluate((el) => el.scrollTop)).toBeGreaterThan(100);
  await expect(modal(page).getByRole("heading", { name: "Garage Moser" })).toBeInViewport();
  await expect(save).toBeInViewport();

  await modal(page).getByLabel("Notes").fill("Closed on Mondays");
  await save.press("Enter");
  await expect(modal(page).getByRole("button", { name: "Edit" })).toBeVisible();
  await expect(modal(page).getByText("Closed on Mondays")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(modal(page)).toHaveCount(0);
  await expect(row).toBeFocused();
});

test("on a phone, nothing of a modal runs off its side, in French @mobile", async ({ browser }) => {
  const { owner } = await household([{ name: "Ana Keller" }]);
  const account = await api("POST", "/api/accounts", owner.token, {
    name: "Compte courant",
    kind: "checking",
  });
  expect(account.status).toBe(201);
  const page = await signedIn(browser, owner, {
    language: "fr",
    viewport: { width: 390, height: 844 },
  });
  const body = modal(page).locator("[data-slot=dialog-body]");
  const wider = () => body.evaluate((el) => el.scrollWidth - el.clientWidth);
  await page.goto("/money/accounts");
  await page.getByText("Compte courant").first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Modifier" }).click();
  await settled(modal(page));
  expect(await wider()).toBeLessThanOrEqual(0);
  const kind = await settled(modal(page).getByLabel("Type"));
  const bank = await settled(modal(page).getByLabel("Banque"));
  expect(kind.x + kind.width).toBeLessThanOrEqual(bank.x);

  await page.goto("/household/members");
  await page
    .getByRole("button", { name: /^Gérer/ })
    .first()
    .click();
  await expect(modal(page).getByRole("button", { name: "Adulte" })).toBeVisible();
  await settled(modal(page));
  expect(await wider()).toBeLessThanOrEqual(0);
});

test("on a phone, a modal stands above the on-screen keyboard @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/contacts?open=new");
  await settled(modal(page));
  // The browser tells of its keyboard by a smaller visual viewport.
  await page.evaluate(() => {
    const view = window.visualViewport as VisualViewport;
    Object.defineProperty(view, "height", { configurable: true, value: 544 });
    view.dispatchEvent(new Event("resize"));
  });
  await expect
    .poll(async () => {
      const box = await settled(modal(page));
      return [box.y >= 11.5, Math.round(box.y + box.height)];
    })
    .toEqual([true, 532]);
  await expect(modal(page).getByRole("button", { name: "Add contact" })).toBeInViewport();
});
