import { useIsGuest } from "@homy/core";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import { create } from "zustand";
import { useModules } from "@/apps";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Kbd, KbdGroup } from "@/components/ui/kbd";
import { MOD } from "@/lib/keys";

const useHelp = create<{ open: boolean }>(() => ({ open: false }));

/** List the shortcuts, as `?` does. */
export const showShortcuts = () => useHelp.setState({ open: true });

/** How long `g` waits for its letter. */
const SEQUENCE_MS = 1500;

/** Pages outside the navigation, after `g`. Module letters come from their `key`. */
const JOBS = { key: "j", to: "/jobs", label: "jobs.title" };
const SETTINGS: { key: string; to: string; label: string }[] = [
  { key: ",", to: "/settings", label: "nav.settings" },
  { key: "l", to: "/shared", label: "shared.title" },
  { key: "h", to: "/household", label: "nav.householdSettings" },
];

/** True when a key press belongs to what the member is typing or to an open dialog or menu. */
export function busy(e: KeyboardEvent): boolean {
  if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return true;
  const el = e.target as HTMLElement | null;
  if (el?.closest("input, textarea, select, [contenteditable=true], [role=textbox]")) return true;
  // An open dialog, sheet, menu, popover or select keeps its keys.
  return !!document.querySelector(
    "[role=dialog], [role=alertdialog], [data-radix-popper-content-wrapper]",
  );
}

/** The id of the main region: "Skip to content" and navigation move focus there. */
export const MAIN_ID = "main";

/** Focus the page's main region without scrolling it, so the next Tab starts in the page. */
export function focusMain() {
  document.getElementById(MAIN_ID)?.focus({ preventScroll: true });
}

/** "Skip to content": the first stop of Tab on every screen, hidden until focused. */
export function SkipLink() {
  const { t } = useTranslation();
  return (
    <a
      href={`#${MAIN_ID}`}
      onClick={(e) => {
        e.preventDefault();
        focusMain();
      }}
      className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-full focus:bg-primary focus:px-4 focus:py-2.5 focus:text-sm focus:font-medium focus:text-primary-foreground"
    >
      {t("keyboard.skip")}
    </a>
  );
}

/**
 * Moves focus to the page when the member opens another module from the navigation, the palette
 * or a shortcut, so Tab continues in the new page instead of back at the top of the sidebar.
 * Moves inside a module (a folder, a tab) keep focus where it is.
 */
export function useFocusOnNavigate() {
  const module = useLocation({ select: (l) => l.pathname.split("/")[1] ?? "" });
  // Only a move the member made (a click, a key) moves focus: never a redirect or the first load.
  const lastInput = useRef(0);
  useEffect(() => {
    const mark = () => {
      lastInput.current = Date.now();
    };
    window.addEventListener("keydown", mark, true);
    window.addEventListener("pointerdown", mark, true);
    return () => {
      window.removeEventListener("keydown", mark, true);
      window.removeEventListener("pointerdown", mark, true);
    };
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the module changes
  useEffect(() => {
    if (Date.now() - lastInput.current > 2000) return;
    const el = document.activeElement;
    if (!el || el === document.body || el.closest("nav, [data-shell-nav]")) focusMain();
  }, [module]);
}

/**
 * Shift+F10 or the Menu key opens the context menu of what has focus, as a right click does, with
 * its first action focused. Every item with a context menu gets it from the keyboard this way.
 */
export function useKeyboardContextMenu() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!((e.key === "F10" && e.shiftKey) || e.key === "ContextMenu") || e.defaultPrevented)
        return;
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body || el.closest("input, textarea, [contenteditable=true]"))
        return;
      const box = el.getBoundingClientRect();
      const opened = !el.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          clientX: box.left + Math.min(box.width / 2, 24),
          clientY: box.top + box.height / 2,
        }),
      );
      if (!opened) return;
      e.preventDefault();
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLElement>("[role=menu] [role=menuitem]:not([data-disabled])")
          ?.focus(),
      );
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

/**
 * Arrow keys in a collection, so a long list or grid is not walked one Tab at a time:
 * - `data-arrow-nav` on the container, `data-arrow-item` on each item (a grid of photos): ←/→ go
 *   to the previous or next item, ↑/↓ to the closest item in the row above or below.
 * - `data-arrow-nav="rows"` on a list: each `li` is a row and its first control the item, so a row
 *   needs no marker; ↑/↓ go to the row above or below.
 * Home and End go to the first and last item. Tab still moves on to the next control.
 */
