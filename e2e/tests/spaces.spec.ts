import { expect, test } from "@playwright/test";
import { api, household, signedIn, upload } from "./helpers";

const text = (name: string, body: string) => ({ name, type: "text/plain", bytes: body });

test("private documents: mine, family, and a child's for the guardian", async ({ browser }) => {
  const { owner, members } = await household([
    { name: "Ana Keller" },
    { name: "Léo Keller", child: true },
  ]);
  const [ana, leo] = members;
  await upload("/api/documents", owner.token, text("Wifi password.txt", "wifi"), {
    space: "family",
  });
  await upload("/api/documents", leo.token, text("Drawing.txt", "drawing"), { space: "mine" });

  // Ana uploads into her own space from the Mine filter.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/documents");
  await anaPage.getByRole("tab", { name: "Mine" }).click();
  await anaPage.locator("input[type=file][multiple]:not([accept])").setInputFiles({
    name: "Journal.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("dear diary"),
  });
  await expect(anaPage.getByText("Journal")).toBeVisible();
  await expect(anaPage.getByRole("img", { name: "Private" })).toBeVisible();

  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/documents");
  await expect(ownerPage.getByText("Wifi password")).toBeVisible();
  await expect(ownerPage.getByRole("img", { name: "Private to Léo Keller" })).toBeVisible();
  await expect(ownerPage.getByText("Journal")).toHaveCount(0);
});

test("an upload over the storage quota is refused with a clear message", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await api("PATCH", `/api/households/current/members/${ana.id}/policy`, owner.token, {
    storage_quota_bytes: 10,
  });
  const page = await signedIn(browser, ana);
  await page.goto("/documents");
  await page.getByRole("tab", { name: "Mine" }).click();
  await page.locator("input[type=file][multiple]:not([accept])").setInputFiles({
    name: "big.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("x".repeat(100)),
  });
  await expect(page.getByText(/Your storage is full/)).toBeVisible();
});

test("a private event is only in its owner's calendar", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const page = await signedIn(browser, ana);
  await page.goto("/calendar");
  // The empty calendar has a second "New event" button; use the header one.
  await page.getByRole("button", { name: "New event" }).first().click();
  await page.getByLabel("Title").fill("Therapy");
  await page.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Personal" }).click();
  await expect(page.getByText("Only you can see it.")).toBeVisible();
  await page.getByRole("button", { name: "Add event" }).click();
  await expect(page.getByText("Therapy").filter({ visible: true }).first()).toBeVisible();

  const ownerPage = await signedIn(browser, owner);
  await ownerPage.goto("/calendar");
  await expect(ownerPage.getByRole("heading", { name: /\d{4}/ })).toBeVisible();
  await expect(ownerPage.getByText("Therapy")).toHaveCount(0);
});

test("the owner sees storage by space, sizes only", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await upload("/api/documents", members[0].token, text("a.txt", "hello"), { space: "mine" });
  const page = await signedIn(browser, owner);
  await page.goto("/settings?tab=members");
  await expect(page.getByText("Storage by space")).toBeVisible();
  await expect(page.getByText("Ana Keller").last()).toBeVisible();
});
