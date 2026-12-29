import { addFiles, api, household, pageOption, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

const letter =
  "Madame, Monsieur, veuillez trouver ci-joint votre décompte annuel et les informations utiles.";

async function add(token: string, name: string, fields: Record<string, string> = {}) {
  const r = await upload(
    "/api/documents",
    token,
    { name, type: "text/plain", bytes: `${letter} ${name}` },
    { space: "family", ...fields },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  return r.json as { id: string };
}

/** Wait until the server has read (and filed) a document. */
async function indexed(token: string, id: string) {
  await expect
    .poll(async () => (await api("GET", `/api/documents/${id}`, token)).json.status, {
      timeout: 15_000,
    })
    .toBe("indexed");
}

const tree = (page: Page) => page.getByRole("navigation", { name: "Folders" });

test("documents file themselves by type, and a member undoes or moves them", async ({
  browser,
}) => {
  const { owner } = await household([]);
  const tax = await add(owner.token, "impots.txt", { kind: "tax" });
  const bill = await add(owner.token, "facture.txt", { kind: "invoice" });
  await indexed(owner.token, tax.id);
  await indexed(owner.token, bill.id);

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  // The tree holds the folders Homy made; opening one lists what it holds.
  await tree(page).getByRole("button", { name: "Show folders in Finance" }).click();
  await tree(page).getByRole("button", { name: "Show folders in Taxes" }).click();
  await tree(page).getByRole("button", { name: /^2026/ }).click();
  await expect(page.getByRole("button", { name: /^impots/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^facture/ })).toHaveCount(0);

  // The sheet says where it went, and Undo takes it out for good.
  await page.getByRole("button", { name: /^impots/ }).dblclick();
  const sheet = page.getByRole("dialog", { name: "impots" });
  await expect(sheet.getByText("Filed in Finance/Taxes/2026")).toBeVisible();
  await sheet.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Taken out of Finance/Taxes/2026")).toBeVisible();
  await expect(sheet.getByText("Filed in Finance/Taxes/2026")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: /^impots/ })).toHaveCount(0);

  // Right click a document to move it into another folder.
  await tree(page).getByRole("button", { name: "All documents" }).click();
  await page.getByRole("button", { name: /^impots/ }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to" }).click();
  await page.getByRole("menuitem", { name: "Bills/2026" }).click();
  await expect(page.getByText("Moved to Bills/2026")).toBeVisible();
  const doc = await api("GET", `/api/documents/${tax.id}`, owner.token);
  expect(doc.json.auto_filed).toBe(false);

  // Or drag it onto a folder of the tree.
  await page
    .getByRole("button", { name: /^facture/ })
    .dragTo(tree(page).getByRole("button", { name: /^Finance/ }));
  await expect(page.getByText("Moved to Finance")).toBeVisible();

  // The same actions behind the row's "…" button, for the keyboard.
  await page.getByRole("button", { name: "Actions for facture" }).click();
  await page.getByRole("menuitem", { name: "Remove from folder" }).click();
  await expect(page.getByText("Removed from its folder")).toBeVisible();

  // An identical upload says so.
  await addFiles(page, {
    name: "facture-copie.txt",
    mimeType: "text/plain",
    buffer: Buffer.from(`${letter} facture.txt`),
  });
  await expect(page.getByText("“facture” is already in Documents")).toBeVisible();
});

test("the household's filing settings are for admins; each member keeps their own view", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;

  // The owner switches filing to years only and files what was left unfiled.
  await api("PUT", "/api/documents/settings", owner.token, {
    ...(await api("GET", "/api/documents/settings", owner.token)).json,
    filing: { preset: "off", rules: {}, create_folders: true, language: "en" },
  });
  const later = await add(owner.token, "later.txt", { kind: "letter" });
  await indexed(owner.token, later.id);

  const page = await signedIn(browser, owner);
  await page.goto("/household/documents");
  const settings = page.locator("section", {
    has: page.getByRole("heading", { level: 2, name: "Documents" }),
  });
  await settings.getByRole("combobox", { name: "Organise documents" }).click();
  await page.getByRole("option", { name: "By year only" }).click();
  await expect(page.getByText("Documents settings saved")).toBeVisible();
  await settings.getByRole("button", { name: "File unfiled documents" }).click();
  await expect(page.getByText("1 document filed")).toBeVisible();
  await page.goto("/documents");
  await expect(tree(page).getByRole("button", { name: /^2026/ })).toBeVisible();

  // The household's Documents settings are not Ana's, and the server agrees.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/household/documents");
  await expect(anaPage).toHaveURL(/\/household\/general$/);
  const r = await api("PUT", "/api/documents/settings", ana.token, {
    ...(await api("GET", "/api/documents/settings", ana.token)).json,
    warn_duplicates: false,
  });
  expect(r.status).toBe(403);

  // Her own preferences, from the Options menu: no folder tree, and her chat documents wait in her Inbox.
  await anaPage.goto("/documents");
  await pageOption(anaPage, "Documents settings");
  await expect(anaPage).toHaveURL(/\/settings\/documents$/);
  const anaSettings = anaPage.locator("section", {
    has: anaPage.getByRole("heading", { level: 2, name: "Documents" }),
  });
  await anaSettings.getByRole("switch", { name: "Show the folder tree" }).click();
  await expect(anaPage.getByText("Preferences saved")).toBeVisible();
  await anaSettings.getByRole("combobox", { name: "Documents I send to the assistant" }).click();
  // The first change's "Preferences saved" may still show: wait for this one's answer.
  const saved = anaPage.waitForResponse(
    (r) => r.request().method() === "PUT" && r.url().endsWith("/api/documents/preferences"),
  );
  await anaPage.getByRole("option", { name: "Always wait in my Inbox" }).click();
  expect((await saved).status()).toBe(200);
  await anaPage.goto("/documents");
  await expect(tree(anaPage)).toHaveCount(0);
  await expect(anaPage.getByRole("button", { name: "Folders" })).toBeVisible();
  const prefs = await api("GET", "/api/documents/preferences", ana.token);
  expect(prefs.json).toMatchObject({ show_folders: false, chat_filing: "review" });
  // The owner's are untouched.
  await expect(tree(page)).toBeVisible();
});

