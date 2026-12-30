// Retakes the website's screenshots from the demo household (dev/demo), light and dark, at 2x:
//   HOMY_DEV_DATASET=demo pnpm dev:seed      the server, with the invented Baker family (port 8887)
//   VITE_HOMY_SERVER=http://127.0.0.1:8887 VITE_HOMY_DEV_TOOLS=off pnpm --filter @homy/app dev --port 7520
//   pnpm --filter @homy/site screenshots [name…]
// The Inbox and assistant shots show real answers: choose a language model on this server for the
// assistant and for reading bills first, in Household settings → AI.
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { bill } from "./bill.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const { chromium } = createRequire(join(here, "../../../e2e/package.json"))("@playwright/test");
const API = process.env.HOMY_DEMO_API ?? "http://127.0.0.1:8887";
const APP = process.env.HOMY_DEMO_APP ?? "http://localhost:7520";
const OUT = join(here, "../src/assets/screenshots");
const only = process.argv.slice(2);
mkdirSync(OUT, { recursive: true });

const call = async (path, { token, body, form, method } = {}) => {
  const res = await fetch(API + path, {
    method: method ?? (body || form ? "POST" : "GET"),
    headers: {
      ...(token && { authorization: `Bearer ${token}` }),
      ...(body && { "content-type": "application/json" }),
    },
    body: form ?? (body && JSON.stringify(body)),
  });
  if (!res.ok) throw new Error(`${path}: ${res.status} ${await res.text()}`);
  return res.status === 204 ? null : res.json();
};
const signIn = async (who) => {
  const { token } = await call("/api/auth/login", {
    body: { email: `${who}@example.com`, password: "demo-password" },
  });
  const me = await call("/api/me", { token });
  return { serverUrl: API, token, householdId: me.current_household_id };
};

const browser = await chromium.launch();
const emma = await signIn("emma");
const mia = await signIn("mia");

/** A bill waiting in the Inbox, read by the server's AI. */
async function sendBill() {
  const { items } = await call("/api/inbox", { token: emma.token });
  if (items?.some((i) => i.status === "review")) return;
  const page = await browser.newPage();
  await page.setContent(bill());
  const pdf = await page.pdf({ preferCSSPageSize: true, printBackground: true });
  await page.close();
  const form = new FormData();
  form.append("file", new Blob([pdf], { type: "application/pdf" }), "dentist.pdf");
  const { id } = await call("/api/inbox", { token: emma.token, form });
  for (let i = 0; i < 120; i++) {
    const item = await call(`/api/inbox/${id}`, { token: emma.token });
    if (item.status !== "processing") return console.log("inbox:", item.status);
    await new Promise((r) => setTimeout(r, 1000));
  }
  throw new Error("the bill is still being read after two minutes");
}

const DESKTOP = { viewport: { width: 1360, height: 850 }, deviceScaleFactor: 2 };
const PHONE = {
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 3,
  isMobile: true,
  hasTouch: true,
};
// What belongs to the machine the shots are taken on, not to a family's Homy.
const HIDE = `a[href="/jobs"] { display: none !important }
  *, ::before, ::after { animation-duration: 0s !important; transition: none !important; caret-color: transparent !important }`;

const tab = (name) => (page) => page.getByRole("tab", { name, exact: true }).click();
/** The bill opened from the list. Headless Chromium has no PDF viewer: the bill's own picture takes its place in the preview. */
async function showPdf(page) {
  await page.locator('button[id^="inbox-"]').first().click();
  await page.locator("iframe").first().waitFor();
  const paper = await browser.newPage({
    viewport: { width: 794, height: 1123 },
    deviceScaleFactor: 2,
  });
  await paper.setContent(bill());
  const src = `data:image/png;base64,${(await paper.screenshot()).toString("base64")}`;
  await paper.close();
  await page
    .locator("iframe")
    .first()
    .evaluate((frame, src) => {
      const img = new Image();
      img.src = src;
      img.className = frame.className;
      img.style.cssText = "object-fit: contain; object-position: top; background: none";
      frame.replaceWith(img);
    }, src);
}

/** A real conversation; what it adds to the list is taken off again. */
async function ask(page) {
  const { token } = emma;
  for (const c of await call("/api/assistant/conversations", { token }))
    await call(`/api/assistant/conversations/${c.id}`, { token, method: "DELETE" });
  await page.getByText("Ask Homy anything").first().click();
  for (const text of [
    "What do we still need to buy at the supermarket?",
    "Add lemons and olive oil to the groceries",
  ]) {
    const answered = page.waitForResponse((r) => r.url().endsWith("/api/assistant/messages"), {
      timeout: 60_000,
    });
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
    await answered;
    await page.waitForTimeout(500);
  }
  const lists = await call("/api/shopping/lists", { token });
  const items = await call(`/api/shopping/lists/${lists[0].id}/items`, { token });
  for (const i of items.items ?? items)
    if (/lemon|olive oil/i.test(i.name))
      await call(`/api/shopping/items/${i.id}`, { token, method: "DELETE" });
}