export function useArrowNavigation() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if (!["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key))
        return;
      const target = e.target as HTMLElement | null;
      if (!target || target.closest("input, textarea, select, [contenteditable=true]")) return;
      const box = target.closest<HTMLElement>("[data-arrow-nav]");
      if (!box) return;
      const items = itemsOf(box);
      const i = items.findIndex((el) => el === target || rowOf(el, box)?.contains(target));
      if (i < 0) return;
      const rows = box.dataset.arrowNav === "rows";
      if (rows && (e.key === "ArrowLeft" || e.key === "ArrowRight")) return;
      const next = rows
        ? pick(
            items,
            i,
            e.key === "ArrowUp" ? "ArrowLeft" : e.key === "ArrowDown" ? "ArrowRight" : e.key,
          )
        : pick(items, i, e.key);
      if (!next || next === target) return;
      e.preventDefault();
      next.focus();
      next.scrollIntoView({ block: "nearest" });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

const FOCUSABLE = "button:not([disabled]), a[href], [tabindex]:not([tabindex='-1'])";

/** The items of a collection, in order: only its own (not a nested collection's), on screen. */
function itemsOf(box: HTMLElement): HTMLElement[] {
  const own = (el: Element) => el.parentElement?.closest("[data-arrow-nav]") === box;
  const items =
    box.dataset.arrowNav === "rows"
      ? [...box.querySelectorAll("li")]
          .filter((li) => own(li) && !li.parentElement?.closest("li"))
          .map((li) => li.querySelector<HTMLElement>(FOCUSABLE))
      : [...box.querySelectorAll<HTMLElement>("[data-arrow-item]")].filter(own);
  return items.filter((el): el is HTMLElement => !!el && el.offsetParent !== null);
}

/** The row an item is in, in a list of rows. */
function rowOf(item: HTMLElement, box: HTMLElement): HTMLElement | null {
  return box.dataset.arrowNav === "rows" ? item.closest("li") : null;
}

/** The item an arrow key goes to from `items[i]`, by where the items are on screen. */
function pick(items: HTMLElement[], i: number, key: string): HTMLElement | undefined {
  if (key === "Home") return items[0];
  if (key === "End") return items[items.length - 1];
  if (key === "ArrowLeft") return items[i - 1];
  if (key === "ArrowRight") return items[i + 1];
  const start = items[i];
  if (!start) return undefined;
  const from = start.getBoundingClientRect();
  const x = from.left + from.width / 2;
  const down = key === "ArrowDown";
  // The nearest row below (or above), then the item in it closest to the same column.
  let best: HTMLElement | undefined;
  let bestRow = Number.POSITIVE_INFINITY;
  let bestDx = Number.POSITIVE_INFINITY;
  for (const el of items) {
    const r = el.getBoundingClientRect();
    const row = down ? r.top - from.bottom : from.top - r.bottom;
    if (row < -from.height / 2) continue;
    if (el === start) continue;
    const dy = Math.max(row, 0);
    const dx = Math.abs(r.left + r.width / 2 - x);
    if (dy < bestRow - 1 || (Math.abs(dy - bestRow) <= 1 && dx < bestDx)) {
      best = el;
      bestRow = dy;
      bestDx = dx;
    }
  }
  return best;
}

/**
 * Shortcuts everywhere: `g` then a letter opens a module or settings, `?` lists the shortcuts.
 * A page with shortcuts of its own marks its root `data-page-shortcuts` and handles `?` itself.
 */
export function KeyboardShortcuts() {
  const { t } = useTranslation();
  const modules = useModules();
  const guest = useIsGuest();
  const others = useMemo(() => (guest ? SETTINGS : [JOBS, ...SETTINGS]), [guest]);
  const navigate = useNavigate();
  const open = useHelp((s) => s.open);
  const setOpen = (open: boolean) => useHelp.setState({ open });
  const pending = useRef(0);
  useKeyboardContextMenu();
  useArrowNavigation();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (busy(e)) {
        pending.current = 0;
        return;
      }
      const key = e.key.toLowerCase();
      if (pending.current && Date.now() - pending.current < SEQUENCE_MS) {
        pending.current = 0;
        const to =
          modules.find((m) => m.key === key)?.path ?? others.find((s) => s.key === key)?.to;
        if (to) {
          e.preventDefault();
          void navigate({ to });
        }
        return;
      }
      pending.current = 0;
      if (key === "g" && !e.shiftKey) pending.current = Date.now();
      // A page with its own shortcuts (`data-page-shortcuts`, Files) shows them on `?` instead.
      else if (e.key === "?" && !document.querySelector("[data-page-shortcuts]")) {
        e.preventDefault();
        showShortcuts();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [modules, others, navigate]);

  const general: [string[][], string][] = [
    [[["Tab"], ["⇧", "Tab"]], "keyboard.tab"],
    [[["Enter"], ["Space"]], "keyboard.activate"],
    [[["Esc"]], "keyboard.close"],
    [[["⇧", "F10"]], "keyboard.menu"],
    [[[MOD, "K"]], "keyboard.palette"],
    [[["?"]], "keyboard.help"],
  ];
  const go: [string, string][] = [
    ...modules.filter((m) => m.key).map((m) => [m.key, `nav.${m.id}`] as [string, string]),
    ...others.map((s) => [s.key, s.label] as [string, string]),
  ];

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>{t("keyboard.title")}</DialogTitle>
          <DialogDescription>{t("keyboard.hint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <dl className="grid gap-2 text-sm">
            {general.map(([combos, label]) => (
              <div key={label} className="flex items-center justify-between gap-4">
                <dt>{t(label)}</dt>
                <dd className="flex flex-wrap justify-end gap-1.5">
                  {combos.map((combo) => (
                    <KbdGroup key={combo.join("+")}>
                      {combo.map((k) => (
                        <Kbd key={k}>{k}</Kbd>
                      ))}
                    </KbdGroup>
                  ))}
                </dd>
              </div>
            ))}
          </dl>
          <h3 className="mt-2 text-sm font-medium">{t("keyboard.goTo")}</h3>
          <dl className="grid gap-2 text-sm">
            {go.map(([key, label]) => (
              <div key={key} className="flex items-center justify-between gap-4">
                <dt>{t(label)}</dt>
                <dd>
                  <KbdGroup>
                    <Kbd>G</Kbd>
                    <Kbd>{key.toUpperCase()}</Kbd>
                  </KbdGroup>
                </dd>
              </div>
            ))}
          </dl>
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
