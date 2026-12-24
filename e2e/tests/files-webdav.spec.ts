import { expect, test } from "@playwright/test";
import { API_URL, household, signedIn } from "./helpers";

test("connect a computer: an app password mounts Files over WebDAV", async ({ browser }) => {
  const { owner } = await household([]);
  const page = await signedIn(browser, owner);
  await page.goto("/files");
  await page.getByRole("button", { name: "Connect a computer" }).click();
  const dialog = page.getByRole("dialog", { name: "Connect a computer" });
  await expect(dialog.getByText(/\/dav\/files\/$/)).toBeVisible();
  await expect(dialog.getByText(owner.email)).toBeVisible();
  await dialog.getByLabel("New app password for").fill("Laptop");
  await dialog.getByRole("button", { name: "Create password" }).click();
  await expect(dialog.getByText("Copy this password now")).toBeVisible();
  const secret = (await dialog.locator("code").last().textContent()) ?? "";
  expect(secret.length).toBeGreaterThan(10);
  await expect(
    dialog.getByRole("list", { name: "App passwords" }).getByText("Laptop"),
  ).toBeVisible();

  // The computer signs in with it and lists the household's files.
  const auth = `Basic ${Buffer.from(`${owner.email}:${secret}`).toString("base64")}`;
  const r = await fetch(`${API_URL}/dav/files/shared/`, {
    method: "PROPFIND",
    headers: { authorization: auth, depth: "1" },
  });
  expect(r.status).toBe(207);
  expect(await r.text()).toContain("<D:displayname>Files</D:displayname>");
  const put = await fetch(`${API_URL}/dav/files/shared/Files/from-laptop.txt`, {
    method: "PUT",
    headers: { authorization: auth },
    body: "hello from the laptop",
  });
  expect(put.status).toBe(201);
  await page.keyboard.press("Escape");
  await page.goto("/files?path=shared/Files");
  await expect(
    page.getByTestId("files-pane-1").getByRole("option", { name: /^from-laptop\.txt/ }),
  ).toBeVisible();
});
