import { smallControls } from "./comfort";
import { household, type Member, png, showDetails, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

const viewer = (page: Page) => page.getByRole("dialog").filter({ has: frameOf(page) });
const frameOf = (page: Page) => page.getByTestId("photo-frame");
const drawer = (page: Page) => page.getByRole("complementary", { name: "Details" });

async function add(owner: Member, name: string, width: number, height: number) {
  const r = await upload("/api/photos", owner.token, {
    name,
    type: "image/png",
    bytes: png(width, height),
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

async function open(page: Page) {
  await page.goto("/photos");
  await page
    .getByRole("button", { name: /^Added / })
    .first()
    .click();
  await expect(frameOf(page).locator("img")).toBeVisible();
}

/** The photo's box, once it has stopped moving. */
async function box(page: Page) {
  await page.evaluate(() =>
    Promise.allSettled(
      document
        .getAnimations()
        .filter((a) => a.effect?.getComputedTiming().endTime !== Infinity)
        .map((a) => a.finished),
    ),
  );
  const b = await frameOf(page).boundingBox();
  if (!b) throw new Error("no photo");
  return b;
}

test("the photo fills the window, with its actions on its corner", async ({ browser }) => {
  const { owner } = await household();
  await add(owner, "wide.png", 400, 200);
  await add(owner, "tall.png", 200, 400);
  const page = await signedIn(browser, owner, { viewport: { width: 1200, height: 800 } });
  await open(page);
  // The tall one is as high as the window, the wide one as wide, less the margin.
  const tall = await box(page);
  expect(tall.height).toBeCloseTo(752, 0);
  expect(tall.width).toBeCloseTo(376, 0);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await box(page)).width).toBeCloseTo(1152, 0);
  const wide = await box(page);
  expect(wide.height).toBeCloseTo(576, 0);

  const bin = await viewer(page).getByRole("button", { name: "Delete" }).boundingBox();
  if (!bin) throw new Error("no Delete");
  expect(wide.x + wide.width - (bin.x + bin.width)).toBeCloseTo(12, 0);
  expect(bin.y - wide.y).toBeCloseTo(12, 0);
  // No close button to see: a click beside the photo closes it, one on it doesn't.
  await expect(viewer(page).locator("[data-slot=dialog-close]:not(.sr-only)")).toHaveCount(0);
  expect(await smallControls(page)).toEqual([]);
  await page.mouse.click(600, 400);
  await expect(viewer(page)).toBeVisible();
  await page.mouse.click(600, 60);
  await expect(viewer(page)).toHaveCount(0);
});

test("the details open in a drawer beside the photo, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  await add(owner, "wide.png", 400, 200);
  const page = await signedIn(browser, owner, { viewport: { width: 1200, height: 800 } });
  await open(page);
  await expect(drawer(page)).toHaveCount(0);
  const info = viewer(page).getByRole("button", { name: "Details" });
  await info.focus();
  await page.keyboard.press("Enter");
  await expect(info).toHaveAttribute("aria-pressed", "true");
  await expect(drawer(page).getByText("400 × 200")).toBeVisible();
  await expect(drawer(page).getByText("wide.png")).toBeVisible();
  const photo = await box(page);
  const side = await drawer(page).locator("[data-slot=sheet-content]").boundingBox();
  if (!side) throw new Error("no drawer");
  expect(side.x + side.width).toBeCloseTo(1188, 0);
  expect(side.y).toBeCloseTo(12, 0);
  expect(photo.x + photo.width).toBeLessThanOrEqual(side.x);
  await page.keyboard.press("Enter");
  await expect(drawer(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(viewer(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Added / })).toBeFocused();
});

/** One finger from the middle of the photo, `dx` and `dy` away. */
async function swipe(page: Page, dx: number, dy: number) {
  const b = await box(page);
  const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
  const cdp = await page.context().newCDPSession(page);
  const touch = (type: "touchStart" | "touchMove" | "touchEnd", at?: [number, number]) =>
    cdp.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: at ? [{ x: at[0], y: at[1] }] : [],
    });
  await touch("touchStart", [x, y]);
  for (let i = 1; i <= 8; i++) {
    await touch("touchMove", [x + (dx * i) / 8, y + (dy * i) / 8]);
    await page.waitForTimeout(30);
  }
  await touch("touchEnd");
}

test("on a phone a swipe down closes the photo @mobile", async ({ browser }) => {
  const { owner } = await household();
  await add(owner, "wide.png", 400, 200);
  const page = await signedIn(browser, owner, {
    viewport: { width: 412, height: 900 },
    touch: true,
  });
  await open(page);
  expect((await box(page)).width).toBeCloseTo(412, 0);
  expect(await smallControls(page)).toEqual([]);

  // A little is not enough, and there is no other photo aside.
  await swipe(page, 0, 40);
  await expect.poll(async () => (await box(page)).y).toBeCloseTo((900 - 206) / 2, 0);
  await swipe(page, 150, 20);
  await expect(viewer(page)).toBeVisible();

  // The details come over the photo; Esc closes them alone.
  await showDetails(page);
  const sheet = page.getByRole("dialog", { name: "Details" });
  await expect(sheet.getByText("400 × 200")).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Add a person" })).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(viewer(page)).toBeVisible();

  await swipe(page, 0, 220);
  await expect(viewer(page)).toHaveCount(0);
});

