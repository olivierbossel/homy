import { sideways, smallControls } from "./comfort";
import {
  api,
  household,
  linkTelegram,
  type Member,
  shareByLink,
  signedIn,
  upload,
} from "./helpers";
import { type Browser, expect, type Page, test } from "./test";

const tick = (page: Page, name: string) =>
  page.getByRole("button", { name: `Done: ${name}`, exact: true });
const task = (page: Page, name: string) =>
  page.getByRole("main").getByRole("listitem").filter({ hasText: name });
const openTask = (page: Page, name: string) =>
  task(page, name).locator("[data-arrow-item]").first().click();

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
/** A list with these tasks. */
async function list(m: Member, name: string, tasks: object[] = [], more: object = {}) {
  const l = await made("/api/todo/lists", m, { name, ...more });
  if (tasks.length > 0) await made(`/api/todo/lists/${l.id}/tasks`, m, { tasks });
  return l as { id: string };
}
/** Someone with no account. */
const visitor = async (browser: Browser, more: object = {}) =>
  (await browser.newContext(more)).newPage();

test("a repeating task comes back, and undo takes the next one away", async ({ browser }) => {
  const { owner } = await household();
  const home = await list(owner, "Home", [{ title: "Water the plants" }]);
  const page = await signedIn(browser, owner);
  await page.goto(`/todo?list=${home.id}`);
  await openTask(page, "Water the plants");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Repeat" }).click();
  await page.getByRole("option", { name: "Every week" }).click();
  // It repeats from a day: today, as it had none.
  await expect(dialog.getByLabel("Due date")).toHaveValue(day(0));
  await dialog.getByLabel(/^Every/).fill("2");
  await dialog.getByLabel(/^Every/).press("Tab");
  await expect(dialog.getByRole("combobox", { name: "Repeat" })).toHaveText("Every 2 weeks");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(task(page, "Water the plants")).toContainText("Every 2 weeks");

  await tick(page, "Water the plants").click();
  await expect(page.getByRole("button", { name: "1 completed" })).toBeVisible();
  await expect(task(page, "Water the plants")).toHaveCount(1);
  await openTask(page, "Water the plants");
  await expect(dialog.getByLabel("Due date")).toHaveValue(day(14));
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("button", { name: "1 completed" })).toHaveCount(0);
  await expect(task(page, "Water the plants")).toHaveCount(1);
  await expect(task(page, "Water the plants")).toContainText(/today/i);
});

