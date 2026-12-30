import { API_URL, api, household, type Member, png, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The round box of a task. */
const tick = (page: Page, name: string) =>
  page.getByRole("button", { name: `Done: ${name}`, exact: true });
/** A task on the page (toasts are list items too). */
const task = (page: Page, name: string) =>
  page.getByRole("main").getByRole("listitem").filter({ hasText: name });
const field = (page: Page) => page.getByRole("textbox", { name: "Add a task", exact: true });
const openTask = (page: Page, name: string) =>
  task(page, name)
    .getByRole("button", { name: new RegExp(`^${name}`) })
    .click();

async function made(path: string, m: Member, body: object) {
  const r = await api("POST", path, m.token, body);
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r.json;
}
const day = (offset: number) => {
  const d = new Date();
  d.setDate(d.getDate() + offset);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
};

test("a list with sections: add, plan, split and complete tasks", async ({ browser }) => {
  const { owner } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, owner);
  await page.goto("/todo");
  await expect(page.getByText("Nothing to do.", { exact: false })).toBeVisible();

  await page.getByRole("button", { name: "New to-do list" }).click();
  const naming = page.getByRole("dialog", { name: "New to-do list" });
  await naming.getByLabel("List name").fill("Kitchen");
  await naming.getByRole("button", { name: "Family", exact: true }).click();
  await naming.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("heading", { name: "Kitchen" })).toBeVisible();

  // The date is read from the words, and can be refused.
  await field(page).fill("Call the plumber tomorrow 14:00");
  await expect(page.getByText("“Call the plumber”, due tomorrow 14:00")).toBeVisible();
  await field(page).press("Enter");
  await expect(task(page, "Call the plumber")).toContainText(/tomorrow 14:00/i);

  await page.getByRole("button", { name: "New section" }).click();
  await page.getByLabel("Section name").fill("Quotes");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("heading", { name: "Quotes" })).toBeVisible();
  await page.getByRole("button", { name: "Add a task to Quotes" }).click();
  const inSection = page.getByRole("textbox", { name: "Add a task to Quotes" });
  await inSection.fill("Compare worktops");
  await inSection.press("Enter");
  await expect(tick(page, "Compare worktops")).toBeVisible();

  // Everything about a task is in its window, and saves by itself.
  await openTask(page, "Compare worktops");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Description").fill("Oak or stone?");
  await dialog.getByRole("combobox", { name: "Assigned to" }).click();
  await page.getByRole("option", { name: "Ana Keller" }).click();
  await dialog.getByLabel("Due date").fill(day(0));
  await dialog.getByRole("combobox", { name: "Priority" }).click();
  await expect(page.getByRole("option")).toHaveText(["None", "Low", "Medium", "High"]);
  await page.getByRole("option", { name: "High" }).click();
  for (const name of ["Oak", "Stone"]) {
    await dialog.getByRole("textbox", { name: "Add a sub-task" }).fill(name);
    await dialog.getByRole("textbox", { name: "Add a sub-task" }).press("Enter");
    await expect(tick(page, name)).toBeVisible();
  }
  await tick(page, "Oak").click();
  await dialog.getByRole("textbox", { name: "Write a comment…" }).fill("Oak is 400 cheaper");
  await dialog.getByRole("button", { name: "Send" }).click();
  await expect(dialog.getByText("Oak is 400 cheaper")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  const row = task(page, "Compare worktops");
  for (const text of [/today/i, "Ana Keller", "1 of 2", "1 comment"])
    await expect(row).toContainText(text);
  await expect(row.getByText("High", { exact: true })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: /^Kitchen/ }).click();
  await openTask(page, "Compare worktops");
  await expect(page.getByRole("dialog").getByLabel("Description")).toHaveValue("Oak or stone?");
  await page.keyboard.press("Escape");
  // Its window has a box of the same name: not that one, while it leaves.
  await expect(dialog).toHaveCount(0);

  // A sub-task is open: Homy asks, then completes it too. Undo brings back only that one.
  await tick(page, "Compare worktops").click();
  const asking = page.getByRole("dialog", { name: "Complete “Compare worktops”?" });
  await expect(asking.getByText("1 sub-task is still open.", { exact: false })).toBeVisible();
  await asking.getByRole("button", { name: "Complete" }).click();
  await expect(page.getByRole("button", { name: "1 completed" })).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("button", { name: "1 completed" })).toHaveCount(0);
  await expect(row).toContainText("1 of 2");

  await tick(page, "Call the plumber").click();
  await page.getByRole("button", { name: "1 completed" }).click();
  await expect(task(page, "Call the plumber")).toContainText("Completed by Nora Keller");
});