test("on a phone a swipe left or right turns to another photo @mobile", async ({ browser }) => {
  const { owner } = await household();
  // Newest first: the tall one opens.
  await add(owner, "wide.png", 400, 200);
  await add(owner, "tall.png", 200, 300);
  const page = await signedIn(browser, owner, {
    viewport: { width: 412, height: 900 },
    touch: true,
  });
  await open(page);
  const name = (file: string) => expect(viewer(page)).toHaveAccessibleDescription(file);
  await name("tall.png");
  await swipe(page, -150, 10);
  await name("wide.png");
  // It has come to its place.
  expect((await box(page)).x).toBeCloseTo(0, 0);
  // The last one stays.
  await swipe(page, -150, 0);
  await name("wide.png");
  await expect.poll(async () => (await box(page)).x).toBeCloseTo(0, 0);
  await swipe(page, 150, 0);
  await name("tall.png");
  await expect(viewer(page)).toBeVisible();
});

test("the photo comes in from the side it was on, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  await add(owner, "wide.png", 400, 200);
  await add(owner, "tall.png", 200, 400);
  const page = await signedIn(browser, owner, { viewport: { width: 1200, height: 800 } });
  await open(page);
  await box(page);
  /** Presses a key and stops the motion at its start: how far each photo is from the middle. */
  const turn = (key: string) =>
    page.evaluate(async (key) => {
      const frame = document.querySelector<HTMLElement>("[data-testid=photo-frame]");
      if (!frame) throw new Error("no frame");
      frame.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
      const leaving = () => frame.querySelector("[data-testid=photo-layer][data-leaving]");
      while (!leaving()) await new Promise((r) => setTimeout(r));
      // The one that leaves first; in the page they are in any order.
      const layers = ["[data-leaving]", ":not([data-leaving])"].flatMap((which) => [
        ...frame.querySelectorAll(`[data-testid=photo-layer]${which}`),
      ]);
      const middle = (e: Element) => {
        const b = e.getBoundingClientRect();
        return b.x + b.width / 2;
      };
      const at = (time: number) => {
        for (const l of layers)
          for (const a of l.getAnimations()) {
            a.pause();
            a.currentTime = time;
          }
        return layers.map((l) => Math.round(middle(l) - middle(frame)));
      };
      const [, comes] = at(0);
      const [leaves] = at(199);
      for (const l of layers) for (const a of l.getAnimations()) a.play();
      return { comes, leaves };
    }, key);

  const next = await turn("ArrowRight");
  expect(next.comes).toBeGreaterThan(50);
  expect(next.leaves).toBeLessThan(-50);
  await expect(page.getByTestId("photo-layer")).toHaveCount(1);
  await expect(viewer(page)).toHaveAccessibleDescription("wide.png");

  const previous = await turn("ArrowLeft");
  expect(previous.comes).toBeLessThan(-50);
  expect(previous.leaves).toBeGreaterThan(50);
  await expect(page.getByTestId("photo-layer")).toHaveCount(1);
  await expect(viewer(page)).toHaveAccessibleDescription("tall.png");

  // Next and back at once: the photo turns around on its way, its element never leaves the page.
  const kept = await page.evaluate(async () => {
    const frame = document.querySelector<HTMLElement>("[data-testid=photo-frame]");
    const first = frame?.querySelector("[data-testid=photo-layer]");
    if (!frame || !first) throw new Error("no photo");
    let moved = false;
    const watch = new MutationObserver((all) => {
      for (const m of all) if ([...m.removedNodes].includes(first)) moved = true;
    });
    watch.observe(frame, { childList: true });
    const press = (key: string) =>
      frame.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    press("ArrowRight");
    while (!first.hasAttribute("data-leaving")) await new Promise((r) => setTimeout(r));
    press("ArrowLeft");
    while (first.hasAttribute("data-leaving")) await new Promise((r) => setTimeout(r));
    await new Promise((r) => setTimeout(r));
    return !moved && first.isConnected;
  });
  expect(kept).toBe(true);
  await expect(page.getByTestId("photo-layer")).toHaveCount(1);
  await expect(viewer(page)).toHaveAccessibleDescription("tall.png");

  // Nothing moves for a member who asked for less motion.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.keyboard.press("ArrowRight");
  await expect(viewer(page)).toHaveAccessibleDescription("wide.png");
  await expect(page.getByTestId("photo-layer")).toHaveCount(1);
  expect((await box(page)).width).toBeCloseTo(1152, 0);
});

test("the viewer asks before it deletes a photo, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  await add(owner, "wide.png", 400, 200);
  const page = await signedIn(browser, owner);
  await open(page);
  const bin = viewer(page).getByRole("button", { name: "Delete" });
  const ask = page.getByRole("dialog", { name: "Delete this photo?" });
  await bin.focus();
  await page.keyboard.press("Enter");
  await expect(ask).toBeVisible();
  // It hears the keyboard a moment after it shows: wait until it has finished opening.
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await ask.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  // Esc keeps the photo, and the viewer with it.
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  await expect(viewer(page)).toBeVisible();
  await expect(bin).toBeFocused();

  await page.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Delete" }).press("Enter");
  await expect(ask).toHaveCount(0);
  await expect(viewer(page)).toHaveCount(0);
  await expect(page.getByText("No photos yet")).toBeVisible();
});
