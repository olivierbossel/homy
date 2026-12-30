import { api, household, type Member, signedIn } from "./helpers";
import { expect, test } from "./test";

test("cinema tickets: offered with the keyboard, done by the child, approved in the Inbox, then given", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members as [Member];

  const parent = await signedIn(browser, owner);
  await parent.goto("/rewards");
  await parent.getByRole("tab", { name: "Léo" }).click();
  await parent.getByRole("button", { name: "New reward" }).first().press("Enter");
  const dialog = parent.getByRole("dialog");
  await dialog.getByLabel("What to do").fill("Learn to swim");
  await expect(dialog.getByRole("combobox", { name: "Who can win it" })).toHaveText(/Léo/);
  await dialog.getByRole("combobox", { name: "Reward" }).press("Enter");
  await parent.getByRole("option", { name: "Something else" }).press("Enter");
  // While the list closes, the window behind it takes no keys.
  await expect(parent.getByRole("listbox")).toHaveCount(0);
  await dialog.getByLabel("What is won").fill("Cinema tickets");
  await parent.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  await expect(parent.getByRole("region", { name: "To win" })).toContainText("Cinema tickets");

  // The child sees it, can't offer anything, and says that it is done.
  const child = await signedIn(browser, leo);
  await child.goto("/rewards");
  const toWin = child.getByRole("region", { name: "To win" });
  await expect(toWin).toContainText("Learn to swim");
  await expect(child.getByRole("button", { name: "New reward" })).toHaveCount(0);
  await toWin.getByRole("button", { name: "“Learn to swim” is done" }).press("Enter");
  await expect(toWin.getByText(/Waiting for a parent/)).toBeVisible();

  // It waits in the parent's Inbox.
  await parent.goto("/inbox");
  const waiting = parent.getByRole("listitem").filter({ hasText: "Learn to swim" });
  await waiting.getByRole("button", { name: "Approve: Learn to swim" }).click();
  await expect(waiting).toHaveCount(0);

  // Won: the parent hands it over.
  await parent.goto("/rewards");
  const toGive = parent.getByRole("region", { name: "To give" });
  await expect(toGive).toContainText("Cinema tickets");
  await toGive.getByRole("button", { name: "“Cinema tickets” was given to Léo" }).click();
  await expect(toGive).toHaveCount(0);

  // The child is told, and has received it.
  await child.goto("/inbox");
  await expect(child.getByRole("listitem").filter({ hasText: "Learn to swim" })).toBeVisible();
  await child.goto("/rewards");
  await expect(child.getByRole("region", { name: "Won" })).toContainText(/Received on/);
});

test("a task with money: the child completes it, and it reaches the balance once a parent agrees", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members as [Member];
  const list = await api("POST", "/api/todo/lists", owner.token, { name: "Home", space: "family" });
  await api("POST", `/api/todo/lists/${list.json.id}/tasks`, owner.token, {
    tasks: [{ title: "Sort the toys", assignee_id: leo.id }],
  });

  // A parent puts 5.00 on it, in its window.
  const parent = await signedIn(browser, owner);
  await parent.goto("/todo");
  await parent.getByRole("button", { name: /^Home/ }).first().click();
  await parent
    .getByRole("button", { name: /^Sort the toys/ })
    .first()
    .click();
  const dialog = parent.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Reward" }).click();
  await parent.getByRole("option", { name: "Money" }).click();
  await dialog.getByLabel(/^Amount/).fill("5");
  await dialog.getByLabel(/^Amount/).blur();
  await parent.keyboard.press("Escape");
  await expect(parent.getByRole("listitem").filter({ hasText: "Sort the toys" })).toContainText(
    /5\.00/,
  );

  const child = await signedIn(browser, leo);
  await child.goto("/rewards");
  await expect(child.getByRole("region", { name: "To win" })).toContainText("Sort the toys");
  await child.goto("/todo");
  await child.getByRole("button", { name: /^Home/ }).first().click();
  await child.getByRole("button", { name: "Done: Sort the toys" }).click();

  await parent.goto("/rewards");
  await parent.getByRole("button", { name: "OK for “Sort the toys” by Léo" }).click();
  await expect(parent.getByRole("region", { name: "To approve" })).toHaveCount(0);

  await child.goto("/rewards");
  await expect(child.getByTestId("pocket-balance")).toHaveText(/5\.00/);
});

test("an adult offers to themselves only, and sees no other page", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Sam" }, { name: "Léo", child: true }]);
  const [sam, leo] = members as [Member, Member];
  const page = await signedIn(browser, sam);
  await page.goto("/rewards");
  await expect(page.getByRole("heading", { level: 1, name: "Rewards" })).toBeVisible();
  await expect(page.getByRole("tab")).toHaveCount(0);

  await page.getByRole("button", { name: "New reward" }).first().click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("combobox", { name: "Who can win it" })).toHaveCount(0);
  await dialog.getByLabel("What to do").fill("Run 10 km");
  await dialog.getByLabel(/^Amount/).fill("20");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  // An adult's counts at once.
  await page.getByRole("button", { name: "“Run 10 km” is done" }).click();
  await expect(page.getByTestId("pocket-balance")).toHaveText(/20\.00/);

  expect((await api("GET", `/api/rewards?member=${leo.id}`, sam.token)).status).toBe(404);
  expect((await api("GET", `/api/rewards?member=${sam.id}`, owner.token)).status).toBe(404);
  const reward = { prize: "A phone" };
  const offer = { kind: "challenge", title: "Be nice", reward };
  expect((await api("POST", "/api/rewards", sam.token, { ...offer, user_id: leo.id })).status).toBe(
    403,
  );
  expect((await api("POST", "/api/rewards", leo.token, { ...offer, user_id: leo.id })).status).toBe(
    403,
  );
});

test("allowance and spending: parents pay in, children note what they spent", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Léo", child: true }]);
  const [leo] = members;

  const parent = await signedIn(browser, owner);
  await parent.goto("/rewards");
  await parent.getByRole("tab", { name: "Léo" }).click();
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
  await child.goto("/rewards");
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
