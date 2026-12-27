import { household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The round tick button of an item (the row's other button opens the item). */
const tick = (page: Page, name: string) =>
  page.locator(`button[aria-pressed][aria-label="${name}"]`);

async function addItems(page: Page, text: string) {
  await page.getByRole("textbox", { name: "Add" }).fill(text);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("textbox", { name: "Add" })).toHaveValue("");
}

test("a shared list: add items, tick them off together, clear the basket", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  // The owner makes a Family list and fills it.
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await expect(page.getByRole("heading", { name: "Groceries" })).toBeVisible();
  await page.getByRole("button", { name: "New list" }).click();
  const dialog = page.getByRole("dialog", { name: "New list" });
  await dialog.getByLabel("List name").fill("Weekend market");
  await dialog.getByRole("button", { name: "Family", exact: true }).click();
  await expect(dialog.getByText("Everyone in the household can see it.")).toBeVisible();
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("heading", { name: "Weekend market" })).toBeVisible();
  await expect(page.getByText("The list is empty.", { exact: false })).toBeVisible();

  await addItems(page, "milk, 2 kg apples, bread");
  await expect(page.getByText("3 to buy").first()).toBeVisible();
  await expect(tick(page, "Milk")).toBeVisible();
  await expect(tick(page, "Apples")).toBeVisible();
  await expect(page.getByRole("button", { name: /Apples\s*2 kg/ })).toBeVisible();

  // Adding the same thing again is skipped, not duplicated.
  await addItems(page, "Milk");
  await expect(page.getByText("Already on the list: Milk")).toBeVisible();
  await expect(tick(page, "Milk")).toHaveCount(1);

  await tick(page, "Milk").click();
  await expect(tick(page, "Milk")).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByText("In the basket · 1")).toBeVisible();
  await expect(page.getByText("2 to buy").first()).toBeVisible();

  // Ana sees the same list and ticks the bread.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/shopping");
  await anaPage.getByRole("button", { name: /^Weekend market/ }).click();
  await expect(anaPage.getByRole("heading", { name: "Weekend market" })).toBeVisible();
  await expect(tick(anaPage, "Milk")).toHaveAttribute("aria-pressed", "true");
  await tick(anaPage, "Bread").click();
  await expect(anaPage.getByText("In the basket · 2")).toBeVisible();
  await expect(anaPage.getByText("1 to buy").first()).toBeVisible();

  // Back on the owner's side: both ticked; clear the basket.
  await page.reload();
  await page.getByRole("button", { name: /^Weekend market/ }).click();
  await expect(page.getByText("In the basket · 2")).toBeVisible();
  await expect(tick(page, "Bread")).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Clear the basket" }).click();
  await expect(page.getByText("2 items cleared")).toBeVisible();
  await expect(page.getByText(/In the basket/)).toHaveCount(0);
  await expect(tick(page, "Milk")).toHaveCount(0);
  await expect(tick(page, "Apples")).toHaveAttribute("aria-pressed", "false");
});

test("unticking puts an item back on the list", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  await addItems(page, "eggs");
  await tick(page, "Eggs").click();
  await expect(page.getByText("Everything is in the basket.").first()).toBeVisible();
  await tick(page, "Eggs").click();
  await expect(page.getByText("1 to buy")).toBeVisible();
  await expect(page.getByText(/In the basket/)).toHaveCount(0);
});

test("adding items on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 839 } });
  await page.goto("/shopping");
  await expect(page.getByRole("heading", { name: "Groceries" })).toBeVisible();
  await addItems(page, "bananas, 6 eggs, washing-up liquid, toothpaste");
  await expect(page.getByText("4 to buy")).toBeVisible();
  for (const name of ["Bananas", "Eggs", "Toothpaste"])
    await expect(tick(page, name)).toBeVisible();
  await tick(page, "Bananas").click();
  await expect(page.getByText("In the basket · 1")).toBeVisible();

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});
