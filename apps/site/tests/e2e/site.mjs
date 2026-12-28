// The site in a browser, from `dist/`: `pnpm --filter @homy/site build`, then `… e2e`.
// Every page on a phone and a computer, light and dark, then the main things a visitor does.
import assert from "node:assert/strict";
import { existsSync, readdirSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dist = fileURLToPath(new URL("../../dist", import.meta.url));
const { chromium } = createRequire(new URL("../../../../e2e/package.json", import.meta.url))(
  "@playwright/test",
);
assert.ok(existsSync(join(dist, "index.html")), "build the site first");

const TYPES = {
  ".html": "text/html",
  ".css": "text/css",
  ".js": "text/javascript",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".webp": "image/webp",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".woff2": "font/woff2",
};
const board = {
  supporters: [{ name: "Ana Example", avatar: "", url: "https://github.com/ana" }],
  private: 2,
};
const server = createServer(async (req, res) => {
  const { pathname } = new URL(req.url, "http://x");
  if (pathname === "/api/board") {
    res.setHeader("content-type", "application/json");
    return res.end(JSON.stringify(board));
  }
  const file = join(dist, pathname.endsWith("/") ? `${pathname}index.html` : pathname);
  try {
    const body = await readFile(file);
    res.setHeader("content-type", TYPES[extname(file)] ?? "application/octet-stream");
    res.end(body);
  } catch {
    res.statusCode = 404;
    res.end();
  }
}).listen(0, "127.0.0.1");
await new Promise((r) => server.once("listening", r));
const base = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch();
const failed = [];
let passed = 0;
async function check(name, options, run) {
  const context = await browser.newContext({ reducedMotion: "reduce", ...options });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.setDefaultTimeout(10_000);
  try {
    await run(page, errors);
    assert.deepEqual(errors, []);
    passed++;
  } catch (e) {
    failed.push(name);
    console.log(`✗ ${name}\n  ${e.message}`);
  }
  await context.close();
}

const PHONE = { viewport: { width: 375, height: 800 }, isMobile: true, hasTouch: true };
const routes = readdirSync(dist, { recursive: true })
  .filter((f) => f.endsWith("index.html"))
  .map((f) => `/${f.slice(0, -10)}`);
const visits = routes.flatMap((route) => [
  [route, "phone", { ...PHONE, colorScheme: "dark" }],
  [route, "computer", { viewport: { width: 1280, height: 900 }, colorScheme: "light" }],
]);
const visitor = async () => {
  for (let v = visits.shift(); v; v = visits.shift()) {
    const [route, size, options] = v;
    await check(`${route} on a ${size}`, options, async (page) => {
      await page.goto(base + route);
      const { wide, small } = await page.evaluate(() => ({
        wide: document.documentElement.scrollWidth - innerWidth,
        small: [...document.querySelectorAll("a.btn, button, input:not(.sr-only), select")]
          .map((e) => [e, e.getBoundingClientRect()])
          .filter(([, r]) => r.width > 0 && r.height > 0 && r.height < 40)
          .map(([e, r]) => `${e.textContent.trim().slice(0, 30) || e.id}: ${r.height}px`),
      }));
      assert.ok(wide <= 0, `scrolls sideways by ${wide}px`);
      assert.deepEqual(small, [], "controls under 40px");
    });
  }
};
await Promise.all(Array.from({ length: 6 }, visitor));

const desk = { viewport: { width: 1280, height: 900 }, colorScheme: "light" };
await Promise.all([
  check("the theme follows the system, then the visitor's choice", desk, async (page) => {
    const theme = () => page.evaluate(() => document.documentElement.dataset.theme);
    await page.goto(base);
    assert.equal(await theme(), "light");
    const today = page.locator(".shot").first();
    assert.ok(await today.locator("img.only-light").isVisible());
    await page.locator("[data-theme-switch]:visible").first().click();
    assert.equal(await theme(), "dark");
    assert.ok(await today.locator("img.only-dark").isVisible());
    await page.goto(`${base}/docs/`);
    assert.equal(await theme(), "dark");
  }),
  check("search opens and answers with the keyboard alone", desk, async (page) => {
    await page.goto(base);
    await page.keyboard.press("ControlOrMeta+k");
    await page.getByRole("combobox").fill("backup");
    await page.getByRole("option").first().waitFor();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.waitForURL((u) => u.pathname !== "/");
  }),
  check("the first Tab skips to the content", desk, async (page) => {
    await page.goto(base);
    await page.keyboard.press("Tab");
    assert.match(await page.evaluate(() => document.activeElement.textContent), /skip/i);
  }),
  check("an app's picture changes with the app, by keyboard", desk, async (page) => {
    await page.goto(base);
    await page.getByRole("tab", { name: /Money/ }).focus();
    await page.keyboard.press("ArrowDown");
    await page.getByRole("tab", { name: /Documents/, selected: true }).waitFor();
    await page.getByRole("link", { name: "More about Documents" }).waitFor();
  }),
  check("a donation goes to GitHub's checkout with its amount", desk, async (page) => {
    // Stops before GitHub.
    let asked;
    await page.route("https://github.com/**", (r) => {
      asked = r.request().url();
      return r.fulfill({ body: "GitHub" });
    });
    await page.goto(`${base}/donate/`);
    await page.getByText("Ana Example").waitFor();
    await page.getByText("And 2 private supporters.").waitFor();
    await page.getByRole("radio", { name: "Monthly" }).focus();
    await page.keyboard.press("Space");
    await page.getByRole("radio", { name: "Other" }).focus();
    await page.keyboard.press("Space");
    await page.getByRole("button", { name: /Continue/ }).click();
    await page.getByText("Enter a whole amount").waitFor();
    await page.getByLabel("Your amount").fill("42");
    await page.keyboard.press("Enter");
    await page.waitForURL("https://github.com/**");
    assert.equal(
      asked,
      "https://github.com/sponsors/Element-3-Labs/sponsorships?frequency=recurring&amount=42",
    );
  }),
  check("a feature is found by a word", desk, async (page) => {
    await page.goto(`${base}/features/`);
    await page.getByRole("searchbox").fill("aisle");
    await page.getByRole("heading", { name: "Shopping" }).waitFor();
    await page.getByRole("heading", { name: "Money" }).waitFor({ state: "hidden" });
  }),
  check(
    "a command is copied",
    { ...desk, permissions: ["clipboard-read", "clipboard-write"] },
    async (page) => {
      await page.goto(`${base}/docs/install/`);
      await page.getByRole("button", { name: /Copy/ }).first().click();
      const copied = await page.evaluate(() => navigator.clipboard.readText());
      assert.ok(copied.trim().length > 5);
    },
  ),
  check("the phone's menu opens and leads to the docs", PHONE, async (page) => {
    await page.goto(base);
    await page.getByRole("button", { name: /menu/i }).click();
    await page.getByRole("link", { name: "Docs", exact: true }).click();
    await page.waitForURL(`${base}/docs/`);
  }),
]);

await browser.close();
server.close();
console.log(`${passed} passed, ${failed.length} failed`);
if (failed.length || !passed) process.exit(1);
