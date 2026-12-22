import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

const nav = (page: Page) => page.getByRole("navigation", { name: "Modules" });

/** The owner's Settings → Members, with `name`'s sheet open. */
async function openMember(page: Page, name: string) {
  await page.goto("/settings?tab=members");
  await page
    .getByRole("listitem")
    .filter({ hasText: name })
    .getByRole("button", { name: "Manage" })
    .click();
  const sheet = page.getByRole("dialog", { name });
  await expect(sheet.getByRole("heading", { name: "Apps" })).toBeVisible();
  return sheet;
}

test("the owner turns Invoices off for one member", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Tom Keller" }]);
  const [ana, tom] = members;

  const page = await signedIn(browser, owner);
  const sheet = await openMember(page, "Ana Keller");
  const invoices = sheet.getByRole("switch", { name: /^Invoices/ });
  await expect(invoices).toBeChecked();
  await invoices.click();
  await expect(invoices).not.toBeChecked();
  await expect.poll(async () => (await api("GET", `/api/invoices`, ana.token)).status).toBe(404);

  // Ana no longer has Invoices: not in her nav, and its page says it is off.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/");
  await expect(nav(anaPage).getByRole("link", { name: "Calendar" })).toBeVisible();
  await expect(nav(anaPage).getByRole("link", { name: "Invoices" })).toHaveCount(0);
  await anaPage.goto("/invoices");
  await expect(anaPage.getByText("Invoices is turned off")).toBeVisible();
  await expect(anaPage.getByText("Ask the household owner to turn it back on.")).toBeVisible();

  // Only Ana: Tom and the owner keep it.
  expect((await api("GET", "/api/invoices", tom.token)).status).toBe(200);
  expect((await api("GET", "/api/invoices", owner.token)).status).toBe(200);
});

test("a child profile turns the money apps off for that member", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo Keller" }]);
  const [leo] = members;

  const page = await signedIn(browser, owner);
  const sheet = await openMember(page, "Léo Keller");
  await sheet.getByRole("button", { name: "Child" }).click();
  await expect(sheet.getByRole("button", { name: "Child" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(sheet.getByText(/Children get the money apps off/)).toBeVisible();
  for (const app of ["Invoices", "Subscriptions", "Budget", "Accounts"])
    await expect(sheet.getByRole("switch", { name: new RegExp(`^${app}`) })).not.toBeChecked();
  await expect(sheet.getByRole("switch", { name: /^Calendar/ })).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("listitem").filter({ hasText: "Léo Keller" }).getByText("Child"),
  ).toBeVisible();

  const leoPage = await signedIn(browser, leo);
  await leoPage.goto("/");
  await expect(nav(leoPage).getByRole("link", { name: "Shopping" })).toBeVisible();
  for (const app of ["Invoices", "Subscriptions", "Budget", "Accounts"])
    await expect(nav(leoPage).getByRole("link", { name: app })).toHaveCount(0);
  for (const path of ["/api/invoices", "/api/subscriptions"])
    expect((await api("GET", path, leo.token)).status, path).toBe(404);
});

test("assistant limits set by the owner show in the member's account", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;

  const page = await signedIn(browser, owner);
  const sheet = await openMember(page, "Ana Keller");
  const canWrite = sheet.getByRole("switch", { name: /^Assistant can change things/ });
  await canWrite.click();
  await expect(canWrite).not.toBeChecked();
  const channels = sheet.getByRole("switch", { name: /^Telegram and WhatsApp/ });
  await channels.click();
  await expect(channels).not.toBeChecked();
  const ai = sheet.getByRole("switch", { name: /^AI is on/ });
  await ai.click();
  await expect(ai).not.toBeChecked();
  await expect(sheet.getByText("Assistant messages a month")).toHaveCount(0);

  const policy = await api("GET", `/api/households/current/members/${ana.id}/policy`, ana.token);
  expect(policy.json).toMatchObject({
    ai_enabled: false,
    assistant_can_write: false,
    channels_allowed: false,
  });

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/settings?tab=account");
  await expect(anaPage.getByText("The assistant is turned off for you.")).toBeVisible();
});

test("an adult member cannot manage other members", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Tom Keller" }]);
  const [ana, tom] = members;

  const page = await signedIn(browser, ana);
  await page.goto("/settings?tab=members");
  await expect(page.getByText("Tom Keller")).toBeVisible();
  await expect(page.getByText("Nora Keller")).toBeVisible();
  await expect(page.getByRole("button", { name: "Manage" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Remove" })).toHaveCount(0);

  // The API refuses too.
  const path = `/api/households/current/members/${tom.id}/policy`;
  expect((await api("PATCH", path, ana.token, { profile: "child" })).status).toBe(403);
  expect((await api("GET", path, ana.token)).status).toBe(403);
  expect((await api("GET", path, owner.token)).json.profile).toBe("adult");
});
