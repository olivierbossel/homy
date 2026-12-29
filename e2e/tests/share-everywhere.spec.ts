import { api, household, pageOption, signedIn, toggleSpace, upload } from "./helpers";
import { expect, type Page, test } from "./test";

const shareWindow = (page: Page) => page.getByTestId("share-window");

/** In the Share window, "In Homy": only these people. */
async function shareWith(page: Page, name: string) {
  const dialog = shareWindow(page);
  await dialog.getByRole("button", { name: /Some people/ }).click();
  await dialog.getByLabel(name).check();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(`Now visible to ${name.split(" ")[0]}`)).toBeVisible();
  await expect(dialog).toBeHidden();
}

/** The open menu's last entries: sharing is always just above what deletes. */
async function sharingComesLast(page: Page) {
  const names = await page.getByRole("menu").getByRole("menuitem").allInnerTexts();
  const at = names.indexOf("Share…");
  expect(at, names.join(", ")).toBeGreaterThanOrEqual(0);
  for (const after of names.slice(at + 1))
    expect(after, names.join(", ")).toMatch(
      /^(Space: |Share with the family|Make private|Delete|Move to Trash)/,
    );
}

test("one contact and one event are shared with one person", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad, lea] = members;
  const at = new Date();
  at.setHours(12, 0, 0, 0);
  const contact = (await api("POST", "/api/contacts", mom.token, { name: "Notary", space: "mine" }))
    .json;
  const event = (
    await api("POST", "/api/events", mom.token, {
      title: "Signing",
      starts_at: at.toISOString(),
      space: "mine",
    })
  ).json;
  const page = await signedIn(browser, mom);

  await page.goto("/contacts");
  await page.getByRole("button", { name: "More actions: Notary" }).click();
  await sharingComesLast(page);
  await page.getByRole("menuitem", { name: "Share…" }).click();
  await shareWith(page, "Marc Keller");
  expect((await api("GET", `/api/contacts/${contact.id}`, dad.token)).status).toBe(200);
  expect((await api("GET", `/api/contacts/${contact.id}`, lea.token)).status).toBe(404);

  // The event from its window, with the keyboard.
  await page.goto("/calendar");
  await page
    .getByRole("button", { name: /Signing/ })
    .last()
    .click();
  await page.getByRole("button", { name: "Actions for Signing" }).focus();
  await page.keyboard.press("Enter");
  await sharingComesLast(page);
  await page.keyboard.press("End");
  await expect(page.getByRole("menuitem", { name: "Share…" })).toBeFocused();
  await page.keyboard.press("Enter");
  await shareWith(page, "Marc Keller");
  expect((await api("GET", `/api/events/${event.id}`, dad.token)).status).toBe(200);
  expect((await api("GET", `/api/events/${event.id}`, lea.token)).status).toBe(404);
});

test("a member's own calendar and address book are shared in Homy", async ({ browser }) => {
  const { owner: mom, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  const page = await signedIn(browser, mom);

  // From the row of the calendar: her default one, which a new one replaces.
  await page.goto("/calendar");
  const rows = page.getByTestId("calendar-row");
  await rows.filter({ hasText: /^Personal/ }).click({ button: "right" });
  await sharingComesLast(page);
  await page.getByRole("menuitem", { name: "Share…" }).click();
  await expect(shareWindow(page).getByRole("tab", { name: "In Homy" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(shareWindow(page).getByText(/gets a new, empty one/)).toBeVisible();
  await shareWith(page, "Marc Keller");
  const names = (await api("GET", "/api/calendars", dad.token)).json.map(
    (c: { name: string }) => c.name,
  );
  expect(names.filter((n: string) => n === "Personal")).toHaveLength(2);

  // From the page's menu: pick the book first.
  await page.goto("/contacts");
  await pageOption(page, "Share…");
  const dialog = shareWindow(page);
  await expect(dialog.getByText("Who can see “Personal”?")).toBeVisible();
  await dialog.getByRole("combobox", { name: "Address book" }).click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(dialog.getByText("Who can see “Family”?")).toBeVisible();
  await page.keyboard.press("Escape");

  // Marc manages no Family book: he sees who has it, and can't change it.
  const theirs = await signedIn(browser, dad);
  await theirs.goto("/contacts");
  await theirs.getByRole("button", { name: "More actions: Family" }).click();
  await theirs.getByRole("menuitem", { name: "Share…" }).click();
  await expect(shareWindow(theirs).getByText(/but not change who sees it/)).toBeVisible();
  await expect(shareWindow(theirs).getByRole("button", { name: "Save" })).toHaveCount(0);
});

test("a file goes to the people it is shared with", async ({ browser }) => {
  const { owner: mom, members } = await household([
    { name: "Marc Keller" },
    { name: "Léa Keller" },
  ]);
  const [dad] = members;
  const mine = (await api("GET", "/api/spaces", mom.token)).json.find(
    (s: { kind: string }) => s.kind === "personal",
  ).folder;
  const r = await upload(
    "/api/files/upload",
    mom.token,
    { name: "plan.txt", type: "text/plain", bytes: Buffer.from("plan") },
    { path: `${mine}/Files`, relative: "plan.txt" },
  );
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);

  const page = await signedIn(browser, mom);
  await page.goto(`/files?path=${encodeURIComponent(`${mine}/Files`)}`);
  await page.getByText("plan.txt").first().click({ button: "right" });
  await sharingComesLast(page);
  await page.getByRole("menuitem", { name: "Share…" }).click();
  await shareWith(page, "Marc Keller");
  await expect(page.getByText("plan.txt")).toHaveCount(0);

  const theirs = await signedIn(browser, dad);
  const space = (await api("GET", "/api/spaces", dad.token)).json.find(
    (s: { kind: string }) => s.kind === "shared",
  );
  await theirs.goto("/files");
  await toggleSpace(theirs, new RegExp(`^${space.name}`));
  await theirs.goto(`/files?path=${encodeURIComponent(`${space.folder}/Files`)}`);
  await expect(theirs.getByText("plan.txt").first()).toBeVisible();
});
