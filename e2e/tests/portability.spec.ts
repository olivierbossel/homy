import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { api, household, signedIn, upload } from "./helpers";

test("Léa exports her data and brings it into the household she starts", async ({ browser }) => {
  const { members } = await household([{ name: "Marc Keller" }, { name: "Léa Keller" }]);
  const lea = members[1];
  const list = await api("POST", "/api/shopping/lists", lea.token, { name: "Flat", space: "mine" });
  for (const text of ["Kettle", "Lamp"])
    await api("POST", `/api/shopping/lists/${list.json.id}/items`, lea.token, { text });
  const doc = await upload(
    "/api/documents",
    lea.token,
    { name: "lease.txt", type: "text/plain", bytes: "the lease of my flat" },
    { space: "mine" },
  );
  expect(doc.status).toBe(201);

  // Léa, a member, exports what's hers from Settings → Your data.
  const page = await signedIn(browser, lea);
  await page.goto("/settings/data");
  await expect(page.getByRole("heading", { name: "Export your data" })).toBeVisible();
  // A member imports into her own space only: no choice of where it goes.
  await expect(page.getByLabel("Where it goes")).toHaveCount(0);
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const exports = page.getByRole("list", { name: "Your exports" });
  const download = exports.getByRole("link", { name: "Download" });
  await expect(download).toBeVisible({ timeout: 30_000 });
  const saving = page.waitForEvent("download");
  await download.click();
  const file = await (await saving).path();
  const archive = await readFile(file);
  expect(archive.subarray(0, 2).toString()).toBe("PK");

  // She starts her own household and imports it as Family.
  const { owner: home } = await household();
  const homePage = await signedIn(browser, home);
  await homePage.goto("/settings/data");
  await homePage.getByLabel("Where it goes").click();
  await homePage.getByRole("option", { name: "Family" }).click();
  await homePage
    .getByLabel("Choose a .homy file")
    .setInputFiles({ name: "lea.homy", mimeType: "application/zip", buffer: archive });
  await homePage.getByRole("button", { name: "Import", exact: true }).click();
  const imports = homePage.getByRole("list", { name: "Your imports" });
  await expect(imports.getByText(/2 list items/)).toBeVisible({ timeout: 30_000 });
  await expect(imports.getByText(/1 document/)).toBeVisible();

  await homePage.goto("/shopping");
  await expect(homePage.getByText("Flat").first()).toBeVisible();
  const docs = await api("GET", "/api/documents", home.token);
  expect(JSON.stringify(docs.json)).toContain("lease");

  // Léa deletes her export from its menu.
  await exports.getByRole("button", { name: /what’s mine/ }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByText("Export deleted")).toBeVisible();
  await expect(exports).toHaveCount(0);
});

test("the owner exports what a former member left", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Marc Keller" }]);
  const [dad] = members;
  await api("POST", "/api/shopping/lists", dad.token, { name: "Tools", space: "mine" });
  const r = await api("DELETE", `/api/households/current/members/${dad.id}`, owner.token);
  expect(r.status).toBeLessThan(300);

  const page = await signedIn(browser, owner);
  await page.goto("/household/members");
  const former = page.getByText(/Marc Keller · 1 item/);
  await expect(former).toBeVisible();
  await former.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Export for them" }).click();
  await expect(page.getByText(/Preparing Marc Keller’s export/)).toBeVisible();

  await page.goto("/settings/data");
  await expect(
    page.getByRole("list", { name: "Your exports" }).getByRole("link", { name: "Download" }),
  ).toBeVisible({ timeout: 30_000 });
});
