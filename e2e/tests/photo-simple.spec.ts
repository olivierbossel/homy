import { expect, type Locator, type Page, test } from "@playwright/test";
import { api, household, type Member, pngOf, signedIn, upload } from "./helpers";
import { addPhoto, analysed, BLUE, openPhotos } from "./photo-helpers";

/** A printed page on a dark table. */
async function addPaper(member: Member, name: string) {
  const [w, h] = [600, 760];
  const bytes = pngOf(w, h, (fx, fy) => {
    const [x, y] = [Math.round(fx * w), Math.round(fy * h)];
    if (x < 120 || x >= 480 || y < 76 || y >= 684) return [60, 45, 35];
    const text = x >= 150 && x < 450 && y >= 108 && y < 652;
    return text && y % 10 < 5 && x % 5 < 2 ? [40, 40, 45] : [235, 232, 225];
  });
  const r = await upload(
    "/api/photos",
    member.token,
    { name, type: "image/png", bytes },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

const inbox = async (m: Member) => JSON.stringify((await api("GET", "/api/inbox", m.token)).json);

async function tabTo(page: Page, target: Locator) {
  for (let i = 0; i < 60; i++) {
    if (await target.evaluate((el) => el === document.activeElement)) return;
    await page.keyboard.press("Tab");
  }
  await expect(target).toBeFocused();
}

test("without AI, photos that look like documents wait for the member's choice", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await addPaper(owner, "bill.png");
  await addPaper(owner, "poster.png");
  await addPaper(owner, "letter.png");
  await addPhoto(owner, "lake.png", BLUE);
  await analysed(owner);

  const page = await signedIn(browser, ana);
  await openPhotos(page);
  await page.getByRole("tab", { name: "Documents 3" }).click();
  const card = (name: string) => page.getByRole("listitem", { name });
  await expect(card("bill.png")).toBeVisible();
  await expect(card("lake.png")).toHaveCount(0);

  // With the keyboard: to her Inbox.
  await tabTo(page, card("bill.png").getByRole("button", { name: "Send to Inbox" }));
  await page.keyboard.press("Enter");
  await expect(page.getByText("Sent to your Inbox")).toBeVisible();
  await expect(card("bill.png")).toHaveCount(0);
  expect(await inbox(ana)).toContain("bill.png");
  expect(await inbox(owner)).not.toContain("bill.png");

  // From its context menu: it stays.
  await card("poster.png").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Keep as photo" }).click();
  await expect(page.getByText("Kept as a photo")).toBeVisible();
  await expect(card("poster.png")).toHaveCount(0);

  // From the photo itself; the tab goes with the last one.
  await page.getByRole("tab", { name: "Photos" }).click();
  await expect(page.getByRole("tab", { name: "Documents 1" })).toBeVisible();
  const photos = (await api("GET", "/api/photos", ana.token)).json.items as { filename: string }[];
  expect(photos.map((p) => p.filename).sort()).toEqual(["lake.png", "letter.png", "poster.png"]);
  const at = photos.findIndex((p) => p.filename === "letter.png");
  await page.locator("main").getByRole("list").last().getByRole("button").nth(at).click();
  const lightbox = page.getByRole("dialog");
  await expect(lightbox.getByText("This looks like a document.")).toBeVisible();
  await lightbox.getByRole("button", { name: "Keep as photo" }).click();
  await expect(lightbox.getByText("This looks like a document.")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tab", { name: /Documents/ })).toHaveCount(0);
});

test("photo uses start with the local model made for them, else simple; the owner turns them off", async ({
  browser,
}) => {
  const { owner } = await household();
  await addPhoto(owner, "lake.png", BLUE);
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const use = (name: string) => page.getByRole("combobox", { name, exact: true });
  for (const name of ["Photo search", "Photo descriptions", "Documents among photos"])
    await expect(use(name)).toContainText("Simple");
  // The server downloaded the default model for tags by itself when it started.
  await expect(use("Things and animals in photos")).toContainText("Tiny tags · on this server");
  // No default for faces here: the owner can't download one, the installation admin can.
  await expect(use("Faces")).toContainText("Off");
  await use("Faces").click();
  const tiny = page.getByRole("option", { name: /^Tiny faces/ });
  await expect(tiny).toContainText(/to download$/);
  await expect(tiny).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");

  // The choices, by kind; what isn't there yet says so.
  await use("Photo descriptions").click();
  await expect(page.getByRole("group", { name: "Without AI" })).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Online services" }).getByRole("option"),
  ).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  const row = page.getByRole("listitem").filter({ has: use("Photo descriptions") });
  await row.getByRole("button", { name: "Add a provider" }).click();
  await expect(page.getByRole("dialog", { name: "Add a provider" })).toBeVisible();
  await page.keyboard.press("Escape");

  // Off, with the keyboard: no search field any more.
  await openPhotos(page);
  await expect(page.getByRole("searchbox", { name: "Search photos" })).toBeVisible();
  await page.goto("/household/ai");
  await use("Photo search").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option", { name: "Simple" })).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.getByRole("option", { name: "Off" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(use("Photo search")).toContainText("Off");
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await openPhotos(page);
  await expect(page.getByRole("tab", { name: "Photos" })).toBeVisible();
  await expect(page.getByRole("searchbox", { name: "Search photos" })).toHaveCount(0);
});
