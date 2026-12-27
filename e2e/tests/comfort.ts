import type { Page } from "@playwright/test";

/**
 * Controls that are too small to click or tap comfortably (DESIGN.md → Simple first): 40px with a
 * mouse, 44px on a touch screen; 32px and 40px for the ones marked `data-compact` or inside a chip.
 * The hit area counts, so a small checkbox with a wide `::after` or its own label is fine. Links
 * in a sentence follow the text.
 */
export async function smallControls(page: Page): Promise<string[]> {
  return page.evaluate(async () => {
    // A menu or a window that is still growing measures too small.
    const running = document
      .getAnimations()
      .filter((a) => a.effect?.getComputedTiming().endTime !== Infinity);
    await Promise.allSettled(running.map((a) => a.finished));
    const coarse = matchMedia("(any-pointer: coarse)").matches;
    const [min, compact] = coarse ? [44, 40] : [40, 32];
    const px = (v: string) => Number.parseFloat(v) || 0;
    const out = new Set<string>();
    const all = document.querySelectorAll<HTMLElement>(
      "button, a[href], input:not([type=hidden]), select, textarea, [role=menuitem], [role=menuitemcheckbox], [role=menuitemradio], [role=option], [role=tab]",
    );
    for (const el of all) {
      const style = getComputedStyle(el);
      let { width, height } = el.getBoundingClientRect();
      // Not shown, or only for screen readers.
      if (width < 2 || height < 2 || style.visibility === "hidden" || el.closest(".sr-only"))
        continue;
      if (el.closest("[aria-hidden=true], [inert]")) continue;
      if (style.display === "inline" || el.closest("p")) continue;
      const after = getComputedStyle(el, "::after");
      if (after.position === "absolute" && after.content !== "none" && after.opacity !== "0") {
        width += Math.max(0, -px(after.left)) + Math.max(0, -px(after.right));
        height += Math.max(0, -px(after.top)) + Math.max(0, -px(after.bottom));
      }
      const label = (el as HTMLInputElement).labels?.[0] ?? el.closest("label");
      if (label) {
        const box = label.getBoundingClientRect();
        width = Math.max(width, box.width);
        height = Math.max(height, box.height);
      }
      const need = el.closest("[data-compact]") ? compact : min;
      if (width >= need - 0.5 && height >= need - 0.5) continue;
      const name = (el.getAttribute("aria-label") || el.textContent || el.id || "").trim();
      out.add(
        `${el.tagName.toLowerCase()} "${name.slice(0, 40)}" ${Math.round(width)}×${Math.round(height)}`,
      );
    }
    return [...out];
  });
}

/** How far the page scrolls sideways (0: it fits). */
export const sideways = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
