import { API_URL, api, household, pageOption, png, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const row = (page: Page, name: string) =>
  page.getByTestId("book-row").filter({ hasText: new RegExp(`^${name}`) });

const contact = (page: Page, name: string) =>
  page.getByRole("button", { name: new RegExp(`^${name}`) });

async function newBook(page: Page, name: string, family: boolean) {
  await page.getByRole("button", { name: "New address book" }).click();
  const dialog = page.getByRole("dialog", { name: "New address book" });
  await dialog.getByLabel("Name").fill(name);
  if (family) await dialog.getByRole("button", { name: "Family" }).click();
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(dialog).toBeHidden();
  await expect(row(page, name)).toBeVisible();
}

test("the owner adds Family address books, members add their own", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(row(page, "Family")).toBeVisible();
  await newBook(page, "School", true);

  // Ana sees School, can't make a Family book, and makes her own.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/contacts");
  await expect(row(anaPage, "School")).toBeVisible();
  await anaPage.getByRole("button", { name: "New address book" }).click();
  const dialog = anaPage.getByRole("dialog", { name: "New address book" });
  await expect(
    dialog.getByText("Only the owner and admins change Family address books."),
  ).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Family" })).toHaveCount(0);
  await dialog.getByLabel("Name").fill("Work");
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(row(anaPage, "Work")).toBeVisible();

  // She adds a contact to School and one to Work.
  for (const [name, book] of [
    ["Mme Rochat", "School"],
    ["Paul Favre", "Work"],
  ]) {
    await anaPage.getByRole("button", { name: "New contact" }).click();
    const sheet = anaPage.getByRole("dialog");
    await sheet.getByRole("combobox", { name: "Address book" }).click();
    await anaPage.getByRole("option", { name: book }).click();
    const [given, family] = name.split(" ");
    await sheet.getByLabel("First name", { exact: true }).fill(given);
    await sheet.getByLabel("Last name", { exact: true }).fill(family);
    await sheet.getByRole("button", { name: "Add contact" }).click();
    await expect(sheet.getByRole("heading", { name })).toBeVisible();
    await anaPage.keyboard.press("Escape");
  }
  await expect(contact(anaPage, "Paul Favre")).toBeVisible();

  // The owner sees the School contact, not Ana's own book or what is in it.
  await page.reload();
  await expect(contact(page, "Mme Rochat")).toBeVisible();
  await expect(contact(page, "Paul Favre")).toHaveCount(0);
  await expect(row(page, "Work")).toHaveCount(0);

  // Ana can't change School's settings; she hides it, for her only.
  await row(anaPage, "School").getByRole("button", { name: "More actions: School" }).click();
  await anaPage.getByRole("menuitem", { name: "Settings" }).click();
  const settings = anaPage.getByRole("dialog", { name: "School" });
  await expect(settings.getByLabel("Name")).toBeDisabled();
  await expect(settings.getByRole("button", { name: "Delete address book" })).toHaveCount(0);
  await settings.getByRole("button", { name: "Hide" }).click();
  await anaPage.keyboard.press("Escape");
  await expect(contact(anaPage, "Mme Rochat")).toHaveCount(0);
  await page.reload();
  await expect(contact(page, "Mme Rochat")).toBeVisible();
  // Clicking the book shows it again.
  await row(anaPage, "School").getByRole("button", { name: "School: hidden" }).click();
  await expect(contact(anaPage, "Mme Rochat")).toBeVisible();
});

