import { api, household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The shopping page gets an answer it can't show. */
const breakShopping = (page: Page) =>
  page.route("**/api/shopping/lists*", (r) => r.fulfill({ json: { broken: true } }));

const menu = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

test("a crash shows a way out, and reaches the logs and the owner with the member's words", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ben Keller" }], ["shopping"]);
  const ben = members[0];
  if (!ben) throw new Error("no member");
  const page = await signedIn(browser, ben);
  await breakShopping(page);
  await page.goto("/shopping");
  const crash = page.getByRole("alert").filter({ hasText: "This page stopped working" });
  await expect(crash).toBeVisible();
  // The rest of the app is still there.
  await expect(menu(page, ben.name)).toBeVisible();

  // With the keyboard: report it.
  await crash.getByRole("button", { name: "Report a problem" }).focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Report a problem" });
  await expect(
    dialog.getByText(/owner and the admins of this Homy server can read it/),
  ).toBeVisible();
  await expect(dialog.getByRole("textbox", { name: "What went wrong?" })).toBeFocused();
  await page.keyboard.type("The list was empty, then the page broke");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Reported. Thank you.")).toBeVisible();
  await expect(crash.getByRole("button", { name: "Report a problem" })).toBeFocused();

  // The crash is a problem in the logs, without anything of the household in it.
  await expect
    .poll(
      async () =>
        (await api("GET", "/api/logs?source=app", owner.token)).json.entries.map(
          (e: { event: string; route: string; app: string }) => [e.event, e.route, e.app],
        ),
      { timeout: 10_000 },
    )
    .toEqual([["app.crash", "/shopping", "shopping"]]);

  // Trying again starts the app again.
  await page.unroute("**/api/shopping/lists*");
  await crash.getByRole("button", { name: "Try again" }).click();
  await expect(crash).toBeHidden();
  await expect(page.getByRole("heading", { name: "Shopping" }).first()).toBeVisible();

  const mine = await signedIn(browser, owner);
  await mine.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await mine.goto("/household/logs");
  const reports = mine.getByRole("list", { name: "Reported by members" }).getByRole("listitem");
  await expect(reports).toHaveCount(1);
  await expect(reports).toContainText("The list was empty");
  await expect(reports).toContainText("Ben Keller");
  await reports.click({ button: "right" });
  // Handling one is for the installation's admins.
  await expect(mine.getByRole("menuitem", { name: "Mark as handled" })).toHaveCount(0);
  await mine.getByRole("menuitem", { name: "See the report" }).click();
  const seen = mine.getByRole("dialog");
  await expect(seen.getByText("Problems that may be related")).toBeVisible();
  await expect(seen.getByText("app.crash").first()).toBeVisible();
  await seen.getByRole("button", { name: "Copy for an AI agent" }).click();
  await expect(mine.getByText("Report copied")).toBeVisible();
  const copied = await mine.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain("The list was empty, then the page broke");
  expect(copied).toContain("app.crash");
  expect(copied).not.toContain("Ben Keller");

  // Nobody else reads them.
  expect((await api("GET", "/api/logs/reports", ben.token)).status).toBe(403);
});

test("an unexpected failure offers to report it, a refused one doesn't @mobile", async ({
  browser,
}) => {
  const { owner } = await household([], ["shopping"]);
  const page = await signedIn(browser, owner);
  await page.goto("/settings/tokens");
  await page.getByRole("textbox", { name: "Name", exact: false }).first().fill("agent");
  let status = 400;
  await page.route("**/api/tokens", (r) =>
    r.request().method() === "POST"
      ? r.fulfill({
          status,
          json: { error: { code: status === 400 ? "validation" : "internal", message: "Refused" } },
          headers: { "access-control-allow-origin": "*" },
        })
      : r.fallback(),
  );
  const create = page.getByRole("button", { name: "Create token" });
  await create.click();
  const message = page.locator("[data-sonner-toast]").filter({ hasText: "Refused" });
  await expect(message).toBeVisible();
  await expect(message.getByRole("button", { name: "Report", exact: true })).toHaveCount(0);
  status = 500;
  await create.click();
  await message.getByRole("button", { name: "Report", exact: true }).first().click();
  await expect(page.getByRole("dialog", { name: "Report a problem" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // Always there in the member's menu.
  await menu(page, owner.name).first().click();
  await page.getByRole("menuitem", { name: "Report a problem" }).click();
  await expect(page.getByRole("dialog", { name: "Report a problem" })).toBeVisible();
});
