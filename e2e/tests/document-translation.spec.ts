import { aiUse, api, fakeOllama, household, signedIn, upload } from "./helpers";
import { expect, type Page, test } from "./test";

const FRENCH = "Chère Madame Keller, l'examen a lieu le 3 mars.";

async function letter(token: string) {
  const r = await upload(
    "/api/documents",
    token,
    {
      name: "schule.txt",
      type: "text/plain",
      bytes: "Sehr geehrte Frau Keller, die Prüfung ist am 3. März.",
    },
    { space: "family" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  await expect
    .poll(async () => (await api("GET", `/api/documents/${r.json.id}`, token)).json.status, {
      timeout: 15_000,
    })
    .toBe("indexed");
}

async function translateWith(token: string, url: string) {
  const p = await api("POST", "/api/ai/providers", token, {
    kind: "ollama",
    base_url: url,
    model: "test",
  });
  const r = await api("PUT", "/api/ai/capabilities/translation", token, {
    source: "provider",
    provider_id: p.json.id,
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
}

const section = (page: Page) => page.getByRole("region", { name: "Translation", exact: true });
const text = (page: Page, language: string) =>
  page.getByRole("region", { name: `Translation: ${language}` });

test("translate a letter with the keyboard, and another member reads it", async ({ browser }) => {
  const ollama = await fakeOllama(FRENCH);
  try {
    const { owner, members } = await household([{ name: "Ana" }]);
    await translateWith(owner.token, ollama.url);
    await letter(owner.token);

    const page = await signedIn(browser, owner);
    await page.goto("/documents");
    await page.getByRole("button", { name: /^schule/ }).focus();
    await page.keyboard.press("Enter");
    // The member's language is offered first; they pick another.
    const language = section(page).getByRole("combobox", { name: "Translate to" });
    await expect(language).toHaveText("English");
    await language.focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("option", { name: "English" })).toBeFocused();
    await page.keyboard.type("Fre");
    await expect(page.getByRole("option", { name: "French" })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(language).toHaveText("French");
    // The list gives focus back as it closes: only then move on.
    await expect(page.getByRole("listbox")).toHaveCount(0);
    await expect(language).toBeFocused();
    await section(page).getByRole("button", { name: "Translate", exact: true }).focus();
    await page.keyboard.press("Enter");
    await expect(text(page, "French")).toHaveText(FRENCH);
    await expect(section(page)).toContainText("the original is what counts");

    // It stays beside the document, for whoever sees it.
    const ana = await signedIn(browser, members[0]);
    await ana.goto("/documents");
    await ana.getByRole("button", { name: /^schule/ }).dblclick();
    await expect(text(ana, "French")).toHaveText(FRENCH);
    await section(ana).getByRole("button", { name: "Delete the translation" }).click();
    await expect(text(ana, "French")).toHaveCount(0);
    await expect(
      section(ana).getByRole("button", { name: "Translate", exact: true }),
    ).toBeVisible();
  } finally {
    ollama.close();
  }
});

test("translate from the document's menu", async ({ browser }) => {
  const ollama = await fakeOllama("Dear Mrs Keller, the exam is on 3 March.");
  try {
    const { owner } = await household();
    await translateWith(owner.token, ollama.url);
    await letter(owner.token);
    const page = await signedIn(browser, owner);
    await page.goto("/documents");
    await page.getByRole("button", { name: /^schule/ }).click({ button: "right" });
    await page.getByRole("menuitem", { name: "Translate" }).click();
    await expect(text(page, "English")).toContainText("the exam is on 3 March");
  } finally {
    ollama.close();
  }
});

test("translation that isn't set up says who can do it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  await letter(owner.token);

  const ana = await signedIn(browser, members[0]);
  await ana.goto("/documents");
  await ana.getByRole("button", { name: /^schule/ }).dblclick();
  const button = section(ana).getByRole("button", { name: "Translate", exact: true });
  // Nothing about it until someone asks.
  await expect(button).toBeVisible();
  await expect(section(ana)).not.toContainText("set up");
  await button.click();
  await expect(section(ana)).toContainText("The household's owner or an admin can do it.");
  await expect(section(ana).getByRole("link")).toHaveCount(0);

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await page.getByRole("button", { name: /^schule/ }).dblclick();
  await section(page).getByRole("button", { name: "Translate", exact: true }).click();
  await section(page).getByRole("link", { name: "Choose what translates" }).click();
  await expect(aiUse(page, "Translation").place("Off")).toBeChecked();
  await expect(aiUse(page, "Translation").place("Without AI")).toHaveCount(0);
});
