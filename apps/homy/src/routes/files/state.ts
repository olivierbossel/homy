import {
  type FilesItem,
  type FilesSort,
  filesItems,
  NOTHING_PICKED,
  type Picked,
  parentFilesPath,
  type SelectHow,
  selectItems,
  useFilesTree,
} from "@homy/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { deviceStorage } from "@/platform/storage";

export type FilesView = "list" | "icons" | "columns";
export type IconSize = "small" | "medium" | "large";
export type SplitMode = "side" | "stack";

export const ICON_PX: Record<IconSize, number> = { small: 116, medium: 156, large: 216 };

/** A preference kept on this device (localStorage, which the Tauri app keeps too). */
export function useLocalPref<T extends string>(key: string, fallback: T, allowed: readonly T[]) {
  const full = `homy.files.${key}`;
  const [value, setValue] = useState<T>(() => {
    const saved = deviceStorage?.getItem(full);
    return saved && (allowed as readonly string[]).includes(saved) ? (saved as T) : fallback;
  });
  const set = useCallback(
    (v: T) => {
      setValue(v);
      try {
        deviceStorage.setItem(full, v);
      } catch {
        // Private mode: the choice lasts for the visit.
      }
    },
    [full],
  );
  return [value, set] as const;
}

interface Selection extends Picked {
  cursor: string | null;
}
const NONE: Selection = { ...NOTHING_PICKED, cursor: null };
const alone = (path: string): Selection => ({
  selected: [path],
  anchor: path,
  ranged: [],
  cursor: path,
});

export interface Pane {
  path: string;
  /** Nothing is above this folder. */
  top: boolean;
  /** Go to a folder (adds to this pane's history). */
  go: (path: string) => void;
  back: () => void;
  forward: () => void;
  canBack: boolean;
  canForward: boolean;
  up: () => void;
  /** Open the folder of `path` with it selected. */
  reveal: (path: string) => void;
  view: FilesView;
  setView: (v: FilesView) => void;
  sort: FilesSort;
  setSort: (s: FilesSort) => void;
  tree: ReturnType<typeof useFilesTree>;
  /** Folders then files, in display order. */
  items: FilesItem[];
  selected: string[];
  /** The item the keyboard is on. */
  cursor: string | null;
  select: (path: string, how: SelectHow) => void;
  setSelected: (paths: string[]) => void;
  selectAll: () => void;
  clear: () => void;
  /** The selected items, in display order. */
  selection: FilesItem[];
}

/**
 * One explorer pane: where it is, its own back/forward history, view, sort and selection.
 * `path` and `view` live in the URL (so a pane can be linked to); `onPath`/`onView` write them.
 * `top` is where the way up ends: `""`, or the only space shown.
 */
export function usePane(
  id: "1" | "2",
  urlPath: string,
  top: string,
  onPath: (p: string) => void,
  urlView: FilesView | undefined,
  onView: (v: FilesView) => void,
  enabled = true,
): Pane {
  const path = urlPath || top;
  const [history, setHistory] = useState<{ stack: string[]; at: number }>({
    stack: [path],
    at: 0,
  });
  const [savedView, saveView] = useLocalPref<FilesView>(`view${id}`, "list", [
    "list",
    "icons",
    "columns",
  ]);
  const view = urlView ?? savedView;
  const [sortKey, setSortKey] = useLocalPref("sort", "name", ["name", "size", "modified", "kind"]);
  const [sortDir, setSortDir] = useLocalPref("sortDir", "asc", ["asc", "desc"]);
  const sort = useMemo(
    () => ({ key: sortKey, desc: sortDir === "desc" }) as FilesSort,
    [sortKey, sortDir],
  );
  const tree = useFilesTree(path, enabled);
  const items = useMemo(() => filesItems(tree.data, sort), [tree.data, sort]);
  const [sel, setSel] = useState<Selection>(NONE);
  // Going up lands on the folder we came from, as file managers do.
  const landOn = useRef<string | null>(null);

  // A path changed from outside (a link, the URL) joins the history; the selection is per folder.
  useEffect(() => {
    setHistory((h) =>
      h.stack[h.at] === path ? h : { stack: [...h.stack.slice(0, h.at + 1), path], at: h.at + 1 },
    );
    const from = landOn.current;
    landOn.current = null;
    setSel(from ? alone(from) : NONE);
  }, [path]);

  const order = useMemo(() => items.map((i) => i.path), [items]);
  const go = useCallback(
    (to: string) => {
      const p = to || top;
      if (p === path) return;
      setHistory((h) => ({ stack: [...h.stack.slice(0, h.at + 1), p], at: h.at + 1 }));
      onPath(p);
    },
    [path, top, onPath],
  );
  const move = (step: number) => {
    const at = history.at + step;
    const p = history.stack[at];
    if (p === undefined) return;
    setHistory({ ...history, at });
    onPath(p);
  };

  const selection = useMemo(
    () => items.filter((i) => sel.selected.includes(i.path)),
    [items, sel.selected],
  );

  return {
    path,
    top: path === top,
    go,
    back: () => move(-1),
    forward: () => move(1),
    canBack: history.at > 0,
    canForward: history.at < history.stack.length - 1,
    reveal: (p) => {
      const parent = parentFilesPath(p);
      if (parent === path) {
        setSel(alone(p));
        return;
      }
      landOn.current = p;
      go(parent);
    },
    up: () => {
      if (path === top) return;
      landOn.current = path;
      go(parentFilesPath(path));
    },
    view,
    setView: (v) => {
      saveView(v);
      onView(v);
    },
    sort,
    setSort: (s) => {
      setSortKey(s.key);
      setSortDir(s.desc ? "desc" : "asc");
    },
    tree,
    items,
    selected: sel.selected,
    cursor: sel.cursor,
    select: (p, how) => setSel({ ...selectItems(order, sel, p, how), cursor: p }),
    setSelected: (paths) => {
      const last = paths.at(-1) ?? null;
      setSel({ selected: paths, anchor: last, ranged: [], cursor: last });
    },
    selectAll: () =>
      setSel({ ...sel, selected: order, anchor: sel.anchor ?? order[0] ?? null, ranged: [] }),
    clear: () => setSel(NONE),
    selection,
  };
}
