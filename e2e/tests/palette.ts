import type { Browser } from "@playwright/test";
import { type Member, signedIn } from "./helpers";
import { expect, type Page } from "./test";

/** The command palette, as a member uses it: with the keyboard alone. */
export const palette = (page: Page) => page.getByRole("dialog", { name: "Search and commands" });
export const field = (page: Page) => palette(page).getByRole("combobox");
export const option = (page: Page, name: string | RegExp) =>
  palette(page).getByRole("option", { name });
/** The row Enter picks. */
export const current = (page: Page) => palette(page).locator('[role=option][aria-selected="true"]');

/** Open the palette, as a member does, and type. */
export async function type(page: Page, text: string) {
  await page.keyboard.press("ControlOrMeta+k");
  await expect(field(page)).toBeFocused();
  await page.keyboard.type(text);
}

/** Load a page and wait for the app: before that, nothing hears the keyboard. */
export async function open(page: Page, path: string) {
  await page.goto(path);
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
}

export async function start(browser: Browser, member: Member, path = "/") {
  const page = await signedIn(browser, member);
  await open(page, path);
  return page;
}