test("a contact with a photo and labeled details", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await page.getByRole("button", { name: "New contact" }).click();
  const sheet = page.getByRole("dialog");
  await sheet.locator('input[type="file"]').setInputFiles({
    name: "lea.png",
    mimeType: "image/png",
    buffer: Buffer.from(png(200, 120)),
  });
  await expect(sheet.getByRole("button", { name: "Change photo" })).toBeVisible();
  await sheet.getByLabel("First name", { exact: true }).fill("Léa");
  await sheet.getByLabel("Last name", { exact: true }).fill("Morel");
  await sheet.getByRole("button", { name: "Add phone" }).click();
  await sheet.getByLabel("Phone numbers 1", { exact: true }).fill("+41 79 000 11 22");
  await sheet.getByRole("button", { name: "Add phone" }).click();
  await sheet.getByLabel("Phone numbers 2: Label").click();
  await page.getByRole("option", { name: "Work", exact: true }).click();
  await sheet.getByLabel("Phone numbers 2", { exact: true }).fill("+41 21 000 33 44");
  await sheet.getByRole("button", { name: "Add profile" }).click();
  await sheet.getByLabel("Messaging and social 1", { exact: true }).fill("leamorel");
  await sheet.getByRole("button", { name: "Add contact" }).click();

  await expect(sheet.getByRole("heading", { name: "Léa Morel" })).toBeVisible();
  await expect(sheet.getByText("Mobile", { exact: true })).toBeVisible();
  await expect(sheet.getByText("Work", { exact: true })).toBeVisible();
  await expect(sheet.locator('img[src^="blob:"]').first()).toBeVisible();

  const list = await api("GET", "/api/contacts", owner.token);
  const lea = list.json.find((c: { name: string }) => c.name === "Léa Morel");
  expect(lea.photo_etag).toBeTruthy();
  expect(lea.phones).toEqual([
    { label: "mobile", value: "+41 79 000 11 22" },
    { label: "work", value: "+41 21 000 33 44" },
  ]);
  const photo = await fetch(`${API_URL}/api/contacts/${lea.id}/photo`, {
    headers: { authorization: `Bearer ${owner.token}` },
  });
  expect(photo.headers.get("content-type")).toBe("image/jpeg");
});

