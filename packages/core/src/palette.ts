import { useCallback, useEffect, useState } from "react";
import { useMe } from "./hooks/households";
import { useHomy, useSession } from "./provider";
import type { KeyValueStorage } from "./storage";

/** The command palette: what matches what the member types, in which order, and what they use. */

/** A text without case or accents, its words separated by one space. */
export const foldText = (s: string) =>
  s
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();

/**
 * How well a text answers a query, from 0 (not at all) to 1 (the same words). Every word of the
 * query must be in the text: at the start of one of its words, or inside one (much weaker, and only
 * from 3 letters).
 */
export function matchScore(text: string, query: string): number {
  const t = foldText(text);
  const q = foldText(query);
  if (!q || !t) return 0;
  if (t === q) return 1;
  if (t.startsWith(q)) return 0.9;
  const padded = ` ${t}`;
  if (padded.includes(` ${q}`)) return 0.8;
  let score = 0.7;
  for (const word of q.split(" ")) {
    if (padded.includes(` ${word}`)) continue;
    if (word.length < 3 || !t.includes(word)) return 0;
    score = 0.3;
  }
  return score;
}

/** Something the palette can do or open, as far as finding it goes. */
export interface Findable {
  id: string;
  label: string;
  /** Where it is ("Money", "Settings"): "money budget" finds the budget. */
  hint?: string;
  /** Other words for it. */
  keywords?: string;
}

/** How often and when each command was last chosen. Ids only: never what the member typed. */
export type Uses = Record<string, { n: number; at: number }>;

const DAY = 86_400_000;

/** What using a command is worth: up to 0.15, less as time passes. Never enough to beat a better match of a word. */
export function habitWeight(use: { n: number; at: number } | undefined, now: number): number {
  if (!use) return 0;
  const often = Math.min(use.n, 10) / 10;
  const lately = 1 / (1 + Math.max(0, now - use.at) / (14 * DAY));
  return 0.15 * often * lately + 0.0001 * lately;
}

/** The items that match, best first; as given when nothing tells them apart. */
export function rankItems<T extends Findable>(
  items: readonly T[],
  query: string,
  uses: Uses = {},
  now = Date.now(),
): T[] {
  return items
    .map((item, i) => {
      const score = Math.max(
        matchScore(item.label, query),
        0.75 * matchScore(`${item.hint ?? ""} ${item.label}`, query),
        0.7 * matchScore(item.keywords ?? "", query),
      );
      return { item, i, score, total: score + habitWeight(uses[item.id], now) };
    })
    .filter((x) => x.score > 0)
    .sort((a, b) => b.total - a.total || a.i - b.i)
    .map((x) => x.item);
}

/** How many commands are remembered: the least recent ones go first. */
const MAX_USES = 200;

export function countUse(uses: Uses, id: string, now = Date.now()): Uses {
  const next = { ...uses, [id]: { n: (uses[id]?.n ?? 0) + 1, at: now } };
  return Object.fromEntries(
    Object.entries(next)
      .sort(([, a], [, b]) => b.at - a.at)
      .slice(0, MAX_USES),
  );
}

const usesKey = "homy.palette.uses";

/** What is saved under a key, for each member and household; nothing when it can't be read. */
async function load<T>(storage: KeyValueStorage, key: string): Promise<Record<string, T>> {
  try {
    const v = JSON.parse((await storage.getItem(key)) ?? "{}") as unknown;
    return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, T>) : {};
  } catch {
    return {};
  }
}

/** Whose memory this is: a member in a household. */
export function usePaletteOwner(): string | null {
  const user = useMe().data?.user.id;
  const hid = useSession((s) => s.householdId);
  return user && hid ? `${user}:${hid}` : null;
}

/** The commands the member chooses, kept on this device. */
export function usePaletteUses(): { uses: Uses; used: (id: string) => void } {
  const { storage } = useHomy();
  const owner = usePaletteOwner();
  const [uses, setUses] = useState<Uses>({});
  useEffect(() => {
    let stale = false;
    setUses({});
    if (owner) void load<Uses>(storage, usesKey).then((all) => !stale && setUses(all[owner] ?? {}));
    return () => {
      stale = true;
    };
  }, [storage, owner]);
  const used = useCallback(
    (id: string) => {
      if (!owner) return;
      void load<Uses>(storage, usesKey).then((all) => {
        const next = countUse(all[owner] ?? {}, id);
        setUses(next);
        return storage.setItem(usesKey, JSON.stringify({ ...all, [owner]: next }));
      });
    },
    [storage, owner],
  );
  return { uses, used };
}
