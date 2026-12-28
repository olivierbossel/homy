import { api, household, type Member, signedIn, textPdf, upload } from "./helpers";
import { current, option, palette, start, type } from "./palette";
import { expect, type Page, test } from "./test";

/** Adding in one line, and acting on what is found, from the command palette. */

async function made(path: string, m: Member, body: object) {
  const r = await api("POST", path, m.token, body);
  expect(r.status, `${path} ${JSON.stringify(r.json)}`).toBeLessThan(300);
  return r.json;
}
const items = async (m: Member) => {
  const lists = (await api("GET", "/api/shopping/lists", m.token)).json;
  const r = await api("GET", `/api/shopping/lists/${lists[0].id}/items`, m.token);
  return (r.json as { name: string }[]).map((i) => i.name);
};
const events = async (m: Member, q: string) =>
  (await api("GET", `/api/events/search?q=${q}`, m.token)).json;
/** ⌘Enter on the row Enter would open. */
async function actions(page: Page, text: string, row: string) {
  await expect(palette(page)).toHaveCount(0);
  await type(page, text);
  await expect(current(page)).toContainText(row);
  await page.keyboard.press("ControlOrMeta+Enter");
}

test("adds to the shopping list in one line, and takes it back", async ({ browser }) => {
  const { owner } = await household();
  await made("/api/shopping/lists", owner, { name: "Groceries" });
  const page = await start(browser, owner);
  await type(page, "add oat milk");
  await expect(current(page)).toContainText("Add to the list: oat milk");
  await expect(current(page)).toContainText("Groceries");
  await page.keyboard.press("Enter");
  await expect(page.getByText(/^Added “oat milk”/i)).toBeVisible();
  // Nobody left the page they were on.
  await expect(page).toHaveURL(/\/$/);
  await expect.poll(() => items(owner)).toHaveLength(1);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(() => items(owner)).toHaveLength(0);
});

test("adds an event in one line, says when, and opens it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Lea" }]);
  const page = await start(browser, owner, "/contacts");
  await type(page, "dentist tomorrow 14:30");
  await expect(current(page)).toContainText("New event: Dentist");
  const day = new Date(Date.now() + 86_400_000);
  await expect(current(page)).toContainText(String(day.getDate()));
  await expect(current(page)).toContainText("02:30 PM – 03:30 PM");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Added “Dentist”.")).toBeVisible();
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page).toHaveURL(/\/calendar/);
  await expect(page.getByRole("dialog").getByText("Dentist").first()).toBeVisible();
  // It is the member's own.
  expect(await events(owner, "dentist")).toHaveLength(1);
  expect(await events(members[0] as Member, "dentist")).toHaveLength(0);
});

test("adds in French, and only in the apps that are on", async ({ browser }) => {
  const { owner } = await household([], ["calendar"]);
  const page = await signedIn(browser, owner, { language: "fr" });
  await page.goto("/");
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  const dialog = page.getByRole("dialog", { name: "Recherche et commandes" });
  await page.keyboard.press("ControlOrMeta+k");
  await expect(dialog.getByRole("combobox")).toBeFocused();
  await page.keyboard.type("ajoute du lait");
  await expect(dialog.getByRole("option", { name: /Demander à Homy|lait/ })).toHaveCount(1);
  await dialog.getByRole("combobox").fill("dentiste demain à 14h30");
  await expect(
    dialog.getByRole("option", { name: /^Nouvel événement : Dentiste.*14:30/ }),
  ).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByText("« Dentiste » ajouté.")).toBeVisible();
  expect(await events(owner, "dentiste")).toHaveLength(1);
});

test("acts on what it finds, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  await made("/api/invoices", owner, {
    payee: "Swisscom",
    amount_minor: 8950,
    currency: "CHF",
    due_date: "2030-01-05",
  });
  await made("/api/contacts", owner, {
    name: "Marc Dubois",
    phones: [{ label: "mobile", value: "+41 79 123 45 67" }],
  });
  await made("/api/chores", owner, { title: "Water plants", repeats: "daily" });
  const page = await start(browser, owner);

  // Esc and Backspace go back to the results.
  await actions(page, "swisscom", "Swisscom");
  await expect(current(page)).toHaveText("Mark paid");
  await page.keyboard.press("Escape");
  await expect(current(page)).toContainText("Swisscom");
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(current(page)).toHaveText("Mark paid");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Marked as paid")).toBeVisible();
  const bills = await api("GET", "/api/invoices?status=paid", owner.token);
  expect(bills.json.items).toHaveLength(1);

  await actions(page, "marc dub", "Marc Dubois");
  for (const name of ["Call", "Copy +41 79 123 45 67"])
    await expect(option(page, name)).toBeVisible();
  await expect(option(page, /delete/i)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  await actions(page, "water pl", "Water plants");
  await page.keyboard.press("Enter");
  await expect(page.getByText("“Water plants” is done.")).toBeVisible();
});

test("right click offers the same actions", async ({ browser }) => {
  const { owner } = await household();
  const list = await made("/api/shopping/lists", owner, { name: "Groceries" });
  await made(`/api/shopping/lists/${list.id}/items`, owner, { text: "Butter" });
  const page = await start(browser, owner);
  await type(page, "butter");
  await option(page, /^Butter/i).click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Open" })).toBeVisible();
  await page.getByRole("menuitem", { name: "Mark as bought" }).click();
  await expect(palette(page)).toHaveCount(0);
  await expect(page.getByText(/Butter” is bought\./i)).toBeVisible();
});

test("downloads a document and opens its sharing window", async ({ browser }) => {
  const { owner } = await household([{ name: "Lea" }]);
  const pdf = { name: "lease.pdf", type: "application/pdf", bytes: textPdf(["Lease"]) };
  const doc = await upload("/api/documents", owner.token, pdf, { title: "Flat lease" });
  expect(doc.status, JSON.stringify(doc.json)).toBeLessThan(300);
  const page = await start(browser, owner);
  await actions(page, "flat lease", "Flat lease");
  await expect(current(page)).toHaveText("Download");
  const saved = page.waitForEvent("download");
  await page.keyboard.press("Enter");
  expect((await saved).suggestedFilename()).toBe("lease.pdf");

  await actions(page, "flat lease", "Flat lease");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(palette(page)).toHaveCount(0);
  await expect(page.getByRole("dialog")).toContainText("Flat lease");
});