test("several pasted lines become several tasks", async ({ browser }) => {
  const { owner } = await household();
  await made("/api/todo/lists", owner, { name: "Trip" });
  const page = await signedIn(browser, owner);
  await page.goto("/todo");
  await field(page).focus();
  await field(page).evaluate((el) => {
    const data = new DataTransfer();
    data.setData("text", "- Book the train\n- Pack\n- Water the plants");
    el.dispatchEvent(
      new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }),
    );
  });
  await expect(page.getByText("3 tasks added")).toBeVisible();
  for (const name of ["Book the train", "Pack", "Water the plants"])
    await expect(tick(page, name)).toBeVisible();
});

test("a task assigned in a shared list reaches the other person's tasks", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Max Keller" }]);
  const [ana, max] = members;
  const list = await made("/api/todo/lists", owner, { name: "Party" });
  await made(`/api/todo/lists/${list.id}/tasks`, owner, { tasks: [{ title: "Bake a cake" }] });

  const page = await signedIn(browser, owner);
  await page.goto("/todo");
  await page.getByRole("button", { name: /^Party/ }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Share…" }).click();
  const share = page.getByRole("dialog");
  await share.getByRole("button", { name: /Some people/ }).click();
  await share.getByLabel("Ana Keller").check();
  await share.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Now visible to Ana")).toBeVisible();
  await page.getByRole("button", { name: /^Party/ }).click();

  // Only the people who see the list can be asked.
  await openTask(page, "Bake a cake");
  await page.getByRole("dialog").getByRole("combobox", { name: "Assigned to" }).click();
  await expect(page.getByRole("option", { name: "Max Keller" })).toHaveCount(0);
  await page.getByRole("option", { name: "Ana Keller" }).click();
  await page.keyboard.press("Escape");
  await expect(task(page, "Bake a cake")).toContainText("Ana Keller");

  // Ana hasn't selected the space, and finds the task all the same.
  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/todo");
  await expect(task(anaPage, "Bake a cake")).toContainText("Party");
  await tick(anaPage, "Bake a cake").click();
  await expect(task(anaPage, "Bake a cake")).toHaveCount(0);
  // Nora sees it without reloading.
  await expect(page.getByRole("button", { name: "1 completed" })).toBeVisible({ timeout: 10_000 });

  const maxPage = await signedIn(browser, max);
  await maxPage.goto("/todo");
  await expect(maxPage.getByText("Nothing to do.", { exact: false })).toBeVisible();
  await expect(maxPage.getByText("Party")).toHaveCount(0);
});

test("who can only look completes what is theirs, and comments", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Max Keller" }]);
  const [ana] = members;
  const space = await made("/api/spaces/for", owner, { members: [ana.id] });
  const list = await made("/api/todo/lists", owner, { name: "Move", space: space.id });
  await made(`/api/todo/lists/${list.id}/tasks`, owner, {
    tasks: [{ title: "Order boxes", assignee_id: ana.id }, { title: "Cancel the lease" }],
  });
  const role = await api("PUT", `/api/spaces/${space.id}/members/${ana.id}`, owner.token, {
    role: "read",
  });
  expect(role.status, JSON.stringify(role.json)).toBeLessThan(300);

  const page = await signedIn(browser, ana);
  await page.goto(`/todo?list=${list.id}`);
  await expect(page.getByText("You can read this list", { exact: false })).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await expect(tick(page, "Cancel the lease")).toBeDisabled();
  await openTask(page, "Cancel the lease");
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Due date")).not.toBeEditable();
  await dialog.getByRole("textbox", { name: "Write a comment…" }).fill("Before the 1st");
  await dialog.getByRole("button", { name: "Send" }).click();
  await expect(dialog.getByText("Before the 1st")).toBeVisible();
  await page.keyboard.press("Escape");
  await tick(page, "Order boxes").click();
  await expect(page.getByRole("button", { name: "1 completed" })).toBeVisible();
});

