import { api, household, signedIn } from "./helpers";
import { addPhoto, BLUE, ORANGE } from "./photo-helpers";
import { expect, type Page, test } from "./test";

/** Holds the photos' images back until `release`. */
async function holdImages(page: Page) {
  let release = () => {};
  const held = new Promise<void>((done) => {
    release = done;
  });
  await page.route(/\/api\/photos\/[^/]+\/(thumbnail|file)/, async (route) => {
    await held;
    await route.continue();
  });
  return () => release();
}

const blurs = (page: Page) => page.getByTestId("photo-blur");

test("a photo is a blur of itself until it is loaded, in the grid and open", async ({
  browser,
}) => {
  const { owner } = await household();
  const ids = [
    await addPhoto(owner, "sunset.png", ORANGE),
    await addPhoto(owner, "lake.png", BLUE),
  ];
  for (const id of ids)
    await expect
      .poll(async () => (await api("GET", `/api/photos/${id}`, owner.token)).json.thumbhash)
      .toBeTruthy();

  const page = await signedIn(browser, owner);
  let release = await holdImages(page);
  await page.goto("/photos");
  const tiles = page.getByRole("button", { name: /^Added / });
  await expect(tiles).toHaveCount(2);
  await expect(tiles.getByTestId("photo-blur")).toHaveCount(2);
  await expect(tiles.locator("img")).toHaveCount(0);
  // Each its own.
  const pictures = await tiles
    .getByTestId("photo-blur")
    .evaluateAll((all) => all.map((e) => getComputedStyle(e).backgroundImage));
  expect(pictures[0]).toContain("data:image/png");
  expect(pictures[0]).not.toBe(pictures[1]);

  // The photos take over, and the blurs go.
  release();
  await expect(tiles.locator("img")).toHaveCount(2);
  await expect(blurs(page)).toHaveCount(0);

  // The same in the viewer, and for the next photo with the arrows.
  await page.unrouteAll({ behavior: "wait" });
  release = await holdImages(page);
  await page.goto(`/photos?open=${ids[0]}`);
  // Not the photo that leaves.
  const frame = page
    .getByTestId("photo-frame")
    .locator("[data-testid=photo-layer]:not([data-leaving])");
  await expect(frame.getByTestId("photo-blur")).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(frame.getByTestId("photo-blur")).toBeVisible();
  release();
  await expect(frame.locator("img")).toBeVisible();
  await expect(frame.getByTestId("photo-blur")).toHaveCount(0);
});
