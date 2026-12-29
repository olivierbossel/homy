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
  await dialog.getByLabel("Password").fill("cake4all");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  const made = dialog.getByTestId("contact-links").getByRole("listitem");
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
  await expect(visitor.getByRole("heading", { name: "School, Club" })).toBeVisible();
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
