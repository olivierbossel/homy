import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn, upload } from "./helpers";

async function put(token: string, folder: string, name: string, bytes: string) {
  const r = await upload(
    "/api/files/upload",
    token,
    { name, type: "text/plain", bytes },
    { path: folder, relative: name },
  );
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

const option = (page: Page, name: string) =>
  page.getByTestId("files-pane-1").getByRole("option", { name: new RegExp(`^${name}`) });

test("share a folder with a password, open it without an account, then stop it", async ({
  browser,
}) => {
  test.setTimeout(60_000);
  const { owner } = await household([]);
  const mk = await api("POST", "/api/files/folders", owner.token, {
    parent: "shared/Files",
    name: "Wedding",
  });
  expect(mk.status, JSON.stringify(mk.json)).toBe(201);
  await put(owner.token, "shared/Files/Wedding", "menu.txt", "soup, cake");
  await put(owner.token, "shared/Files", "private.txt", "not shared");

  const page = await signedIn(browser, owner);
  await page.goto("/files?path=shared/Files");
  await option(page, "Wedding").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Share link…" }).click();
  const dialog = page.getByRole("dialog", { name: "Share “Wedding”" });
  await dialog.getByLabel("Password").fill("cake4all");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByTestId("share-links").getByText("Active")).toBeVisible();
  await expect(dialog.getByLabel("With a password")).toBeVisible();
  await page.keyboard.press("Escape");

  const links = await api("GET", "/api/files/shares", owner.token);
  const token = links.json[0].token as string;

  // A visitor, with no account.
  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/s/${token}`);
  await expect(visitor.getByText("This link is protected.", { exact: false })).toBeVisible();
  await visitor.getByLabel("Password").fill("wrong");
  await visitor.getByRole("button", { name: "Open" }).click();
  await expect(visitor.getByText("That's not the password.")).toBeVisible();
  await visitor.getByLabel("Password").fill("cake4all");
  await visitor.getByRole("button", { name: "Open" }).click();
  const items = visitor.getByTestId("shared-items");
  await expect(items.getByText("menu.txt")).toBeVisible();
  await expect(visitor.getByText("private.txt")).toHaveCount(0);
  await expect(visitor.getByRole("link", { name: "Download as ZIP" })).toBeVisible();
  await items.getByText("menu.txt").click();
  await expect(visitor.getByText("soup, cake")).toBeVisible();

  // The link in Settings: its view counted, then stopped.
  await page.goto("/settings/links");
  const row = page.getByTestId("settings-links").getByRole("listitem").first();
  await expect(row.getByText("Wedding", { exact: true })).toBeVisible();
  await expect(row.getByText("1 view")).toBeVisible();
  await row.getByRole("button", { name: "Stop" }).click();
  await expect(row.getByText("Stopped")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();
});

test("a child's link waits until a guardian approves it", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Leo", child: true }]);
  const [leo] = members;
  if (!leo) throw new Error("no member");
  await put(owner.token, "shared/Files", "chores.txt", "dishes");

  const kid = await signedIn(browser, leo);
  await kid.goto("/files?path=shared/Files");
  await option(kid, "chores\\.txt").click({ button: "right" });
  await kid.getByRole("menuitem", { name: "Share link…" }).click();
  const dialog = kid.getByRole("dialog");
  await dialog.getByRole("button", { name: "Create and copy link" }).click();
  await expect(dialog.getByText("Waiting for approval")).toBeVisible();
  await expect(dialog.getByText("A guardian has to approve this link")).toBeVisible();
  const mine = await api("GET", "/api/files/shares", leo.token);
  const token = mine.json[0].token as string;

  const visitor = await (await browser.newContext()).newPage();
  await visitor.goto(`/s/${token}`);
  await expect(visitor.getByText("This link doesn't work")).toBeVisible();

  const page = await signedIn(browser, owner);
  await page.goto("/settings/links");
  await page.getByLabel("Everyone's links").click();
  const row = page.getByTestId("settings-links").getByRole("listitem").first();
  await expect(row.getByText("by Leo")).toBeVisible();
  await row.getByRole("button", { name: "Approve" }).click();
  await expect(row.getByText("Active")).toBeVisible();
  await visitor.reload();
  await expect(visitor.getByRole("heading", { name: "chores.txt" })).toBeVisible();
  await expect(visitor.getByText("dishes")).toBeVisible();
});
