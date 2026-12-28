import { api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

test("add a contact, find it, open it, edit it and delete it", async ({ browser }) => {
  const { owner } = await household();
  // Someone else in the book, so the search has something to leave out.
  expect(
    (
      await api("POST", "/api/contacts", owner.token, {
        name: "Garage Moser",
        kind: "organization",
        phones: ["+41 21 555 00 11"],
      })
    ).status,
  ).toBe(201);

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await expect(page.getByText("1 contact", { exact: true })).toBeVisible();

  // Add.
  await page.getByRole("button", { name: "New contact" }).click();
  const sheet = page.getByRole("dialog");
  await sheet.getByRole("button", { name: "More name fields" }).click();
  await sheet.getByLabel("Prefix").fill("Dr.");
  await sheet.getByLabel("First name", { exact: true }).fill("Anna");
  await sheet.getByLabel("Last name", { exact: true }).fill("Weber");
  await sheet.getByLabel("Organisation").fill("Cabinet Weber");
  await sheet.getByRole("button", { name: "Add phone" }).click();
  await sheet.getByLabel("Phone numbers 1", { exact: true }).fill("+41 79 123 45 67");
  await sheet.getByRole("button", { name: "Add email" }).click();
  await sheet.getByLabel("Emails 1", { exact: true }).fill("anna.weber@example.org");
  await sheet.getByLabel("Groups").fill("doctor, kids");
  await sheet.getByRole("button", { name: "Add contact" }).click();

  // Saving opens the contact's card.
  await expect(sheet.getByRole("heading", { name: "Dr. Anna Weber" })).toBeVisible();
  await expect(sheet.getByText("Cabinet Weber")).toBeVisible();
  await expect(sheet.getByRole("link", { name: "Call" })).toHaveAttribute(
    "href",
    "tel:+41791234567",
  );
  await expect(sheet.getByRole("link", { name: "anna.weber@example.org" })).toBeVisible();
  await expect(sheet.getByText("doctor", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();
  // The count is under the title.
  await expect(page.locator("main header").first().getByText("2 contacts")).toBeVisible();

  // Search by name, by email, and with no match.
  const search = page.getByRole("textbox", { name: "Search name, email, phone…" });
  await search.fill("weber");
  await expect(page.getByRole("button", { name: /^Dr\. Anna Weber/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Garage Moser/ })).toHaveCount(0);
  await search.fill("anna.weber@");
  await expect(page.getByRole("button", { name: /^Dr\. Anna Weber/ })).toBeVisible();
  await search.fill("plumber");
  await expect(page.getByText("No contact matches “plumber”.")).toBeVisible();
  await search.fill("Weber");

  // Open and edit.
  await page.getByRole("button", { name: /^Dr\. Anna Weber/ }).click();
  await sheet.getByRole("button", { name: "Edit" }).click();
  await expect(sheet.getByLabel("Last name", { exact: true })).toHaveValue("Weber");
  await sheet.getByLabel("Last name", { exact: true }).fill("Weber-Keller");
  await sheet.getByRole("button", { name: "Add address" }).click();
  await sheet.getByLabel("Addresses 1: Street").fill("Rue du Lac 4");
  await sheet.getByLabel("Postcode").fill("1007");
  await sheet.getByLabel("City").fill("Lausanne");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(sheet.getByRole("heading", { name: "Dr. Anna Weber-Keller" })).toBeVisible();
  await expect(sheet.getByText("1007 Lausanne")).toBeVisible();
  await expect(sheet.getByRole("link", { name: "Open map" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: /^Dr\. Anna Weber-Keller/ })).toBeVisible();

  // Delete after confirming.
  await page.getByRole("button", { name: /^Dr\. Anna Weber-Keller/ }).click();
  await sheet.getByRole("button", { name: "Edit" }).click();
  await sheet.getByRole("button", { name: "Delete" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete “Dr. Anna Weber-Keller”?" });
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(confirm).toBeHidden();
  await expect(page.getByText("No contact matches “Weber”.")).toBeVisible();
  await search.fill("");
  await expect(page.getByText("1 contact", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Garage Moser/ })).toBeVisible();
});

test("a contact one member adds to the Family book is everyone's", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const anaPage = await signedIn(browser, members[0]);
  await anaPage.goto("/contacts");
  await anaPage.getByRole("button", { name: "New contact" }).click();
  await anaPage.getByRole("dialog").getByLabel("Type").click();
  await anaPage.getByRole("option", { name: "Organisation" }).click();
  await anaPage.getByRole("dialog").getByLabel("Name", { exact: true }).fill("École du Parc");
  await anaPage.getByRole("dialog").getByRole("combobox", { name: "Address book" }).click();
  await anaPage.getByRole("option", { name: "Family" }).click();
  await anaPage.getByRole("dialog").getByRole("button", { name: "Add contact" }).click();
  await expect(anaPage.getByRole("heading", { name: "École du Parc" })).toBeVisible();

  const page = await signedIn(browser, owner);
  await page.goto("/contacts");
  await page.getByRole("textbox", { name: "Search name, email, phone…" }).fill("parc");
  await expect(page.getByRole("button", { name: /^École du Parc/ })).toBeVisible();
});
