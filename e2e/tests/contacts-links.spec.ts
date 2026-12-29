import { readFileSync } from "node:fs";
import { api, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

type Member = Parameters<typeof signedIn>[1];

async function book(owner: Member, name: string, space: string) {
  const r = await api("POST", "/api/contact-books", owner.token, { name, space });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json.id as string;
}

async function contact(owner: Member, address_book_id: string, fields: object) {
  const r = await api("POST", "/api/contacts", owner.token, { address_book_id, ...fields });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const row = (page: Page, name: string) =>
  page.getByTestId("book-row").filter({ hasText: new RegExp(`^${name}`) });

test("share two address books by one link, open it without an account, then stop it", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const school = await book(owner, "School", "family");
  const club = await book(owner, "Club", "mine");
  const other = await book(owner, "Doctors", "mine");
  await contact(owner, school, {
    name: "Léa Morel",
    notes: "Owes us a cake",
    phones: [{ label: "mobile", value: "+41 79 000 11 22" }],
  });
  await contact(owner, club, { name: "Paul Favre" });
  await contact(owner, other, { name: "Dr Rochat" });

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  // From the menu of a book, which is picked; the second one by keyboard.
  await row(page, "School").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Share by link…" }).click();
  const dialog = page.getByRole("dialog", { name: "Share address books" });
  await expect(dialog.getByRole("checkbox", { name: "School" })).toBeChecked();
  await dialog.getByRole("checkbox", { name: "Club" }).focus();
  await page.keyboard.press("Space");
  await expect(dialog.getByRole("checkbox", { name: "Club" })).toBeChecked();
  await dialog.getByLabel("Name of the link").fill("Class parents");
  await dialog.getByLabel("Password").fill("cake4all");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  const made = dialog.getByTestId("contact-links").getByRole("listitem");
  await expect(made.getByText("Class parents")).toBeVisible();
  await expect(made.getByText("School, Club")).toBeVisible();
  await expect(made.getByText("Active")).toBeVisible();
  await expect(made.getByLabel("With a password")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();

  const links = await api("GET", "/api/contact-shares", owner.token);
  const token = links.json[0].token as string;

  // A visitor, with no account.
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/c/${token}`);
  await expect(visitor.getByText("This link is protected.", { exact: false })).toBeVisible();
  await expect(visitor.getByText("School")).toHaveCount(0);
  await visitor.getByLabel("Password").fill("wrong");
  await visitor.getByRole("button", { name: "Open" }).click();
  await expect(visitor.getByText("That's not the password.")).toBeVisible();
  await visitor.getByLabel("Password").fill("cake4all");
  await visitor.getByRole("button", { name: "Open" }).click();
  await expect(visitor.getByRole("heading", { name: "Class parents" })).toBeVisible();
  const list = visitor.getByTestId("shared-contacts");
  await expect(list.getByRole("button")).toHaveCount(2);
  await expect(visitor.getByText("Dr Rochat")).toHaveCount(0);

  // One book, then a search.
  await visitor.getByRole("combobox", { name: "Address book" }).click();
  await visitor.getByRole("option", { name: "Club" }).click();
  await expect(list.getByRole("button")).toHaveText([/Paul Favre/]);
  await visitor.getByRole("combobox", { name: "Address book" }).click();
  await visitor.getByRole("option", { name: "All address books" }).click();
  await visitor.getByRole("searchbox", { name: "Search" }).fill("lea");
  await expect(list.getByRole("button")).toHaveCount(1);
  await list.getByRole("button", { name: "Léa Morel" }).press("Enter");
  const card = visitor.getByRole("dialog", { name: "Léa Morel" });
  await expect(card.getByRole("link", { name: "+41 79 000 11 22" })).toBeVisible();
  await expect(card.getByText("Owes us a cake")).toHaveCount(0);
  const download = visitor.waitForEvent("download");
  await card.getByRole("link", { name: "Save contact" }).click();
  const file = readFileSync(await (await download).path(), "utf8");
  expect(file).toContain("FN:Léa Morel");
  expect(file).not.toContain("cake");

  // In Settings: its view counted, then stopped.
  await page.goto("/settings/links");
  const line = page.getByTestId("contact-links").getByRole("listitem").first();
  await expect(line.getByText("School, Club")).toBeVisible();
  await expect(line.getByText("1 view")).toBeVisible();
  await line.getByRole("button", { name: "Stop" }).click();
  await expect(line.getByText("Stopped")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();
});

test("a child's link to address books waits until a guardian approves it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo", child: true }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  await contact(owner, await book(owner, "School", "family"), { name: "Léa Morel" });

  const kid = await signedIn(browser, leo);
  await kid.goto("/contacts");
  await row(kid, "School").getByRole("button", { name: "More actions: School" }).click();
  await kid.getByRole("menuitem", { name: "Share by link…" }).click();
  const dialog = kid.getByRole("dialog");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByText("Waiting for approval")).toBeVisible();
  const mine = await api("GET", "/api/contact-shares", leo.token);
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/c/${mine.json[0].token}`);
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();

  const page = await signedIn(browser, owner);
  await page.goto("/settings/links");
  await page.getByLabel("Everyone's links").click();
  const line = page.getByTestId("contact-links").getByRole("listitem").first();
  await expect(line.getByText("by Leo")).toBeVisible();
  await line.getByRole("button", { name: "Approve" }).click();
  await expect(line.getByText("Active")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByRole("button", { name: "Léa Morel" })).toBeVisible();
});

test("visitors add, change and delete contacts only when the link lets them", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const school = await book(owner, "School", "family");
  await contact(owner, school, {
    given_name: "Léa",
    family_name: "Morel",
    notes: "Owes us a cake",
    tags: ["parents"],
  });
  await contact(owner, school, { given_name: "Paul", family_name: "Favre" });

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  const dialog = page.getByRole("dialog", { name: "Share address books" });
  const make = async () => {
    await row(page, "School").click({ button: "right" });
    await page.getByRole("menuitem", { name: "Share by link…" }).click();
  };
  const option = dialog.getByRole("switch", { name: "Allow to edit contacts" });

  // Off at first: this link only shows.
  await make();
  await expect(option).not.toBeChecked();
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  const made = dialog.getByTestId("contact-links").getByRole("listitem");
  await expect(made).toHaveCount(1);
  await expect(made.getByText("People can make changes")).toHaveCount(0);
  // Turned on for the next one, by keyboard.
  await option.focus();
  await page.keyboard.press("Space");
  await expect(option).toBeChecked();
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(made).toHaveCount(2);
  await expect(made.getByText("People can make changes")).toHaveCount(1);
  // The next time the dialog opens, it is off again.
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await make();
  await expect(option).not.toBeChecked();

  const links = (await api("GET", "/api/contact-shares", owner.token)).json as {
    token: string;
    allow_edit: boolean;
  }[];
  const tokenOf = (edit: boolean) => links.find((l) => l.allow_edit === edit)?.token;
  const visitor = await (await browser.newContext()).newPage();
  const list = visitor.getByTestId("shared-contacts");

  // The one that only shows.
  await visitor.goto(`/c/${tokenOf(false)}`);
  await list.getByRole("button", { name: "Léa Morel" }).click();
  const card = visitor.getByRole("dialog", { name: "Léa Morel" });
  await expect(card.getByRole("link", { name: "Save contact" })).toBeVisible();
  await expect(card.getByRole("button", { name: "Edit" })).toHaveCount(0);
  await expect(visitor.getByRole("button", { name: "New contact" })).toHaveCount(0);

  // The other one: add, with the keyboard alone.
  await visitor.goto(`/c/${tokenOf(true)}`);
  await visitor.getByRole("button", { name: "New contact" }).press("Enter");
  const form = visitor.getByRole("dialog", { name: "New contact" });
  await expect(form.getByLabel("First name")).toBeFocused();
  await visitor.keyboard.type("Nina");
  await visitor.keyboard.press("Tab");
  await visitor.keyboard.type("Rey");
  // Nothing of the household's own.
  await expect(form.getByLabel("Notes")).toHaveCount(0);
  await expect(form.getByLabel("Groups")).toHaveCount(0);
  await visitor.keyboard.press("Enter");
  await expect(visitor.getByRole("dialog", { name: "Nina Rey" })).toBeVisible();
  await visitor.keyboard.press("Escape");
  await expect(list.getByRole("button")).toHaveCount(3);

  // Change, from the contact.
  await list.getByRole("button", { name: "Léa Morel" }).click();
  await card.getByRole("button", { name: "Edit" }).click();
  await card.getByRole("button", { name: "Add phone", exact: false }).click();
  await card.getByLabel("Phone numbers 1", { exact: true }).fill("+41 79 000 11 22");
  await card.getByRole("button", { name: "Save" }).click();
  await expect(card.getByRole("link", { name: "+41 79 000 11 22" })).toBeVisible();
  await visitor.keyboard.press("Escape");

  // Delete, from the context menu, once asked.
  await list.getByRole("button", { name: "Paul Favre" }).click({ button: "right" });
  await visitor.getByRole("menuitem", { name: "Delete" }).click();
  await visitor
    .getByRole("dialog", { name: "Delete “Paul Favre”?" })
    .getByRole("button", { name: "Delete" })
    .click();
  await expect(list.getByRole("button")).toHaveText([/Léa Morel/, /Nina Rey/]);

  // The household has the changes, and kept what the visitor didn't see.
  const all = (await api("GET", `/api/contacts?address_book_id=${school}`, owner.token)).json;
  expect(all.map((c: { name: string }) => c.name)).toEqual(["Léa Morel", "Nina Rey"]);
  expect(all[0]).toMatchObject({ notes: "Owes us a cake", tags: ["parents"] });
  expect(all[0].phones[0].value).toBe("+41 79 000 11 22");
});
