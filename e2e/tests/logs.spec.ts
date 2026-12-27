import { api, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const entries = (page: Page) =>
  page.getByRole("list", { name: "Logs", exact: true }).getByRole("listitem");

/** Entries are written in the background, within a second or so. */
async function logged(token: string, query: string, count: number) {
  await expect
    .poll(async () => (await api("GET", `/api/logs?${query}`, token)).json.entries.length, {
      timeout: 10_000,
    })
    .toBeGreaterThanOrEqual(count);
}

test("the owner finds a failure, follows its action and copies it for an agent", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await api("POST", "/api/shopping/lists", owner.token, { name: "Groceries", space: "family" });
  await api("POST", "/api/shopping/lists", members[0].token, { name: "Gift ideas", space: "mine" });
  const missing = "0197a6f0-52c1-7000-8000-000000000000";
  await api("DELETE", `/api/shopping/lists/${missing}`, owner.token);
  await logged(owner.token, "app=shopping&code=not_found", 1);

  const page = await signedIn(browser, owner);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/household/logs");
  await expect(page.getByRole("heading", { name: "Logs" })).toBeVisible();
  await page.getByRole("combobox", { name: "App" }).click();
  await page.getByRole("option", { name: "Shopping" }).click();
  // The family's list, not the one Ana made for herself.
  await expect(entries(page).filter({ hasText: "POST /api/shopping/lists →" })).toHaveCount(1);
  await expect(page.getByText("Gift ideas")).toHaveCount(0);

  await page.getByRole("searchbox", { name: "Search the logs" }).fill("404");
  await expect(entries(page)).toHaveCount(1);
  await entries(page).first().getByRole("button").first().click();
  const trace = page.getByRole("dialog", { name: "The whole action" });
  await expect(trace.getByRole("listitem")).toHaveCount(1);
  await trace.getByRole("button", { name: "Copy for an AI agent" }).click();
  await expect(page.getByText("1 entry copied")).toBeVisible();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain("request.failed");
  expect(copied).toContain(missing);
});

test("right click filters on one kind of entry; the keyboard reaches the same", async ({
  browser,
}) => {
  const { owner } = await household();
  await api("POST", "/api/shopping/lists", owner.token, { name: "One", space: "family" });
  await api("DELETE", "/api/shopping/lists/0197a6f0-52c1-7000-8000-000000000000", owner.token);
  await logged(owner.token, "code=not_found", 1);
  const page = await signedIn(browser, owner);
  await page.goto("/household/logs");

  const failed = entries(page).filter({ hasText: "404" });
  await failed.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Only this kind of entry" }).click();
  await expect(entries(page)).toHaveCount(1);
  await page.getByRole("button", { name: "Only request.failed: show all" }).click();
  await expect(entries(page)).not.toHaveCount(1);

  await failed.getByRole("button").first().focus();
  await page.keyboard.press("Enter");
  const trace = page.getByRole("dialog", { name: "The whole action" });
  await expect(trace).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(trace).toBeHidden();
  await expect(failed.getByRole("button").first()).toBeFocused();
});

test("only the owner has logs", async ({ browser }) => {
  const { members } = await household([{ name: "Ana Keller", role: "admin" }]);
  expect((await api("GET", "/api/logs", members[0].token)).status).toBe(403);
  const page = await signedIn(browser, members[0]);
  await page.goto("/household");
  await expect(page.getByRole("link", { name: "Members" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Logs" })).toHaveCount(0);
});