test("a child has lists of their own", async ({ browser }) => {
  const { members } = await household([{ name: "Leo Keller", child: true }]);
  const page = await signedIn(browser, members[0]);
  await page.goto("/todo");
  // Without a list yet, the first task makes one.
  await field(page).fill("Read chapter 4");
  await field(page).press("Enter");
  await expect(tick(page, "Read chapter 4")).toBeVisible();
  await expect(page.getByRole("button", { name: /^To do/ })).toBeVisible();
});

test("my tasks by date, and what is due on Today", async ({ browser }) => {
  const { owner } = await household();
  const list = await made("/api/todo/lists", owner, { name: "Home" });
  await made(`/api/todo/lists/${list.id}/tasks`, owner, {
    tasks: [
      { title: "Someday thing" },
      { title: "Late thing", due_date: day(-2) },
      { title: "Today thing", due_date: day(0) },
      { title: "Far thing", due_date: day(40) },
    ],
  });
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: "2 tasks due" }).click();
  await expect(page).toHaveURL(/\/todo$/);
  await expect(page.getByRole("main").getByRole("heading", { level: 2 })).toHaveText([
    "Overdue · 1",
    "Today · 1",
    "Later · 1",
    "No date · 1",
    "To-do lists",
  ]);
});

test("moving tasks: by drag, by the menu, and to another list", async ({ browser }) => {
  const { owner } = await household();
  const list = await made("/api/todo/lists", owner, { name: "Home" });
  await made("/api/todo/lists", owner, { name: "Garden" });
  await made(`/api/todo/lists/${list.id}/sections`, owner, { name: "Later on" });
  await made(`/api/todo/lists/${list.id}/tasks`, owner, {
    tasks: [{ title: "One" }, { title: "Two" }, { title: "Three" }],
  });
  const page = await signedIn(browser, owner);
  await page.goto(`/todo?list=${list.id}`);
  const order = () =>
    page
      .locator("main li button[aria-pressed]")
      .evaluateAll((els) => els.map((el) => el.getAttribute("aria-label")?.replace("Done: ", "")));
  // The order changes at once, while the menu still closes.
  const menuGone = () => expect(page.getByRole("menuitem")).toHaveCount(0);
  await expect.poll(order).toEqual(["One", "Two", "Three"]);

  await task(page, "Three").dragTo(task(page, "One"), { targetPosition: { x: 80, y: 4 } });
  await expect.poll(order).toEqual(["Three", "One", "Two"]);

  await task(page, "Three").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move down" }).click();
  await expect.poll(order).toEqual(["One", "Three", "Two"]);
  await menuGone();

  await task(page, "One").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to section" }).hover();
  await page.getByRole("menuitem", { name: "Later on" }).click();
  await expect.poll(order).toEqual(["Three", "Two", "One"]);
  await menuGone();

  await task(page, "Two").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to list" }).hover();
  await page.getByRole("menuitem", { name: "Garden" }).click();
  await expect(page.getByText("“Two” moved to Garden")).toBeVisible();
  await expect.poll(order).toEqual(["Three", "One"]);
  await page.reload();
  await page.getByRole("button", { name: /^Home/ }).click();
  await expect.poll(order).toEqual(["Three", "One"]);
});

test("everything with the keyboard alone", async ({ browser }) => {
  const { owner } = await household();
  await made("/api/todo/lists", owner, { name: "Home" });
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("g");
  await page.keyboard.press("k");
  await expect(page).toHaveURL(/\/todo$/);
  await field(page).focus();
  await page.keyboard.type("Fix the door");
  await page.keyboard.press("Enter");
  await expect(tick(page, "Fix the door")).toBeVisible();
  await expect(field(page)).toBeFocused();

  // Into the list, open the task, and out again where the focus was.
  const open = task(page, "Fix the door").locator("[data-arrow-item]");
  await tick(page, "Fix the door").focus();
  await page.keyboard.press("Tab");
  await expect(open).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(open).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Space");
  await expect(tick(page, "Fix the door")).toHaveCount(0);
});

