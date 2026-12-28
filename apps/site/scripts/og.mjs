// The picture shown when a link to the site is shared: node scripts/og.mjs, after `screenshots`.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { chromium } = createRequire(join(root, "../../e2e/package.json"))("@playwright/test");
const data = (path, type) =>
  `data:${type};base64,${readFileSync(join(root, path)).toString("base64")}`;
const font = data(
  "node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2",
  "font/woff2",
);

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
await page.setContent(`<style>
  @font-face { font-family: Geist; src: url(${font}); font-weight: 100 900 }
  body { margin: 0; width: 1200px; height: 630px; overflow: hidden; position: relative;
    background: #e8eaed; color: #14171c; font-family: Geist }
  .name { position: absolute; left: 72px; top: 64px; display: flex; gap: 16px; align-items: center;
    font-size: 36px; font-weight: 500 }
  .name img { width: 56px }
  h1 { position: absolute; left: 72px; top: 164px; margin: 0; font-size: 68px; line-height: 1.04;
    letter-spacing: -.035em; font-weight: 300 }
  .shot { position: absolute; left: 610px; top: 84px; width: 1060px; border-radius: 20px;
    box-shadow: 0 30px 60px -20px rgb(30 40 60 / .3) }
</style>
<div class="name"><img src="${data("src/assets/logo.png", "image/png")}">Homy</div>
<h1>One calm home<br>for everything<br>your family<br>keeps track of</h1>
<img class="shot" src="${data("src/assets/screenshots/today.webp", "image/webp")}">`);
await page.evaluate(() => document.fonts.ready);
await page.screenshot({ path: join(root, "public/og.jpg"), type: "jpeg", quality: 88 });
await browser.close();
