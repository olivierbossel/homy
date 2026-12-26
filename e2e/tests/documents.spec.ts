import { api, household, signedIn, upload } from "./helpers";
import { expect, test } from "./test";

/** A long lease: `résiliation` only appears in its last paragraph. */
const lease = `${"Le présent contrat règle la location de l'appartement et de ses annexes. ".repeat(
  40,
)}\n\nEn cas de résiliation, le préavis est de trois mois pour la fin d'un trimestre.`;

async function indexed(token: string, q: string, total: number) {
  await expect
    .poll(
      async () => (await api("GET", `/api/documents?q=${encodeURIComponent(q)}`, token)).json.total,
      {
        timeout: 15_000,
      },
    )
    .toBe(total);
}

test("search finds words deep inside documents and shows the passage", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  let r = await upload(
    "/api/documents",
    owner.token,
    { name: "bail.txt", type: "text/plain", bytes: lease },
    { space: "family", tags: "logement" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  r = await upload(
    "/api/documents",
    ana.token,
    { name: "journal.txt", type: "text/plain", bytes: "La cachette est sous le parquet." },
    { space: "mine" },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  await indexed(owner.token, "résiliation", 1);
  await indexed(ana.token, "cachette", 1);

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  const search = page.getByPlaceholder("Search documents, words inside them, tags…");
  await search.fill("résiliation");
  const row = page.getByRole("button", { name: /^bail/ });
  await expect(row).toBeVisible();
  await expect(row.locator("mark")).toHaveText("résiliation");
  await expect(row).toContainText("préavis est de trois mois");

  // Another adult's private document never shows up, not even its passage.
  await search.fill("cachette");
  await expect(page.getByText("No documents match.")).toBeVisible();

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/documents");
  await anaPage.getByPlaceholder("Search documents, words inside them, tags…").fill("cachet");
  const mine = anaPage.getByRole("button", { name: /^journal/ });
  await expect(mine.locator("mark")).toHaveText("cachette");
});

test("rename, merge and remove tags across documents", async ({ browser }) => {
  const { owner } = await household([]);
  for (const [name, tags] of [
    ["a.txt", "impots, 2026"],
    ["b.txt", "impôts"],
    ["c.txt", "impots"],
  ]) {
    const r = await upload(
      "/api/documents",
      owner.token,
      { name, type: "text/plain", bytes: "x" },
      { space: "family", tags },
    );
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }

  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  await page.getByRole("button", { name: "Manage tags" }).click();
  const dialog = page.getByRole("dialog", { name: "Manage tags" });
  const impots = dialog.getByRole("listitem").filter({ hasText: "#impots" });
  await expect(impots).toContainText("2 documents");
  await impots.getByRole("button", { name: "Rename" }).click();
  await dialog.getByLabel("Tag name").fill("impôts");
  await expect(dialog.getByText("#impots will be merged into #impôts.")).toBeVisible();
  await dialog.getByRole("button", { name: "Merge" }).click();
  await expect(dialog.getByLabel("Tag name")).toHaveCount(0);
  await expect(dialog.getByRole("listitem").filter({ hasText: "#impôts" })).toContainText(
    "3 documents",
  );
  await expect(dialog.getByRole("listitem").filter({ hasText: "#impots" })).toHaveCount(0);

  await dialog.getByRole("button", { name: "Remove #2026" }).click();
  await expect(dialog.getByText("Remove #2026 from 1 document? The document stays.")).toBeVisible();
  await dialog.getByRole("button", { name: "Remove", exact: true }).click();
  await expect(dialog.getByRole("listitem").filter({ hasText: "#2026" })).toHaveCount(0);

  const tags = (await api("GET", "/api/tags", owner.token)).json;
  expect(tags).toEqual([{ tag: "impôts", count: 3 }]);
});

test("a document is found by what it is about, in another language", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana" }]);
  const [ana] = members;
  for (const [token, name, space, bytes] of [
    [owner.token, "octavia.txt", "family", "Skoda, première mise en circulation 2019."],
    [owner.token, "liste.txt", "family", "Farine, sucre, oeufs."],
    [ana.token, "rex.txt", "mine", "Chien, né en 2020."],
  ]) {
    const r = await upload("/api/documents", token, { name, type: "text/plain", bytes }, { space });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
  }
  await indexed(owner.token, "car", 1);
  await indexed(ana.token, "dog", 1);

  // With the keyboard, by a word that is not in it.
  const page = await signedIn(browser, owner);
  await page.goto("/documents");
  const search = page.getByPlaceholder("Search documents, words inside them, tags…");
  await search.focus();
  await page.keyboard.type("car");
  await expect(page.getByRole("button", { name: /^octavia/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^liste/ })).toHaveCount(0);

  // Another member's private document stays theirs, whatever it is about.
  await search.fill("dog");
  await expect(page.getByText("No documents match.")).toBeVisible();
});
