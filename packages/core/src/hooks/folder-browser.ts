import type { Schemas } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

export interface BrowsedFolder {
  name: string;
  path: string;
  /** Where Homy keeps its own files. */
  homy?: boolean;
  /** `false`: it can be opened, not chosen (a mail folder that only holds folders). */
  selectable?: boolean;
  /** Known to hold no folders: there is nothing to open. */
  leaf?: boolean;
}

/** A folder and the folders directly in it. */
export interface BrowsedListing {
  /** Empty for the top. */
  path: string;
  /** The way down to it, without the top. */
  crumbs: { name: string; path: string }[];
  folders: BrowsedFolder[];
  /** How many files are directly in it, when known. */
  files?: number;
  /** `false`: this folder itself can't be chosen. */
  selectable?: boolean;
}

export interface BrowseStart {
  listing: BrowsedListing;
  selected: string | null;
}

/** Folders to choose from: a storage's, the server's or a mail account's. */
export interface FolderSource {
  list: (path: string) => Promise<BrowsedListing>;
  /** Where to open for the field's current value. */
  start: (value: string) => Promise<BrowseStart>;
  /** Make a folder in `parent`; answers what the new folder holds. */
  create?: (parent: string, name: string) => Promise<BrowsedListing>;
}

/** `photo/2019` → `photo`; empty at the top. */
export function parentFolder(path: string): string {
  const p = path.replace(/\/+$/, "");
  return p.slice(0, Math.max(0, p.lastIndexOf("/")));
}

export function childFolder(parent: string, name: string): string {
  const n = name.trim();
  return parent ? `${parent.replace(/\/+$/, "")}/${n}` : n;
}

/**
 * Open next to the current folder, with it selected; at the top when it isn't there (anymore, or
 * yet: Homy's folder is made when it's first used).
 */
export async function startAt(
  list: FolderSource["list"],
  value: string,
  parent?: string,
): Promise<BrowseStart> {
  const path = parent === undefined ? value.trim().replace(/^\/+|\/+$/g, "") : value;
  const near = parent ?? parentFolder(path);
  let listing: BrowsedListing | undefined;
  if (near) listing = await list(near).catch(() => undefined);
  listing ??= await list("");
  const there = listing.folders.some((f) => f.path === path);
  return { listing, selected: there ? path : null };
}

/** One level of a mail account's folders, which come all at once. */
export function mailListing(all: Schemas["MailFolder"][], path: string): BrowsedListing {
  const crumbs: BrowsedListing["crumbs"] = [];
  let at = all.find((f) => f.path === path);
  const selectable = !!at?.selectable;
  while (at) {
    crumbs.unshift({ name: at.name, path: at.path });
    const up = at.parent;
    at = up ? all.find((f) => f.path === up) : undefined;
  }
  return {
    path,
    crumbs,
    selectable,
    folders: all
      .filter((f) => (f.parent ?? "") === path)
      .map((f) => ({
        name: f.name,
        path: f.path,
        selectable: f.selectable,
        leaf: !all.some((c) => c.parent === f.path),
      })),
  };
}

let visits = 0;

/** Walk the folders of `source`, starting at `value`. Lives as long as the explorer is open. */
export function useFolderBrowser(source: FolderSource, value: string) {
  const qc = useQueryClient();
  // Cached for this visit only, under a number: a form's settings may hold a password.
  const [visit] = useState(() => ++visits);
  const key = (path: string) => ["folder-browser", visit, path];
  const cache = { staleTime: Number.POSITIVE_INFINITY, gcTime: 0, retry: false } as const;
  const [at, setAt] = useState<string | null>(null);
  const [picked, setPicked] = useState<string | null | undefined>();
  const start = useQuery({
    queryKey: ["folder-browser", visit],
    queryFn: () => source.start(value),
    ...cache,
  });
  const level = useQuery({
    queryKey: key(at ?? ""),
    queryFn: () => source.list(at ?? ""),
    enabled: at !== null,
    ...cache,
  });
  const go = (path: string) => {
    setAt(path);
    setPicked(null);
  };
  const create = useMutation({
    mutationFn: async (name: string) => {
      if (!source.create) throw new Error("read-only");
      return source.create(listing?.path ?? "", name);
    },
    onSuccess: (made) => {
      qc.setQueryData(key(made.path), made);
      go(made.path);
    },
  });
  const now = at === null ? start : level;
  const listing = at === null ? start.data?.listing : level.data;
  return {
    listing,
    /** The selected folder's path, `null` for none. */
    selected: picked === undefined ? (start.data?.selected ?? null) : picked,
    select: setPicked,
    go,
    error: now.isFetching ? null : now.error,
    retry: () => void now.refetch(),
    create,
  };
}