test("a folder rule's tokens are picked from a list", async ({ browser }) => {
  const { owner } = await household([]);
  const page = await signedIn(browser, owner);
  await page.goto("/household/documents");
  await page.getByText("Folder for each type").click();
  const field = page.getByRole("combobox", { name: "Folder for Contract" });
  const options = page.getByRole("listbox", { name: "Tokens" }).getByRole("option");
  const rules = async () =>
    (await api("GET", "/api/documents/settings", owner.token)).json.filing.rules;

  // "{" lists every token; typing on filters them, and Enter writes the one left.
  await field.click();
  await page.keyboard.type("Contrats/{");
  await expect(options).toHaveCount(3);
  await page.keyboard.type("ye");
  await expect(options).toHaveText(["{year}Year of the document"]);
  await page.keyboard.press("Enter");
  await expect(field).toHaveValue("Contrats/{year}");
  await expect(options).toHaveCount(0);

  // The member goes on typing; labels match too, the arrows move, a click picks.
  await page.keyboard.type("/{sent");
  await expect(options).toHaveText(["{issuer}Who sent it"]);
  for (let i = 0; i < 4; i++) await page.keyboard.press("Backspace");
  await expect(options).toHaveCount(3);
  await page.keyboard.press("ArrowDown");
  await expect(options.nth(1)).toHaveAttribute("aria-selected", "true");
  await options.nth(2).click();
  await expect(field).toHaveValue("Contrats/{year}/{issuer}");
  await expect(field).toBeFocused();
  // Nothing is saved until the member leaves the field.
  expect(await rules()).toEqual({});
  await field.blur();
  await expect(page.getByText("Documents settings saved")).toBeVisible();
  expect(await rules()).toEqual({ contract: "Contrats/{year}/{issuer}" });

  // Escape closes the list and keeps the text; an unknown token says so.
  const invoice = page.getByRole("combobox", { name: "Folder for Invoice" });
  await invoice.click();
  await page.keyboard.type("Factures/{mon");
  await expect(page.getByText("No matching token")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByText("No matching token")).toHaveCount(0);
  await expect(invoice).toHaveValue("Factures/{mon");
  await expect(invoice).toBeFocused();
});

test("on a phone a button lists a folder rule's tokens @mobile", async ({ browser }) => {
  const { owner } = await household([]);
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/household/documents");
  await page.getByText("Folder for each type").click();
  const field = page.getByRole("combobox", { name: "Folder for Contract" });
  await field.fill("Contrats/");
  await field.locator("..").getByRole("button", { name: "Insert a token" }).click();
  await page.getByRole("option", { name: "{person}" }).click();
  await expect(field).toHaveValue("Contrats/{person}");
  await expect(field).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Documents settings saved")).toBeVisible();
  const saved = await api("GET", "/api/documents/settings", owner.token);
  expect(saved.json.filing.rules).toEqual({ contract: "Contrats/{person}" });
});

test("on a phone the folders open in a sheet @mobile", async ({ browser }) => {
  const { owner } = await household([]);
  const tax = await add(owner.token, "impots.txt", { kind: "tax" });
  await indexed(owner.token, tax.id);
  const page = await signedIn(browser, owner, { viewport: { width: 390, height: 844 } });
  await page.goto("/documents");
  await expect(tree(page)).toBeHidden();
  await page.getByRole("button", { name: "Folders" }).click();
  const sheet = page.getByRole("dialog", { name: "Folders" });
  await sheet.getByRole("button", { name: "Show folders in Finance" }).click();
  await sheet.getByRole("button", { name: /^Taxes/ }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByRole("button", { name: /^Folders: .*Taxes$/ })).toHaveText("Taxes");

  // The folder's actions are behind its "…", and the cross goes back to every document.
  await page.getByRole("button", { name: /^Folders: / }).click();
  await sheet.getByRole("button", { name: "Actions for Taxes" }).click();
  await expect(page.getByRole("menuitem", { name: "Rename" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menuitem")).toHaveCount(0);
  await expect(sheet).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sheet).toBeHidden();
  await page.getByRole("button", { name: "Show all documents" }).click();
  await expect(page.getByRole("button", { name: "Folders", exact: true })).toBeFocused();
});
