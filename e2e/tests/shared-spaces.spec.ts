import { api, household, signedIn, toggleSpace } from "./helpers";
import { expect, type Page, test } from "./test";

/** The menu a right click opened. */
const menu = (page: Page) => page.getByRole("menu");

test("a gift list shared by Mom and Léa stays hidden from Dad", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  await api("POST", "/api/shopping/lists", mom.token, { name: "Groceries", space: "family" });
  await api("POST", "/api/shopping/lists", mom.token, { name: "Gifts for Dad", space: "family" });

  // Mom shares the gift list with Léa only, from its context menu.
  const momPage = await signedIn(browser, mom);
  await momPage.goto("/shopping");
  await momPage.getByRole("button", { name: "Gifts for Dad" }).click({ button: "right" });
  await menu(momPage).getByRole("menuitem", { name: "Share…" }).click();
  const dialog = momPage.getByRole("dialog");
  await expect(dialog.getByText("Who can see “Gifts for Dad”?")).toBeVisible();
  // The only way to share a list: no tabs.
  await expect(dialog.getByRole("tab")).toHaveCount(0);
  await dialog.getByRole("button", { name: /Some people/ }).click();
  await dialog.getByLabel("Léa Keller").check();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(momPage.getByText("Now visible to Léa")).toBeVisible();
  await expect(
    momPage.getByRole("img", { name: "Léa & Nora · Shared with Léa Keller, Nora Keller" }),
  ).toBeVisible();

  // Léa sees it and adds an idea; Dad doesn't know it exists.
  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/shopping");
  // The space Mom made is there to select; until then its list stays out.
  await expect(leaPage.getByRole("heading", { name: "Groceries" })).toBeVisible();
  await expect(leaPage.getByText("Gifts for Dad")).toHaveCount(0);
  await toggleSpace(leaPage, /^Léa & Nora/);
  await leaPage.getByRole("button", { name: /Gifts for Dad/ }).click();
  await expect(leaPage.getByRole("heading", { name: "Gifts for Dad" })).toBeVisible();
  await leaPage.getByRole("textbox", { name: "Add" }).fill("Watch");
  await leaPage.getByRole("button", { name: "Add", exact: true }).click();
  await expect(leaPage.getByText("Watch")).toBeVisible();

  const dadPage = await signedIn(browser, dad);
  await dadPage.goto("/shopping");
  // Only Groceries is left for him, so it shows alone, without the list switcher.
  await expect(dadPage.getByRole("heading", { name: "Groceries" })).toBeVisible();
  await expect(dadPage.getByText("Gifts for Dad")).toHaveCount(0);
  await dadPage.goto("/settings/spaces");
  await expect(dadPage.getByText("No shared spaces yet.", { exact: false })).toBeVisible();

  // After the birthday, Mom gives it back to everyone; Dad sees it.
  await momPage.getByRole("button", { name: /Gifts for Dad/ }).click({ button: "right" });
  await menu(momPage).getByRole("menuitem", { name: "Share…" }).click();
  await momPage
    .getByRole("dialog")
    .getByRole("button", { name: /^Spaces/ })
    .click();
  await momPage.getByRole("dialog").getByRole("checkbox", { name: "Family" }).check();
  await momPage.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(momPage.getByText("Now visible to Everyone")).toBeVisible();
  await dadPage.goto("/shopping");
  await expect(dadPage.getByRole("button", { name: /Gifts for Dad/ })).toBeVisible();
});

