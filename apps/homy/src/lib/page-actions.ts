import { type RefObject, useEffect, useRef } from "react";
import type { ItemAction } from "@/components/item-menu";

/** The headers on screen, each with what it offers now. The last one is the page's. */
const headers: RefObject<ItemAction[]>[] = [];

/** Offer a page's actions in the command palette too, as long as its header is there. */
export function usePublishActions(actions: ItemAction[]) {
  const latest = useRef(actions);
  latest.current = actions;
  useEffect(() => {
    headers.push(latest);
    return () => {
      headers.splice(headers.indexOf(latest), 1);
    };
  }, []);
}

/**
 * What the page on screen offers right now, submenus opened out ("Split › Side by side"). Left out:
 * what can't be used now, and what deletes.
 */
export function pageActions(): ItemAction[] {
  const flat = (actions: ItemAction[], above = ""): ItemAction[] =>
    actions.flatMap((a) => {
      if (a.disabled || a.destructive) return [];
      const label = above + a.label;
      return a.items
        ? flat(
            a.items.map((i) => ({ ...i, icon: i.icon ?? a.icon })),
            `${label} › `,
          )
        : [{ ...a, label }];
    });
  return flat(headers.at(-1)?.current ?? []);
}