test("files on a task: add, look at and delete", async ({ browser }) => {
  const { owner } = await household();
  const home = await list(owner, "Home", [{ title: "Fix the door" }]);
  const page = await signedIn(browser, owner);
  await page.goto(`/todo?list=${home.id}`);
  await openTask(page, "Fix the door");
  const dialog = page.getByRole("dialog", { name: "Fix the door" });
  await dialog.getByTestId("todo-file-input").setInputFiles({
    name: "sizes.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("Door: 80 by 200"),
  });
  await expect(page.getByText("File added")).toBeVisible();
  await dialog.getByRole("button", { name: /^sizes\.txt/ }).click();
  const file = page.getByRole("dialog", { name: "sizes.txt" });
  await expect(file.getByText("Door: 80 by 200")).toBeVisible();
  await file.getByRole("button", { name: "Close" }).first().click();
  await expect(file).toHaveCount(0);
  await dialog.getByRole("button", { name: /^sizes\.txt/ }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect(page.getByText("“sizes.txt” deleted")).toBeVisible();
  await expect(dialog.getByRole("button", { name: /^sizes\.txt/ })).toHaveCount(0);
});

test("save a list as a template, and start another from it, with the keyboard", async ({
  browser,
}) => {
  const { owner } = await household();
  const trip = await list(owner, "Trip", [
    { title: "Pack", due_date: day(3), assignee_id: owner.id },
    { title: "Book the train" },
  ]);
  const page = await signedIn(browser, owner);
  await page.goto(`/todo?list=${trip.id}`);
  await page.getByRole("main").getByRole("button", { name: "Actions for Trip" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Save as template" })).toBeVisible();
  await page.keyboard.type("Save as");
  await expect(page.getByRole("menuitem", { name: "Save as template" })).toBeFocused();
  await page.keyboard.press("Enter");
  const saving = page.getByRole("dialog", { name: "Save as template" });
  await saving.getByLabel("List name").fill("Any trip");
  await page.keyboard.press("Enter");
  await expect(page.getByText("“Any trip” is now a template")).toBeVisible();

  // It is not among the lists: it is where templates are.
  await expect(page.getByRole("navigation", { name: "To-do lists" })).not.toContainText("Any trip");
  await page.getByRole("button", { name: "Options" }).first().click();
  await page.getByRole("menuitem", { name: "Templates" }).click();
  const templates = page.getByRole("dialog", { name: "Templates" });
  await templates.getByRole("button", { name: /^Any trip/ }).click();
  await expect(page.getByRole("heading", { name: "Any trip" })).toBeVisible();
  await expect(tick(page, "Pack")).toHaveCount(0);
  await openTask(page, "Pack");
  const dialog = page.getByRole("dialog", { name: "Pack" });
  await expect(dialog.getByLabel("Description")).toBeVisible();
  await expect(dialog.getByLabel("Due date")).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.getByRole("main").getByRole("button", { name: "Start a list" }).click();
  const naming = page.getByRole("dialog", { name: "New to-do list" });
  await expect(naming.getByRole("combobox", { name: "Start from" })).toHaveText("Any trip");
  await naming.getByLabel("List name").fill("Rome");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Rome" })).toBeVisible();
  await expect(tick(page, "Pack")).toBeVisible();
  await expect(tick(page, "Book the train")).toBeVisible();
  await expect(task(page, "Pack")).not.toContainText(owner.name);
});

test("tasks with a date are in the calendar, until they are hidden", async ({ browser }) => {
  const { owner } = await household();
  await list(owner, "Home", [{ title: "Call the plumber", due_date: day(0) }]);
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  const side = page.getByTestId("calendar-side");
  await expect(side.getByText("Call the plumber")).toBeVisible();
  const options = async () => {
    await page.getByRole("button", { name: "Options" }).first().click();
    await page.getByRole("menuitemcheckbox", { name: "Show tasks" }).click();
  };
  await options();
  await expect(side.getByText("Call the plumber")).toHaveCount(0);
  await page.reload();
  await expect(side).toBeVisible();
  await page.getByRole("button", { name: "Options" }).first().click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Show tasks" })).not.toBeChecked();
  await expect(page.getByText("Call the plumber")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await options();
  await side.getByText("Call the plumber").click();
  await expect(page).toHaveURL(/\/todo/);
  await expect(page.getByRole("dialog", { name: "Call the plumber" })).toBeVisible();
});

test("messages about my tasks: a chat to link, and off when I say so", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const page = await signedIn(browser, ana);
  const open = async () => {
    await page.goto("/todo");
    await page.getByRole("button", { name: "Options" }).first().click();
    await page.getByRole("menuitem", { name: "Reminders and messages" }).click();
  };
  await open();
  const dialog = page.getByRole("dialog", { name: "Reminders and messages" });
  await expect(dialog.getByText("You have no chat linked", { exact: false })).toBeVisible();
  await dialog.getByRole("button", { name: "Link a chat" }).click();
  await expect(page).toHaveURL(/\/settings\/messaging/);

  await linkTelegram(owner, ana);
  await open();
  const on = dialog.getByRole("switch", { name: "Send me messages about my tasks" });
  await expect(on).toBeChecked();
  await expect(dialog.getByText("You have no chat linked", { exact: false })).toHaveCount(0);
  await on.click();
  await expect
    .poll(async () => (await api("GET", "/api/todo/messages", ana.token)).json)
    .toMatchObject({ on: false, linked_chats: 1 });
});

test("a list by link: a visitor reads it, with a password, until it is stopped", async ({
  browser,
}) => {
  const { owner } = await household();
  const party = await list(owner, "Party", [
    { title: "Bake a cake", description: "Not too sweet", assignee_id: owner.id },
  ]);
  await list(owner, "Secret", [{ title: "Buy the present" }]);
  const page = await signedIn(browser, owner);
  await page.goto(`/todo?list=${party.id}`);
  await page.getByRole("main").getByRole("button", { name: "Actions for Party" }).click();
  await shareByLink(page);
  const share = page.getByTestId("share-window");
  await expect(share.getByRole("switch", { name: "Show details" })).not.toBeChecked();
  await expect(share.getByRole("switch", { name: /^Let visitors/ })).not.toBeChecked();
  await share.getByLabel("Password").fill("cake4all");
  await share.getByRole("button", { name: "Create and copy link" }).click();
  await expect(share.getByTestId("todo-links").getByText("Active")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
  const { token } = (await api("GET", "/api/todo-shares", owner.token)).json[0];

  const guest = await visitor(browser);
  await guest.goto(`/t/${token}`);
  await expect(guest.getByLabel("Password")).toBeVisible();
  await expect(guest.getByText("Party")).toHaveCount(0);
  await guest.getByLabel("Password").fill("wrong");
  await guest.keyboard.press("Enter");
  await expect(guest.getByText("That's not the password.")).toBeVisible();
  await guest.getByLabel("Password").fill("cake4all");
  await guest.keyboard.press("Enter");
  await expect(guest.getByRole("heading", { name: "Party" })).toBeVisible();
  await expect(tick(guest, "Bake a cake")).toBeDisabled();
  for (const hidden of [owner.name, "Not too sweet", "Buy the present"])
    await expect(guest.getByText(hidden)).toHaveCount(0);
  await expect(guest.getByRole("textbox", { name: "Add a task" })).toHaveCount(0);

  // Among everything that is shared, and stopped there.
  await page.keyboard.press("Escape");
  await page.goto("/shared");
  const row = page.getByRole("listitem").filter({ hasText: "Party" }).first();
  await expect(row).toBeVisible();
  const [link] = (await api("GET", "/api/todo-shares", owner.token)).json;
  expect((await api("DELETE", `/api/todo-shares/${link.id}`, owner.token)).status).toBeLessThan(
    300,
  );
  await guest.reload();
  await expect(guest.getByRole("heading", { name: "Party" })).toHaveCount(0);
  await expect(guest.getByText("Bake a cake")).toHaveCount(0);
});

test("a visitor who may, completes and adds tasks, on a phone @mobile", async ({ browser }) => {
  const { owner } = await household();
  const party = await list(owner, "Party", [
    { title: "Bake a cake", description: "Not too sweet" },
  ]);
  const [cake] = (await api("GET", `/api/todo/lists/${party.id}`, owner.token)).json.tasks;
  const file = { name: "recipe.txt", type: "text/plain", bytes: "Flour and eggs" };
  expect((await upload(`/api/todo/tasks/${cake.id}/files`, owner.token, file)).status).toBe(201);
  const link = await made("/api/todo-shares", owner, {
    list_id: party.id,
    allow_edit: true,
    include_details: true,
  });
  const guest = await visitor(browser, { viewport: { width: 390, height: 844 }, hasTouch: true });
  await guest.goto(`/t/${link.token}`);
  await guest.getByRole("textbox", { name: "Add a task" }).fill("Bring chairs tomorrow");
  await guest.getByRole("textbox", { name: "Add a task" }).press("Enter");
  await expect(tick(guest, "Bring chairs tomorrow")).toBeVisible();
  await guest.getByRole("button", { name: "Open Bake a cake" }).tap();
  const details = guest.getByRole("dialog", { name: "Bake a cake" });
  await expect(details.getByText("Not too sweet")).toBeVisible();
  await details.getByRole("button", { name: "recipe.txt" }).tap();
  await expect(guest.getByText("Flour and eggs")).toBeVisible();
  await guest.keyboard.press("Escape");
  await expect(guest.getByRole("dialog", { name: "recipe.txt" })).toHaveCount(0);
  await guest.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await tick(guest, "Bake a cake").tap();
  await expect(guest.getByRole("heading", { name: "1 completed" })).toBeVisible();
  expect(await sideways(guest)).toBe(0);
  expect(await smallControls(guest)).toEqual([]);
  // Saved, not only shown.
  type Saved = { title: string; completed_at: string | null };
  await expect
    .poll(async () => {
      const saved = (await api("GET", `/api/todo/lists/${party.id}`, owner.token)).json;
      return saved.tasks.filter((x: Saved) => x.completed_at).map((x: Saved) => x.title);
    })
    .toEqual(["Bake a cake"]);
});