test("a list is shared with one space, then with several", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
    { name: "Tom Keller" },
  ]);
  const [dad, lea, tom] = members;
  for (const [name, who] of [
    ["Parents", dad],
    ["Garden", lea],
  ] as const) {
    const body = { name, members: [{ user_id: who?.id, role: "edit" }] };
    expect((await api("POST", "/api/spaces", mom.token, body)).status).toBeLessThan(300);
  }
  await api("POST", "/api/shopping/lists", mom.token, { name: "Groceries" });
  const list = (await api("POST", "/api/shopping/lists", mom.token, { name: "Tools" })).json;
  /** Whether each of the others sees the list. */
  const seen = () =>
    Promise.all(
      [dad, lea, tom].map(
        async (m) =>
          (await api("GET", `/api/shopping/lists/${list.id}/items`, m?.token)).status === 200,
      ),
    );

  const page = await signedIn(browser, mom);
  await page.goto("/shopping");
  const dialog = page.getByRole("dialog");
  const share = async () => {
    await page.getByRole("button", { name: /^Tools/ }).click({ button: "right" });
    await menu(page).getByRole("menuitem", { name: "Share…" }).click();
  };
  await share();
  await expect(dialog.getByRole("button", { name: /^Only me/, pressed: true })).toBeVisible();
  // With the keyboard: nothing is picked for the member.
  await dialog.getByRole("button", { name: /^Spaces/ }).focus();
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("button", { name: "Save" })).toBeDisabled();
  await dialog.getByRole("checkbox", { name: "Parents" }).focus();
  await page.keyboard.press("Space");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Now visible to Parents")).toBeVisible();
  await expect(dialog).toBeHidden();
  expect(await seen()).toEqual([true, false, false]);

  // It opens on the space it is in, and takes a second one.
  await toggleSpace(page, /^Parents/);
  await share();
  await expect(dialog.getByRole("checkbox", { name: "Parents" })).toBeChecked();
  await dialog.getByRole("checkbox", { name: "Garden" }).check();
  await expect(dialog.getByText(/for everyone in those you picked: /)).toBeVisible();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(/^Now visible to (Parents, Garden|Garden, Parents)$/)).toBeVisible();
  expect(await seen()).toEqual([true, true, false]);
});

test("a shared space is renamed and made read-only for one person", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [, lea] = members;
  const space = (await api("POST", "/api/spaces/for", mom.token, { members: [lea.id] })).json;
  const ideas = (
    await api("POST", "/api/shopping/lists", mom.token, { name: "Ideas", space: space.id })
  ).json;

  const momPage = await signedIn(browser, mom);
  await momPage.goto("/settings/spaces");
  const card = momPage.getByRole("listitem").filter({ hasText: "1 item" }).first();
  await card.getByRole("button", { name: /^Léa/ }).first().click();
  await momPage.getByRole("menuitem", { name: "Rename" }).click();
  await momPage.getByLabel("Name", { exact: true }).fill("Gift ideas");
  await momPage.getByRole("button", { name: "Save" }).click();
  await expect(momPage.getByText("Renamed")).toBeVisible();
  await expect(momPage.getByRole("main").getByText("Gift ideas")).toBeVisible();
  await momPage.getByRole("combobox", { name: "Léa Keller" }).click();
  await momPage.getByRole("option", { name: "Can only look" }).click();

  const leaPage = await signedIn(browser, lea);
  await leaPage.goto("/settings/spaces");
  await expect(leaPage.getByRole("main").getByText("Gift ideas")).toBeVisible();
  await expect(leaPage.getByText(/You can only look at this space/)).toBeVisible();
  await expect
    .poll(async () => {
      return (
        await api("POST", `/api/shopping/lists/${ideas.id}/items`, lea.token, { text: "pen" })
      ).status;
    })
    .toBe(403);
});

test("a private bill stays with its member", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  const page = await signedIn(browser, mom);
  await page.goto("/invoices");
  await page.getByRole("button", { name: "New bill" }).click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Payee").fill("Jeweller");
  await sheet.getByLabel("Amount").fill("120");
  await sheet.getByRole("button", { name: "Mine" }).click();
  await sheet.getByRole("button", { name: "Add bill" }).click();
  await expect(page.getByText("Jeweller")).toBeVisible();
  await expect(page.getByRole("img", { name: "Mine · Only you can see it." })).toBeVisible();
  const seen = (await api("GET", "/api/invoices", dad.token)).json;
  const items = seen.items ?? seen;
  expect(items.map((i: { payee: string }) => i.payee)).not.toContain("Jeweller");
});
