import { api, household, signedIn, useOllama } from "./helpers";
import { expect, test } from "./test";
import { ask, toolModel } from "./tool-model";

async function useModel(token: string, url: string) {
  await useOllama(token, url);
}

const inDays = (n: number) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

test("a chip under the answer opens the bill the assistant found", async ({ browser }) => {
  const model = await toolModel("list_bills", {}, "Swisscom is due soon.");
  try {
    const { owner } = await household();
    await api("POST", "/api/invoices", owner.token, {
      payee: "Swisscom",
      amount_minor: 8950,
      currency: "CHF",
      due_date: inDays(4),
    });
    await useModel(owner.token, model.url);

    const page = await signedIn(browser, owner);
    await page.goto("/");
    const sheet = await ask(page, "What do I have to pay?");
    await expect(sheet.getByText("Swisscom is due soon.")).toBeVisible();
    const chips = sheet.getByRole("list", { name: "Open what Homy found" });
    await chips.getByRole("button", { name: "Swisscom" }).click();

    await expect(page).toHaveURL(/\/money\/bills$/);
    const bill = page.getByRole("dialog", { name: "Swisscom" });
    await expect(bill).toBeVisible();
    await expect(bill.getByText("CHF 89.50")).toBeVisible();
    // Closing it does not reopen it.
    await page.keyboard.press("Escape");
    await expect(bill).toHaveCount(0);
  } finally {
    model.close();
  }
});

test("an event chip opens the calendar on that event", async ({ browser }) => {
  const day = inDays(2);
  const model = await toolModel(
    "calendar",
    { from: inDays(0), to: inDays(6) },
    "You have the dentist.",
  );
  try {
    const { owner } = await household();
    const ev = await api("POST", "/api/events", owner.token, {
      title: "Dentist",
      starts_at: `${day}T08:00:00Z`,
      ends_at: `${day}T09:00:00Z`,
      all_day: false,
    });
    expect(ev.status).toBe(201);
    await useModel(owner.token, model.url);

    const page = await signedIn(browser, owner);
    await page.goto("/");
    const sheet = await ask(page, "What's on this week?");
    await expect(sheet.getByText("You have the dentist.")).toBeVisible();
    await sheet
      .getByRole("list", { name: "Open what Homy found" })
      .getByRole("button", { name: "Dentist" })
      .click();
    await expect(page).toHaveURL(/\/calendar$/);
    await expect(page.getByRole("dialog", { name: "Dentist" })).toBeVisible();
  } finally {
    model.close();
  }
});
