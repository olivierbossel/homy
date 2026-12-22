import { expect, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

test("a parent sets a chore, the child ticks it, the parent approves and the reward is paid", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members;

  const parent = await signedIn(browser, owner);
  await parent.goto("/chores");
  await parent.getByRole("button", { name: "New chore" }).first().click();
  const dialog = parent.getByRole("dialog");
  await dialog.getByLabel("Chore").fill("Feed the cat");
  await dialog.getByRole("combobox", { name: "Who" }).click();
  await parent.getByRole("option", { name: "Léo" }).click();
  await dialog.getByLabel(/Reward/).fill("2");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(parent.getByText("Feed the cat")).toBeVisible();

  // The child ticks it: it waits for a parent.
  const child = await signedIn(browser, leo);
  await child.goto("/chores");
  await expect(child.getByRole("button", { name: "New chore" })).toHaveCount(0);
  await child.getByRole("button", { name: "Mark “Feed the cat” done" }).click();
  await expect(child.getByText(/Waiting for a parent/)).toBeVisible();

  // The parent approves it.
  await parent.reload();
  await expect(parent.getByRole("region", { name: "To approve" })).toBeVisible();
  await parent.getByRole("button", { name: "OK for “Feed the cat” by Léo" }).click();
  await expect(parent.getByText("Approved")).toBeVisible();

  // The reward is in Léo's pocket money.
  await parent.getByRole("tab", { name: "Pocket money" }).click();
  const pocket = parent.getByRole("region", { name: "Léo" });
  await expect(pocket.getByTestId("pocket-balance")).toHaveText(/2\.00/);
  await expect(pocket.getByText("Feed the cat")).toBeVisible();
});

test("allowance and spending: parents pay in, children note what they spent", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members;

  const parent = await signedIn(browser, owner);
  await parent.goto("/chores");
  await parent.getByRole("tab", { name: "Pocket money" }).click();
  const pocket = parent.getByRole("region", { name: "Léo" });
  await pocket.getByRole("button", { name: "Set allowance" }).click();
  // The first payday defaults to today, so it is paid at once.
  let dialog = parent.getByRole("dialog");
  await dialog.getByLabel(/Amount/).fill("5");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(pocket.getByTestId("pocket-balance")).toHaveText(/5\.00/);
  await expect(pocket.getByText(/every week/)).toBeVisible();

  await pocket.getByRole("button", { name: "Add money" }).click();
  dialog = parent.getByRole("dialog");
  await dialog.getByLabel(/Amount/).fill("10");
  await dialog.getByLabel("What for").fill("Birthday");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(pocket.getByTestId("pocket-balance")).toHaveText(/15\.00/);

  // The child sees their own pocket money and can only note what they spent.
  const child = await signedIn(browser, leo);
  await child.goto("/chores");
  await child.getByRole("tab", { name: "Pocket money" }).click();
  const own = child.getByRole("region", { name: "Léo" });
  await expect(own.getByTestId("pocket-balance")).toHaveText(/15\.00/);
  await expect(own.getByRole("button", { name: "Add money" })).toHaveCount(0);
  await expect(own.getByRole("button", { name: "Set allowance" })).toHaveCount(0);
  await own.getByRole("button", { name: "I spent" }).click();
  dialog = child.getByRole("dialog");
  await dialog.getByLabel(/Amount/).fill("3.50");
  await dialog.getByLabel("What for").fill("Comics");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(own.getByTestId("pocket-balance")).toHaveText(/11\.50/);
  await expect(own.getByText("Comics")).toBeVisible();

  // A child can't pay themself through the API either.
  const r = await api("POST", `/api/pocket/${leo.id}/entries`, leo.token, {
    amount_minor: 1000,
    kind: "gift",
    note: "",
  });
  expect(r.status).toBe(403);
});

test("other adults see the chores but no one's pocket money; the app can be turned off", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Sam" }, { name: "Léo", child: true }]);
  const [sam, leo] = members;
  const made = await api("POST", "/api/chores", owner.token, {
    title: "Take the bins out",
    repeats: "weekly",
  });
  expect(made.status, JSON.stringify(made.json)).toBeLessThan(300);

  const page = await signedIn(browser, sam);
  await page.goto("/chores");
  await expect(page.getByRole("region", { name: "This week" })).toContainText("Take the bins out");
  await expect(page.getByRole("button", { name: "New chore" })).toHaveCount(0);
  // An adult's tick counts at once.
  await page.getByRole("button", { name: "Mark “Take the bins out” done" }).click();
  await expect(page.getByRole("button", { name: "Mark “Take the bins out” done" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.getByRole("tab", { name: "Pocket money" }).click();
  await expect(page.getByText(/Pocket money is for children/)).toBeVisible();
  expect((await api("GET", `/api/pocket/${leo.id}/entries`, sam.token)).status).toBe(404);

  // Turned off, the app disappears and its routes answer 404.
  const apps = (await api("GET", "/api/apps/catalog", owner.token)).json
    .map((a: { id: string }) => a.id)
    .filter((id: string) => id !== "chores");
  await api("PUT", "/api/households/current/apps", owner.token, { enabled: apps });
  expect((await api("GET", "/api/chores", sam.token)).status).toBe(404);
  await page.goto("/");
  await expect(page.getByRole("navigation", { name: "Modules" })).not.toContainText("Chores");
});