test("people have their picture, and lists stand beside the tasks", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }, { name: "Max Keller" }]);
  const [ana] = members;
  const list = await made("/api/todo/lists", owner, { name: "Party", space: "family" });
  await made("/api/todo/lists", owner, { name: "Errands" });
  await made(`/api/todo/lists/${list.id}/tasks`, owner, {
    tasks: [{ title: "Bake a cake" }, { title: "Buy candles", priority: "low" }],
  });
  // Ana's contact card has a photo.
  const book = (await api("GET", "/api/contact-books", owner.token)).json.find(
    (b: { space_id: string }) => b.space_id === list.space_id,
  );
  const card = await made("/api/contacts", owner, {
    name: "Ana Keller",
    address_book_id: book.id,
    user_id: ana.id,
  });
  const page = await signedIn(browser, owner);
  const form = new FormData();
  form.append("file", new Blob([new Uint8Array(png())], { type: "image/png" }), "ana.png");
  const put = await fetch(`${API_URL}/api/contacts/${card.id}/photo`, {
    method: "PUT",
    headers: { authorization: `Bearer ${owner.token}` },
    body: form,
  });
  expect(put.status).toBeLessThan(300);

  await page.goto("/todo");
  const panel = page.getByRole("navigation", { name: "To-do lists" });
  await expect(panel.getByRole("button", { name: "My tasks" })).toHaveAttribute(
    "aria-current",
    "true",
  );
  await expect(panel.locator("[data-space-group]")).toHaveText([
    /^Mine.*Errands/,
    /^Family.*Party/,
  ]);
  await panel.getByRole("button", { name: "More actions: Errands" }).click();
  await page.getByRole("menuitem", { name: "Rename list" }).click();
  await page.keyboard.press("Escape");
  await panel.getByRole("button", { name: /^Party/ }).click();
  await expect(task(page, "Buy candles").getByText("Low", { exact: true })).toBeVisible();

  // The priority from the menu, with the keyboard.
  await task(page, "Bake a cake").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Priority" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("menuitemcheckbox", { name: "None" })).toBeChecked();
  await page.getByRole("menuitemcheckbox", { name: "Medium" }).focus();
  await page.keyboard.press("Enter");
  await expect(task(page, "Bake a cake").getByText("Medium", { exact: true })).toBeVisible();

  await openTask(page, "Bake a cake");
  const who = page.getByRole("dialog").getByRole("combobox", { name: "Assigned to" });
  await who.click();
  const option = (name: string) => page.getByRole("option", { name });
  await expect(option("Ana Keller").locator("img")).toBeVisible();
  await expect(option("Max Keller").locator('[data-slot="avatar"]')).toHaveText("MK");
  await expect(option("Nobody").locator('[data-slot="avatar"]')).toHaveCount(0);
  // The list moves to who is typed just after the key: Enter before that takes the one it was on.
  await page.keyboard.press("a");
  await expect(option("Ana Keller")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(who).toContainText("Ana Keller");
  await expect(who.locator("img")).toBeVisible();
});

test("on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  await made("/api/todo/lists", owner, { name: "Home" });
  const page = await signedIn(browser, owner, {
    viewport: { width: 390, height: 844 },
    touch: true,
  });
  await page.goto("/todo");
  await field(page).fill("Buy a very long and heavy ladder for the attic tomorrow");
  await field(page).press("Enter");
  const row = task(page, "Buy a very long");
  await expect(row).toBeVisible();
  await row.locator("[data-arrow-item]").tap();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Name", { exact: true })).toHaveValue(
    "Buy a very long and heavy ladder for the attic",
  );
  await dialog.getByRole("button", { name: "Close" }).first().tap();
  await expect(dialog).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
