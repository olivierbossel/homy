import { household, pageOption, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The space around the open drawer: 12px or more on every side (DESIGN.md → Drawers). */
async function floats(page: Page) {
  const drawer = page.locator("[data-slot=sheet-content][data-state=open]");
  await expect(drawer).toBeVisible();
  const gaps = await drawer.evaluate(async (el) => {
    await Promise.allSettled(el.getAnimations().map((a) => a.finished));
    const r = el.getBoundingClientRect();
    const corners = getComputedStyle(el);
    return {
      least: Math.min(r.left, r.top, innerWidth - r.right, innerHeight - r.bottom),
      round: [corners.borderTopLeftRadius, corners.borderBottomRightRadius].map(Number.parseFloat),
    };
  });
  expect(gaps.least).toBeGreaterThanOrEqual(11.5);
  for (const r of gaps.round) expect(r).toBeGreaterThanOrEqual(16);
}

test("every drawer floats, with space around it @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);

  await test.step("my settings", async () => {
    await page.goto("/photos");
    await pageOption(page, "Photos settings");
    await floats(page);
    await page.keyboard.press("Escape");
  });
  await test.step("the folders and More, on a phone", async () => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/documents");
    await page.getByRole("button", { name: "Folders" }).click();
    await floats(page);
    await page.keyboard.press("Escape");
    await expect(page.locator("[data-slot=sheet-content]")).toHaveCount(0);
    await page.getByRole("button", { name: "More" }).click();
    await floats(page);
  });
});

test("a modal has its own slim scrollbar", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 1280, height: 600 } });
  await page.goto("/contacts?open=new");
  const modal = page.locator("[data-slot=dialog-content][data-state=open]");
  await expect(modal).toBeVisible();
  const bars = await modal.evaluate((el) =>
    [el, ...el.querySelectorAll("*")]
      .filter((e) => e.scrollHeight > e.clientHeight + 1)
      .filter((e) => ["auto", "scroll"].includes(getComputedStyle(e).overflowY))
      .map((e) => ({
        width: getComputedStyle(e, "::-webkit-scrollbar").width,
        track: getComputedStyle(e, "::-webkit-scrollbar-track").backgroundColor,
      })),
  );
  expect(bars).toEqual([{ width: "12px", track: "rgba(0, 0, 0, 0)" }]);
});
