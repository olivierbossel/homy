/**
 * - `only`: this item alone.
 * - `toggle`: added, or taken out (Cmd/Ctrl + click, any click in select mode).
 * - `range`: what is between the anchor and this item, instead of the selection.
 * - `extend`: the same, added to the selection (Shift + click in select mode).
 */
export type SelectHow = "only" | "toggle" | "range" | "extend";

/**
 * The selection after a click on `id`, in a list shown in this order. The anchor is where the
 * next range starts.
 */
export function selectItems(
  order: string[],
  selected: string[],
  anchor: string | null,
  id: string,
  how: SelectHow,
): { selected: string[]; anchor: string | null } {
  if (how === "toggle") {
    const next = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id];
    return { selected: next, anchor: id };
  }
  // Nothing picked: nothing to extend.
  const lost = anchor === null || (how === "extend" && !selected.length);
  const from = lost ? -1 : order.indexOf(anchor);
  const to = order.indexOf(id);
  const ranged = (how === "range" || how === "extend") && from >= 0 && to >= 0;
  const range = ranged ? order.slice(Math.min(from, to), Math.max(from, to) + 1) : [id];
  return {
    selected: how === "extend" ? [...new Set([...selected, ...range])] : range,
    anchor: ranged ? anchor : id,
  };
}
