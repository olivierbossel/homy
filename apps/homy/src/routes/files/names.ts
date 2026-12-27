import { type FilesItem, filesSpaceFolder, splitFilesPath, useSpaces } from "@homy/core";
import { useMemo } from "react";
import { useSpaceName } from "@/components/spaces";

/** A folder on the way down a path: its name as the member reads it, and its real path. */
export interface PathSegment {
  name: string;
  path: string;
}

/**
 * Names for paths. A path starts with the folder its space has on a storage (`shared`, `Ana`,
 * `spaces/Parents`); the page shows the space's own name instead: Family, Mine, Parents.
 */
export function useFilesNames() {
  const spaces = useSpaces().data;
  const nameOf = useSpaceName();
  const known = useMemo(() => new Map((spaces ?? []).map((s) => [s.folder, s])), [spaces]);

  /** From the space down to the item. The space is one step, even when its folder is two. */
  const segments = (path: string): PathSegment[] => {
    const folder = filesSpaceFolder(path);
    if (!folder) return [];
    const space = known.get(folder);
    const rest = splitFilesPath(path.slice(folder.length));
    return [
      { name: space ? nameOf(space) : (splitFilesPath(folder).at(-1) ?? ""), path: folder },
      ...rest.map((name, i) => ({ name, path: [folder, ...rest.slice(0, i + 1)].join("/") })),
    ];
  };
  const label = (path: string, separator = "/") =>
    segments(path)
      .map((s) => s.name)
      .join(separator);
  /** The spaces a member may mean by `name`, as they would type it. */
  const named = (name: string) =>
    [...known.values()].filter((s) => nameOf(s).toLowerCase() === name.toLowerCase());

  return {
    segments,
    label,
    /** The last name of a path, `""` for the top. */
    last: (path: string) => segments(path).at(-1)?.name ?? "",
    /** An item's name: a space's own name, anything else as it is. */
    of: (item: FilesItem) =>
      item.type === "folder" && item.kind === "space" ? label(item.path) : item.name,
    /** The space a path is in. */
    space: (path: string) => known.get(filesSpaceFolder(path)),
    /** A path to edit by hand: with names, or as it is when two spaces have the same name. */
    toType: (path: string) => {
      const [space] = segments(path);
      return !space || named(space.name).length === 1 ? label(path) : path;
    },
    /** The path meant by what was typed: `Family/Photos`, or a real path like `shared/Photos`. */
    fromTyped: (typed: string) => {
      const parts = splitFilesPath(typed.trim());
      const path = parts.join("/");
      if (known.has(filesSpaceFolder(path))) return path;
      const [space, ...others] = named(parts[0] ?? "");
      return space && !others.length ? [space.folder, ...parts.slice(1)].join("/") : path;
    },
  };
}