test("the context menu moves, shares and merges contacts", async ({ browser }) => {
  const { owner } = await household();
  const books = await api("POST", "/api/contact-books", owner.token, {
    name: "Club",
    space: "family",
  });
  expect(books.status).toBe(201);
  for (const body of [
    { name: "Marc Dubois", emails: ["marc@example.org"] },
    { name: "Marc Dubois", phones: ["+41 79 555 66 77"], emails: ["marc@example.org"] },
    { name: "Coach Jaccard", phones: ["+41 79 111 22 33"] },
  ]) {
    expect((await api("POST", "/api/contacts", owner.token, body)).status).toBe(201);
  }

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");

  // Move the coach to Club through the right-click menu.
  await contact(page, "Coach Jaccard").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to" }).click();
  await page.getByRole("menuitem", { name: "Club" }).click();
  await expect(page.getByText("Moved to Club")).toBeVisible();
  await row(page, "Club").getByRole("button", { name: "More actions: Club" }).click();
  await page.getByRole("menuitem", { name: "Show only this book" }).click();
  await expect(page.getByText("Only Club")).toBeVisible();
  await expect(contact(page, "Coach Jaccard")).toBeVisible();
  await expect(contact(page, "Marc Dubois")).toHaveCount(0);
  await page.getByRole("button", { name: "Show all books" }).click();

  // Share: a QR code and a .vcf.
  await page.getByRole("button", { name: "More actions: Coach Jaccard" }).click();
  await page.getByRole("menuitem", { name: "Share…" }).click();
  const share = page.getByRole("dialog", { name: "Share “Coach Jaccard”" });
  await share.getByRole("tab", { name: "As a contact card" }).click();
  await expect(share.getByRole("img", { name: "QR code with this contact" })).toBeVisible({
    timeout: 15_000,
  });
  const download = page.waitForEvent("download");
  await share.getByRole("button", { name: "Download .vcf" }).click();
  expect((await download).suggestedFilename()).toMatch(/\.vcf$/);
  await page.keyboard.press("Escape");

  // Merge the two Marcs.
  await expect(contact(page, "Marc Dubois")).toHaveCount(2);
  await pageOption(page, "Duplicates");
  const dups = page.getByRole("dialog", { name: "Duplicates" });
  await dups.getByRole("button", { name: "Merge 2 contacts" }).click();
  await expect(page.getByText("Merged into Marc Dubois")).toBeVisible();
  await expect(dups.getByText("No duplicates found.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(contact(page, "Marc Dubois")).toHaveCount(1);
  const list = await api("GET", "/api/contacts?q=marc", owner.token);
  expect(list.json).toHaveLength(1);
  expect(list.json[0].phones[0].value).toBe("+41 79 555 66 77");
});

test("a book's settings set what agents may do with it", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await newBook(page, "Health", false);
  await row(page, "Health").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Settings" }).click();
  const sheet = page.getByRole("dialog", { name: "Health" });
  await sheet.getByRole("combobox", { name: "Assistant access" }).click();
  await page.getByRole("option", { name: "None: agents don't see it" }).click();
  await expect(page.getByText("Saved").first()).toBeVisible();
  const books = await api("GET", "/api/contact-books", owner.token);
  expect(books.json.find((b: { name: string }) => b.name === "Health").agent_access).toBe("none");

  // The default book can't be deleted; Health can.
  await page.keyboard.press("Escape");
  await row(page, "Family").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Delete address book" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await row(page, "Health").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete address book" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete “Health”?" });
  await confirm.getByRole("button", { name: "Delete address book" }).click();
  await expect(row(page, "Health")).toHaveCount(0);
});

test("contacts on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  await api("POST", "/api/contacts", owner.token, { name: "Garage Moser", kind: "organization" });
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(contact(page, "Garage Moser")).toBeVisible();
  await expect(row(page, "Family")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  expect(overflow).toBe(false);
});

test("contacts wear their book's color, and the panel groups books by space", async ({
  browser,
}) => {
  const { owner } = await household();
  for (const [name, space] of [
    ["Zoé Martin", "family"],
    ["Paul Favre", "mine"],
  ])
    expect((await api("POST", "/api/contacts", owner.token, { name, space })).status).toBe(201);
  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  const main = page.getByRole("main");
  await expect(main.getByRole("list", { name: "Mine" }).getByTestId("book-row")).toHaveText(
    /^Personal/,
  );
  await expect(main.getByRole("list", { name: "Family" }).getByTestId("book-row")).toHaveCount(1);
  const zoe = main.getByRole("button", { name: /^Zoé Martin.*Family/ });
  const paul = main.getByRole("button", { name: /^Paul Favre.*Mine/ });
  await expect(zoe.locator("[data-color-square]")).toHaveCount(1);
  await expect(paul.locator("[data-color-square]")).toHaveCount(1);
  // Only the Family contact has a space's icon.
  await expect(zoe.locator("[data-space-icon=users]")).toBeVisible();
  await expect(paul.locator("[data-space-icon]")).toHaveCount(0);

  await page.getByRole("button", { name: "New address book" }).click();
  const dialog = page.getByRole("dialog", { name: "New address book" });
  await expect(
    dialog.getByRole("group", { name: "Color" }).locator('[aria-pressed="true"]'),
  ).toHaveAttribute("aria-label", "Teal");
});

test("Copy to and Move to tell books with the same name apart by their space", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léa Keller", child: true }]);
  const [lea] = members;
  // Each one's own book is called Personal; it is made the first time they look.
  for (const m of [owner, lea])
    expect((await api("GET", "/api/contact-books", m.token)).status).toBe(200);
  const made = await api("POST", "/api/contacts", owner.token, {
    name: "Dr Rochat",
    space: "family",
  });
  expect(made.status).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  const books = page.getByRole("menuitem", { name: "Personal", exact: true });
  await contact(page, "Dr Rochat").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to" }).click();
  await expect(books).toHaveCount(2);
  await expect(books.nth(0)).toHaveAccessibleDescription("Mine");
  await expect(books.nth(1)).toHaveAccessibleDescription("Léa’s space");
  await expect(page.getByRole("menu").getByText("Léa’s space", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);

  // With the keyboard, from the "…" button: a copy in Léa's book.
  // The mouse is still where it chose "Move to": the next menu opens under it, and would follow it.
  await page.mouse.move(0, 0);
  await page.getByRole("button", { name: "More actions: Dr Rochat" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Copy to" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(books.nth(0)).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(books.nth(1)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Copied to Personal")).toBeVisible();
  // One copy, in her book and not in the owner's.
  const inOwnBook = async (token: string) =>
    (await api("GET", "/api/contact-books", token)).json.find(
      (b: { name: string }) => b.name === "Personal",
    ).count;
  expect(await inOwnBook(lea.token)).toBe(1);
  const seen = (await api("GET", "/api/contact-books", owner.token)).json
    .filter((b: { name: string }) => b.name === "Personal")
    .map((b: { count: number }) => b.count);
  expect(seen.sort()).toEqual([0, 1]);
});
