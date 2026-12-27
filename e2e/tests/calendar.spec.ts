import { household, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

/** The 15th of the current month, as `YYYY-MM-DD` and as the month grid labels its cell. */
function midMonth() {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth(), 15);
  const pad = (n: number) => String(n).padStart(2, "0");
  return {
    iso: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`,
    label: d.toLocaleDateString("en", { dateStyle: "full" }),
  };
}

const dayCell = (page: Page, label: string) => page.getByRole("button", { name: label });

test("create an event, see it in the month, edit it and delete it", async ({ browser }) => {
  const { owner } = await household();
  const day = midMonth();
  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await expect(page.getByRole("heading", { name: /\d{4}/ }).first()).toBeVisible();

  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Dentist");
  await sheet.locator('input[type="date"]').first().fill(day.iso);
  await sheet.locator('input[type="time"][aria-label="Starts"]').fill("14:30");
  await sheet.locator('input[type="time"][aria-label="Ends"]').fill("15:15");
  await sheet.getByLabel("Location").fill("Rue du Lac 4");
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();

  // In the month grid, on the 15th, with its time.
  const cell = dayCell(page, day.label);
  await expect(cell).toContainText("Dentist");
  await expect(cell).toContainText(/2:30|14:30/);

  // Open it from the day's agenda and rename it.
  await cell.click();
  await page.getByRole("button", { name: /Dentist/ }).click();
  await expect(sheet.getByLabel("Title")).toHaveValue("Dentist");
  await expect(sheet.getByLabel("Location")).toHaveValue("Rue du Lac 4");
  await sheet.getByLabel("Title").fill("Dentist (Léo)");
  await sheet.getByRole("button", { name: "Save" }).click();
  await expect(sheet).toBeHidden();
  await expect(cell).toContainText("Dentist (Léo)");

  // Delete it after confirming.
  await page.getByRole("button", { name: /Dentist \(Léo\)/ }).click();
  await sheet.getByRole("button", { name: "Delete" }).click();
  const confirm = page.getByRole("dialog", { name: "Delete “Dentist (Léo)”?" });
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(confirm).toBeHidden();
  await expect(cell).not.toContainText("Dentist");
  await expect(page.getByText("Nothing planned this day.")).toBeVisible();
});

test("a Family event is in every member's calendar", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const day = midMonth();

  const page = await signedIn(browser, owner);
  await page.goto("/calendar");
  await page.getByRole("button", { name: "New event" }).first().click();
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel("Title").fill("Grandma's birthday dinner");
  await sheet.locator('input[type="date"]').first().fill(day.iso);
  // New events start in my own calendar; sharing one is a choice.
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Personal/);
  await sheet.getByRole("combobox", { name: "Calendar" }).click();
  await page.getByRole("option", { name: "Family" }).click();
  await expect(sheet.getByRole("combobox", { name: "Calendar" })).toHaveText(/Family/);
  await expect(sheet.getByText("Everyone in the household can see it.")).toBeVisible();
  await sheet.getByRole("button", { name: "Add event" }).click();
  await expect(sheet).toBeHidden();
  await expect(dayCell(page, day.label)).toContainText("Grandma's birthday dinner");

  const anaPage = await signedIn(browser, ana);
  await anaPage.goto("/calendar");
  const cell = dayCell(anaPage, day.label);
  await expect(cell).toContainText("Grandma's birthday dinner");
  await cell.click();
  const row = anaPage.getByRole("button", { name: /Grandma's birthday dinner/ });
  await expect(row).toBeVisible();
  // It wears the Family badge.
  await expect(row.getByRole("img", { name: /^Family · Everyone/ })).toBeVisible();
});