const SHOTS = {
  today: { path: "/" },
  inbox: { path: "/inbox", before: sendBill, act: showPdf, wait: 1500 },
  files: {
    path: "/files",
    act: (page) => page.getByRole("button", { name: "Kitchen renovation" }).first().click(),
  },
  assistant: { path: "/", act: ask },
  money: { path: "/money" },
  bills: { path: "/money/bills" },
  budget: { path: "/money/budget" },
  recurring: { path: "/money/recurring" },
  goals: { path: "/money/goals" },
  documents: { path: "/documents" },
  calendar: { path: "/calendar" },
  "calendar-week": { path: "/calendar", act: tab("Week") },
  contacts: { path: "/contacts" },
  shopping: { path: "/shopping" },
  todo: {
    path: "/todo",
    act: (page) =>
      page
        .getByRole("button", { name: /^Kitchen renovation/ })
        .first()
        .click(),
  },
  photos: { path: "/photos" },
  places: { path: "/photos", act: tab("Places"), wait: 6000 },
  events: { path: "/photos", act: tab("Events") },
  chores: { path: "/chores" },
  rewards: { path: "/rewards", act: (page) => page.getByRole("tab", { name: "Mia" }).click() },
  spaces: { path: "/settings/spaces" },
  "phone-today": { path: "/", phone: true },
  "phone-calendar": { path: "/calendar", phone: true },
  "phone-shopping": { path: "/shopping", phone: true },
  "phone-photos": { path: "/photos", phone: true },
  "phone-chores": { path: "/chores", phone: true, as: mia },
  "phone-rewards": { path: "/rewards", phone: true, as: mia },
  "phone-inbox": { path: "/inbox", phone: true, before: sendBill },
};

async function take(name, dark, { path, phone, as = emma, act, wait = 2500 }) {
  const context = await browser.newContext({
    locale: "en-GB",
    timezoneId: "Europe/Zurich",
    colorScheme: dark ? "dark" : "light",
    reducedMotion: "reduce",
    ...(phone ? PHONE : DESKTOP),
  });
  await context.addInitScript(
    ([session, theme]) => {
      localStorage.setItem("homy.session", session);
      if (theme) localStorage.setItem("homy.theme", theme);
    },
    [JSON.stringify(as), dark ? "dark" : ""],
  );
  // The theme is the member's: a dark shot answers it without changing the household.
  if (dark)
    await context.route("**/api/me", async (route) => {
      if (route.request().method() !== "GET") return route.continue();
      const res = await route.fetch();
      const me = JSON.parse((await res.text()).replaceAll('"theme":"light"', '"theme":"dark"'));
      await route.fulfill({ response: res, json: me });
    });
  const page = await context.newPage();
  await page.goto(APP + path);
  await page.addStyleTag({ content: HIDE });
  // Not "networkidle": the app keeps asking for news, so it never comes.
  await page.waitForLoadState("networkidle", { timeout: 4000 }).catch(() => {});
  // The one-time cards about this computer's own apps.
  for (const b of (await page.getByRole("button", { name: "Not now" }).all()).reverse())
    await b.click({ timeout: 1000 }).catch(() => {});
  await act?.(page);
  await page.mouse.move(0, 0);
  await page.waitForTimeout(wait);
  const png = await page.screenshot({ type: "png" });
  const file = (n) => join(OUT, `${n}${dark ? "-dark" : ""}.webp`);
  await sharp(png).webp({ quality: 82 }).toFile(file(name));
  // The conversation alone, for places too small for the whole window.
  if (act === ask) {
    const { x, y, width, height } = await page.getByRole("dialog").boundingBox();
    const [left, top, w, h] = [x, y, width, height].map((v) => Math.round(v * 2));
    await sharp(png)
      .extract({ left, top, width: w, height: h })
      .webp({ quality: 85 })
      .toFile(file("conversation"));
  }
  await context.close();
  console.log(name, dark ? "dark" : "light");
}

const shots = Object.entries(SHOTS).filter(([name]) => !only.length || only.includes(name));
const failed = [];
// The bill is sent once, before several shots look at it.
if (shots.some(([, s]) => s.before)) await sendBill();
// One conversation at a time: the assistant's shots share a member.
for (const [name, shot] of shots.filter(([, s]) => s.act === ask))
  for (const dark of [false, true]) await take(name, dark, shot);
const todo = shots
  .filter(([, s]) => s.act !== ask)
  .flatMap(([name, shot]) => [
    [name, false, shot],
    [name, true, shot],
  ]);
const next = async () => {
  for (let s = todo.shift(); s; s = todo.shift())
    await take(...s).catch((e) => failed.push(`${s[0]}: ${e.message}`));
};
await Promise.all(Array.from({ length: 6 }, next));
if (!only.length || only.includes("bill")) {
  const page = await browser.newPage({
    viewport: { width: 794, height: 1123 },
    deviceScaleFactor: 2,
  });
  await page.setContent(bill());
  await sharp(await page.screenshot())
    .webp({ quality: 85 })
    .toFile(join(OUT, "bill.webp"));
  // Where the page draws its marks, in % of the paper, with the words under them.
  const marks = await page.locator("[data-mark]").evaluateAll((els) =>
    Object.fromEntries(
      els.map((el) => {
        const r = el.getBoundingClientRect();
        const pc = (v, of) => Math.round((v / of) * 1000) / 10;
        const at = [pc(r.x, 794), pc(r.y, 1123), pc(r.width, 794), pc(r.height, 1123)];
        return [el.dataset.mark, { text: el.textContent, at }];
      }),
    ),
  );
  writeFileSync(join(here, "../src/data/bill.json"), `${JSON.stringify(marks, null, 2)}\n`);
}
await browser.close();
if (failed.length) {
  console.error(failed.join("\n"));
  process.exit(1);
}
