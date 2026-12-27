import { api, household, type Member, signedIn } from "./helpers";
import { expect, test } from "./test";

/** The names of the shopping lists a member sees. */
async function lists(m: Member): Promise<string[]> {
  const r = await api("GET", "/api/shopping/lists", m.token);
  return r.json.map((l: { name: string }) => l.name);
}

test("a new item is mine until I pick Family, with the keyboard alone", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await api("POST", "/api/shopping/lists", owner.token, { name: "Groceries", space: "family" });

  const page = await signedIn(browser, owner);
  await page.goto("/shopping");
  const add = async (name: string, family: boolean) => {
    await page.getByRole("button", { name: "New list" }).focus();
    await page.keyboard.press("Enter");
    const dialog = page.getByRole("dialog", { name: "New list" });
    await dialog.getByLabel("List name").fill(name);
    // Mine comes first and is picked.
    const spaces = dialog.getByRole("group", { name: "Save to" }).getByRole("button");
    await expect(spaces.nth(0)).toHaveAccessibleName("Mine");
    await expect(spaces.nth(0)).toHaveAttribute("aria-pressed", "true");
    await expect(dialog.getByText("Only you can see it.")).toBeVisible();
    if (family) {
      await spaces.nth(0).focus();
      await page.keyboard.press("Tab");
      await expect(spaces.nth(1)).toBeFocused();
      await page.keyboard.press("Enter");
      await expect(dialog.getByText("Everyone in the household can see it.")).toBeVisible();
    }
    await dialog.getByLabel("List name").press("Enter");
    await expect(page.getByRole("heading", { name })).toBeVisible();
  };
  await add("Presents", false);
  await add("Party", true);

  expect((await lists(owner)).sort()).toEqual(["Groceries", "Party", "Presents"]);
  expect((await lists(ana)).sort()).toEqual(["Groceries", "Party"]);

  // Only the shared one is marked; a screen reader hears the space of both.
  const tab = (name: string) => page.getByRole("button", { name: new RegExp(name) }).first();
  await expect(tab("Party").locator("[data-space-icon=users]")).toBeVisible();
  await expect(tab("Presents").locator("[data-space-icon]")).toHaveCount(0);
  await expect(tab("Presents")).toHaveAccessibleName(/Mine · Only you/);
});

test("a member who prefers Family keeps sharing by default", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/settings/preferences");
  const choice = page.getByRole("combobox", { name: "New items go to" });
  await expect(choice).toHaveText("Mine");
  await choice.click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(choice).toHaveText("Family");

  await page.goto("/shopping");
  await page.getByRole("button", { name: "New list" }).click();
  await expect(
    page.getByRole("dialog").getByText("Everyone in the household can see it."),
  ).toBeVisible();
});

test("a new event and a new contact start in my own calendar and book", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await page.getByRole("button", { name: "New event" }).first().click();
  await expect(page.getByRole("combobox", { name: "Calendar" })).toContainText("Personal");
  await page.goto("/contacts");
  await page.getByRole("button", { name: "New contact" }).first().click();
  await expect(page.getByRole("combobox", { name: "Address book" })).toContainText("Personal");
});

test("@mobile many lists of my own scroll in their strip, not the page", async ({ browser }) => {
  const { owner } = await household();
  for (const name of ["Weekend market", "Birthday party", "Hardware store", "Christmas presents"])
    await api("POST", "/api/shopping/lists", owner.token, { name });
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 900 } });
  await page.goto("/shopping");
  await expect(page.getByRole("button", { name: /^Christmas presents/ })).toBeAttached();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    ),
  ).toBe(true);
});
