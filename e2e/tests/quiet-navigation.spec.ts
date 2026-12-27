import { household, signedIn } from "./helpers";
import { expect, type Locator, type Page, test } from "./test";

const nav = (page: Page) =>
  page.getByRole("navigation", { name: "Modules" }).filter({ visible: true });
const current = (page: Page) => nav(page).locator("[aria-current=page]");

/** Contrast of an element's text on what is painted behind it (WCAG 2.2), measured in sRGB. */
async function contrast(text: Locator, fills: string[]) {
  return text.evaluate((el, vars) => {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) throw new Error("no canvas");
    const root = getComputedStyle(document.documentElement);
    const lum = (colors: string[]) => {
      for (const c of colors) {
        ctx.fillStyle = c;
        ctx.fillRect(0, 0, 1, 1);
      }
      const [r, g, b] = [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3).map((v) => {
        const s = v / 255;
        return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      }) as [number, number, number];
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const under = vars.map((v) => root.getPropertyValue(v).trim());
    const back = lum(under);
    const front = lum([...under, getComputedStyle(el).color]);
    return (Math.max(back, front) + 0.05) / (Math.min(back, front) + 0.05);
  }, fills);
}

test("the sidebar sits bare on the page and marks the current one softly", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(current(page)).toHaveText("Today");

  const sidebar = page.locator("aside").filter({ has: nav(page) });
  await expect(sidebar).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(sidebar).toHaveCSS("box-shadow", "none");
  await expect(sidebar).toHaveCSS("border-top-width", "0px");

  // The fill is under the current page, and follows to the next one.
  const fill = nav(page).locator(".nav-pill");
  const under = async () => {
    const [a, b] = [await fill.boundingBox(), await current(page).boundingBox()];
    return a && b ? Math.round(Math.abs(a.y - b.y)) : null;
  };
  await expect.poll(under).toBe(0);
  await nav(page).getByRole("link", { name: "Contacts" }).click();
  await expect(current(page)).toHaveText("Contacts");
  await expect.poll(under).toBe(0);
});

for (const theme of ["light", "dark"] as const) {
  test(`navigation text is readable in the ${theme} theme`, async ({ browser }) => {
    const { owner } = await household();
    const page = await signedIn(browser, owner);
    await page.addInitScript((t) => localStorage.setItem("homy.theme", t), theme);
    await page.goto("/");
    await expect(page.locator("html")).toHaveClass(theme === "dark" ? /dark/ : /^(?!.*dark)/);
    const idle = nav(page).getByRole("link", { name: "Contacts" });
    await expect(idle).toBeVisible();
    // Grey text on the page and on the hover fill, and the current page on its fill.
    expect(await contrast(idle, ["--ground"])).toBeGreaterThanOrEqual(4.5);
    expect(await contrast(idle, ["--ground", "--sidebar-accent"])).toBeGreaterThanOrEqual(4.5);
    expect(await contrast(current(page), ["--ground", "--sidebar-accent"])).toBeGreaterThan(7);
  });
}

test("move around with the keyboard, the focus outline inside the row", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await nav(page).getByRole("link", { name: "Today" }).focus();
  await page.keyboard.press("Tab");
  const inbox = nav(page).getByRole("link", { name: "Inbox" });
  await expect(inbox).toBeFocused();
  await expect(inbox).toHaveCSS("outline-style", "solid");
  // Inside, so the scrolling list never cuts it.
  await expect(inbox).toHaveCSS("outline-offset", "-2px");
  await page.keyboard.press("Enter");
  await expect(current(page)).toHaveText("Inbox");

  // The rows around the list work the same way.
  const settings = page.getByRole("link", { name: "Household settings" });
  await settings.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/household/);
  await expect(current(page)).toHaveCount(0);
});

test("in a short window the current page stays in view", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.setViewportSize({ width: 1200, height: 540 });
  await page.goto("/chores");
  await expect(current(page)).toHaveText("Chores");
  // Fully above the fade at the bottom of the list (24px).
  await expect
    .poll(async () => {
      const [list, item] = [await nav(page).boundingBox(), await current(page).boundingBox()];
      return !!list && !!item && item.y + item.height <= list.y + list.height - 23;
    })
    .toBe(true);
});

test("the dock marks its page with the same soft fill @mobile", async ({ browser }, info) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  if (info.project.name === "desktop") await page.setViewportSize({ width: 412, height: 839 });
  await page.goto("/inbox");
  const inbox = nav(page).getByRole("link", { name: "Inbox" });
  await expect(inbox).toHaveAttribute("aria-current", "page");
  const fill = (l: Locator) => l.evaluate((el) => getComputedStyle(el).backgroundColor);
  expect(await fill(inbox)).not.toBe("rgba(0, 0, 0, 0)");
  expect(await fill(nav(page).getByRole("link", { name: "Today" }))).toBe("rgba(0, 0, 0, 0)");
  // The dock floats over the content, so it keeps its own background.
  expect(await fill(nav(page))).not.toBe("rgba(0, 0, 0, 0)");
});
