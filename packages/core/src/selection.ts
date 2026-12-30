/**
 * - `only`: this item alone.
 * - `toggle`: added, or taken out (Cmd/Ctrl + click, any click in select mode).
 * - `range`: what is between the anchor and this item, instead of the selection.
 * - `extend`: the same, beside what was picked before (Shift + click in select mode). Until another
 *   item is picked, the next one moves the end of the range: further, or back.
 */
export type SelectHow = "only" | "toggle" | "range" | "extend";

export interface Picked {
  selected: string[];
  /** Where a range starts: the last item picked by itself. */
  anchor: string | null;
  /** What the range brought, which goes when its end moves. */
  ranged: string[];
}

export const NOTHING_PICKED: Picked = { selected: [], anchor: null, ranged: [] };

/** The selection once a range takes the place of the last one. What was picked before it stays. */
export function moveRange(selected: Iterable<string>, ranged: string[], range: string[]) {
  const last = new Set(ranged);
  const kept = new Set([...selected].filter((id) => !last.has(id)));
  return {
    selected: [...new Set([...kept, ...range])],
    ranged: range.filter((id) => !kept.has(id)),
  };
}

/** The selection after a click on `id`, in a list shown in this order. */
export function selectItems(order: string[], now: Picked, id: string, how: SelectHow): Picked {
  const { selected, anchor } = now;
  if (how === "toggle") {
    const next = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id];
    return { selected: next, anchor: id, ranged: [] };
  }
  if (how === "only") return { selected: [id], anchor: id, ranged: [] };
  // Nothing picked: nothing to extend.
  const lost = anchor === null || (how === "extend" && !selected.length);
  const from = lost ? -1 : order.indexOf(anchor);
  const to = order.indexOf(id);
  if (anchor === null || from < 0 || to < 0) {
    const kept = how === "extend" ? selected.filter((x) => x !== id) : [];
    return { selected: [...kept, id], anchor: id, ranged: [] };
  }
  const range = order.slice(Math.min(from, to), Math.max(from, to) + 1);
  if (how === "range")
    return { selected: range, anchor, ranged: range.filter((x) => x !== anchor) };
  return { ...moveRange(selected, now.ranged, range), anchor };
}
