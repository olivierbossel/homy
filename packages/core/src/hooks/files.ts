import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { keys } from "./keys";

export type FilesTree = Schemas["Tree"];
export type FilesFolder = Schemas["TreeFolder"];
export type FilesFile = Schemas["TreeFile"];
export type FilesFolderKind = Schemas["FolderKind"];
/** A file or a folder of the Files view. */
export type FilesItem = ({ type: "folder" } & FilesFolder) | ({ type: "file" } & FilesFile);

/** One folder of the Files view (`""` for the top): its sub-folders and files. */
export function useFilesTree(path: string, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.files(hid, path),
    queryFn: async () => unwrap(await api.GET("/api/files/tree", { params: { query: { path } } })),
    placeholderData: keepPreviousData,
    enabled,
  });
}

/** A small JPEG of a file that has one (`has_thumb`); cached for the session. */
export function useFilesThumb(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-thumb", id],
    enabled: !!id,
    staleTime: Number.POSITIVE_INFINITY,
    retry: false,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/files/{id}/thumbnail", {
          params: { path: { id: id ?? "" } },
          parseAs: "blob",
        }),
      ) as unknown as Blob,
  });
}

/** A file's bytes, to preview (`null` fetches nothing). */
export function useFilesContent(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-content", id],
    enabled: !!id,
    staleTime: 60_000,
    gcTime: 60_000,
    retry: false,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/files/{id}/content", {
          params: { path: { id: id ?? "" } },
          parseAs: "blob",
        }),
      ) as unknown as Blob,
  });
}

/** A folder as a ZIP (`""` for the files of every selected space), a selection as a ZIP, and one
 * file, to save. */
export function useFilesDownload() {
  const api = useApi();
  return {
    zip: async (path: string): Promise<Blob> =>
      unwrap(
        await api.GET("/api/files/zip", { params: { query: { path } }, parseAs: "blob" }),
      ) as unknown as Blob,
    zipSelection: async (paths: string[]): Promise<Blob> =>
      unwrap(
        await api.POST("/api/files/zip", { body: { paths }, parseAs: "blob" }),
      ) as unknown as Blob,
    file: async (id: string): Promise<Blob> =>
      unwrap(
        await api.GET("/api/files/{id}/content", {
          params: { path: { id }, query: { download: true } },
          parseAs: "blob",
        }),
      ) as unknown as Blob,
  };
}

/** `"shared/Photos"` → `["shared", "Photos"]`. */
export function splitFilesPath(path: string): string[] {
  return path.split("/").filter(Boolean);
}

/** The folder of the space a path is in: `shared`, `Ana` or `spaces/Parents`. `spaces` alone only
 * holds the shared spaces on a storage: it is no place in the app. */
export function filesSpaceFolder(path: string): string {
  const parts = splitFilesPath(path);
  if (parts[0] === "spaces") return parts.length > 1 ? parts.slice(0, 2).join("/") : "";
  return parts[0] ?? "";
}

/** Where a space opens: its Files area (`shared/Files`). `""` outside of a space. */
export function filesRoot(path: string): string {
  const space = filesSpaceFolder(path);
  return space && `${space}/Files`;
}

/** Whether a path is in the Files area of a space, which is all the Files page shows. */
export function inFilesArea(path: string): boolean {
  const root = filesRoot(path);
  return !!root && (path === root || path.startsWith(`${root}/`));
}

/** The folder a link opens: the one asked for, the Files area of its space when it is a space or
 * something of another app, or the top. */
export function filesPlace(path: string | undefined): string {
  if (!path) return "";
  return inFilesArea(path) ? path : filesRoot(path);
}

/** The folder a path is in: `"shared/Files/a/b"` → `"shared/Files/a"`. The Files area of a space
 * is at the top, so `"shared/Files"` → `""`. */
export function parentFilesPath(path: string): string {
  if (path === filesSpaceFolder(path) || path === filesRoot(path)) return "";
  return splitFilesPath(path).slice(0, -1).join("/");
}

/** The paths from the top down to `path`: `"shared/Files/a"` → `["", "shared/Files",
 * "shared/Files/a"]`; a space and its Files area are one step. */
export function filesPathChain(path: string): string[] {
  const root = filesRoot(path);
  if (!root) return [""];
  const rest = inFilesArea(path) ? splitFilesPath(path.slice(root.length)) : [];
  return ["", root, ...rest.map((_, i) => [root, ...rest.slice(0, i + 1)].join("/"))];
}

export type FilesSortKey = "name" | "size" | "modified" | "kind";
export interface FilesSort {
  key: FilesSortKey;
  desc: boolean;
}

/** What a file is, for icons, the Kind column and previews. */
export type FilesType =
  "image" | "video" | "audio" | "pdf" | "text" | "spreadsheet" | "archive" | "other";

const MARKDOWN_EXT = new Set(["md", "markdown"]);
const CSV_EXT = new Set(["csv", "tsv"]);
/** Code Homy colors, by extension. */
const CODE_EXT: Record<string, CodeLanguage> = {
  html: "html",
  htm: "html",
  css: "css",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "jsx",
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  tsx: "tsx",
  vue: "vue",
  php: "php",
  json: "json",
  xml: "xml",
  svg: "xml",
  yaml: "yaml",
  yml: "yaml",
  sql: "sql",
  py: "python",
  rs: "rust",
  sh: "shell",
  bash: "shell",
  zsh: "shell",
};
const PLAIN_EXT = new Set(["txt", "log", "ini", "toml", "conf", "env", "ics", "vcf", "srt"]);

export type CodeLanguage =
  | "html"
  | "css"
  | "javascript"
  | "jsx"
  | "typescript"
  | "tsx"
  | "vue"
  | "php"
  | "json"
  | "xml"
  | "yaml"
  | "sql"
  | "python"
  | "rust"
  | "shell"
  | "markdown";

/** The language a file is written in, to color it; `null` for plain text. */
export function codeLanguage(name: string): CodeLanguage | null {
  const ext = fileExtension(name);
  return MARKDOWN_EXT.has(ext) ? "markdown" : (CODE_EXT[ext] ?? null);
}

/** What the app edits a file with; `null` when it can't. */
export type EditorKind = "markdown" | "csv" | "code" | "picture" | "pdf";

/** The pictures the server edits. */
export const canEditPicture = (mime: string) =>
  ["image/jpeg", "image/png", "image/webp", "image/heic", "image/heif"].includes(mime);

export function editorKind(mime: string, name: string): EditorKind | null {
  const ext = fileExtension(name);
  if (MARKDOWN_EXT.has(ext) || (!ext && mime === "text/markdown")) return "markdown";
  if (CSV_EXT.has(ext) || (!ext && mime === "text/csv")) return "csv";
  // Browsers don't show a HEIC file, which only Photos has a JPEG of.
  if (canEditPicture(mime) && !/hei[cf]$/.test(mime)) return "picture";
  const type = filesType(mime, name);
  if (type === "pdf") return "pdf";
  if (ext === "svg" || type === "text") return "code";
  return null;
}

/** Whether a page made of the file can be shown next to its source. */
export function hasPage(name: string): boolean {
  return ["html", "htm", "svg"].includes(fileExtension(name));
}

const SHEET_EXT = new Set(["xls", "xlsx", "ods", "numbers"]);
const ARCHIVE_EXT = new Set(["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz"]);

export function fileExtension(name: string): string {
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(i + 1).toLowerCase() : "";
}

export function filesType(mime: string, name: string): FilesType {
  const ext = fileExtension(name);
  // The name says it better: browsers take TypeScript for a video.
  if (ext !== "svg" && (CODE_EXT[ext] || MARKDOWN_EXT.has(ext))) return "text";
  if (mime.startsWith("image/")) return "image";
  if (mime.startsWith("video/")) return "video";
  if (mime.startsWith("audio/")) return "audio";
  if (mime === "application/pdf" || ext === "pdf") return "pdf";
  if (SHEET_EXT.has(ext) || mime.includes("spreadsheet") || mime.includes("excel")) {
    return "spreadsheet";
  }
  if (ARCHIVE_EXT.has(ext) || mime.includes("zip") || mime.includes("compressed")) {
    return "archive";
  }
  if (
    mime.startsWith("text/") ||
    mime === "application/json" ||
    PLAIN_EXT.has(ext) ||
    CSV_EXT.has(ext)
  ) {
    return "text";
  }
  return "other";
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** Folders then files, as one list in display order. Folders keep the server's order (spaces,
 * apps, newest years first…) when sorted by name ascending, as a file manager would. */
export function filesItems(tree: FilesTree | undefined, sort: FilesSort): FilesItem[] {
  if (!tree) return [];
  const folders: FilesItem[] = tree.folders.map((f) => ({ type: "folder", ...f }));
  const files: FilesItem[] = tree.files.map((f) => ({ type: "file", ...f }));
  const size = (i: FilesItem) => (i.type === "folder" ? i.bytes : i.size);
  const kind = (i: FilesItem) =>
    i.type === "folder" ? i.kind : `${filesType(i.mime, i.name)} ${fileExtension(i.name)}`;
  const by = (a: FilesItem, b: FilesItem): number => {
    switch (sort.key) {
      case "size":
        return size(a) - size(b) || collator.compare(a.name, b.name);
      case "modified":
        return (
          (Date.parse(a.modified_at ?? "") || 0) - (Date.parse(b.modified_at ?? "") || 0) ||
          collator.compare(a.name, b.name)
        );
      case "kind":
        return collator.compare(kind(a), kind(b)) || collator.compare(a.name, b.name);
      default:
        return collator.compare(a.name, b.name);
    }
  };
  const ordered = (list: FilesItem[], keepServer: boolean) => {
    if (keepServer && sort.key === "name") {
      if (!sort.desc) return list;
      // Spaces are not sorted by the names of their folders, which nobody sees.
      if (list.every((i) => i.type === "folder" && i.kind === "space")) return [...list].reverse();
    }
    const out = [...list].sort(by);
    return sort.desc ? out.reverse() : out;
  };
  return [...ordered(folders, true), ...ordered(files, false)];
}

/**
 * The selection after a click on `path`: alone, toggled (Cmd/Ctrl), or the range from the
 * anchor (Shift), in the order of `order`.
 */
export function filesSelect(
  order: string[],
  selected: string[],
  anchor: string | null,
  path: string,
  mode: "only" | "toggle" | "range",
): { selected: string[]; anchor: string | null } {
  if (mode === "toggle") {
    const next = selected.includes(path) ? selected.filter((p) => p !== path) : [...selected, path];
    return { selected: next, anchor: path };
  }
  if (mode === "range" && anchor && order.includes(anchor)) {
    const i = order.indexOf(anchor);
    const j = order.indexOf(path);
    return { selected: order.slice(Math.min(i, j), Math.max(i, j) + 1), anchor };
  }
  return { selected: [path], anchor: path };
}

export type FilesConflict = Schemas["Conflict"];
export type FilesOutcome = Schemas["Outcome"];
export type FilesDone = Schemas["Done"];
export type FilesTrashItem = Schemas["TrashItem"];

/** Every Files query of the household, to refresh after a change. */
function useFilesInvalidate() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => {
    // Files, the Trash, and Photos and Documents, which show the same items.
    void qc.invalidateQueries({ queryKey: ["households", hid] });
    void qc.invalidateQueries({ queryKey: ["photos", hid] });
    void qc.invalidateQueries({ queryKey: ["documents", hid] });
  };
}

/**
 * Changes made through Files: new folders, renames, moves and copies, the Trash, ZIP files.
 * Each answers what it did (`done`), so the page can show and undo it.
 */
export function useFilesOps() {
  const api = useApi();
  const refresh = useFilesInvalidate();
  const run = async <T>(p: Promise<T>): Promise<T> => {
    try {
      return await p;
    } finally {
      refresh();
    }
  };
  return {
    mkdir: (parent: string, name: string) =>
      run((async () => unwrap(await api.POST("/api/files/folders", { body: { parent, name } })))()),
    rename: (path: string, name: string) =>
      run((async () => unwrap(await api.POST("/api/files/rename", { body: { path, name } })))()),
    transfer: (paths: string[], target: string, copy: boolean, conflict: FilesConflict = "ask") =>
      run(
        (async () =>
          unwrap(
            await api.POST("/api/files/transfer", { body: { paths, target, copy, conflict } }),
          ))(),
      ),
    remove: (paths: string[]) =>
      run((async () => unwrap(await api.POST("/api/files/delete", { body: { paths } })))()),
    restore: (ids: string[]) =>
      run((async () => unwrap(await api.POST("/api/files/trash/restore", { body: { ids } })))()),
    purge: (ids: string[]) =>
      run(
        (async () => {
          unwrap(await api.POST("/api/files/trash/purge", { body: { ids } }));
        })(),
      ),
    emptyTrash: () =>
      run(
        (async () => {
          unwrap(await api.DELETE("/api/files/trash"));
        })(),
      ),
    compress: (paths: string[], target: string, name: string) =>
      run(
        (async () =>
          unwrap(await api.POST("/api/files/compress", { body: { paths, target, name } })))(),
      ),
    extract: (path: string) =>
      run((async () => unwrap(await api.POST("/api/files/extract", { body: { path } })))()),
    /** Upload one file into `folder`, under `relative` (`a/b/name.txt` makes `a` and `b`).
     * `null` when skipped; throws an `ApiError` with status 409 when the name is taken and
     * `conflict` is `ask`. */
    upload: async (
      folder: string,
      file: Blob,
      relative: string,
      conflict: FilesConflict = "ask",
    ): Promise<FilesDone | null> => {
      const form = new FormData();
      form.append("path", folder);
      form.append("relative", relative);
      form.append("conflict", conflict);
      form.append("file", file, relative.split("/").at(-1) ?? "file");
      return unwrap(
        await api.POST("/api/files/upload", {
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      ) as FilesDone | null;
    },
    refresh,
  };
}

/** What is in the Trash, in the spaces the member edits. */
export function useFilesTrash(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-trash"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/files/trash")),
  });
}

export type FilesSearchResults = Schemas["FilesSearchResults"];
export type FilesFavorite = Schemas["Favorite"];

/** Files and folders whose name holds every word of `q`; `within` keeps those under a folder, `type` one kind (`folder`, `image`, `pdf`…). */
export function useFilesSearch(q: string, within = "", type = "") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const query = q.trim();
  return useQuery({
    queryKey: ["households", hid, "files-search", query, within, type],
    enabled: query.length > 0,
    placeholderData: keepPreviousData,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/files/search", {
          params: {
            query: { q: query, within: within || undefined, type: type || undefined },
          },
        }),
      ),
  });
}

/** The member's pinned files and folders, where they are now. */
export function useFilesFavorites() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const key = ["households", hid, "files-favorites"];
  const query = useQuery({
    queryKey: key,
    queryFn: async () => unwrap(await api.GET("/api/files/favorites")),
  });
  const set = (list: FilesFavorite[]) => qc.setQueryData(key, list);
  return {
    ...query,
    add: async (path: string) =>
      set(unwrap(await api.POST("/api/files/favorites", { body: { path } }))),
    remove: async (id: string) =>
      set(unwrap(await api.DELETE("/api/files/favorites/{id}", { params: { path: { id } } }))),
  };
}

/** The files the member opened or added lately, newest first. */
export function useFilesRecents(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-recent"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/files/recent")),
  });
}

/** Remember that the member opened a file (for Recents); failures are ignored. */
export function useFilesTouch() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return (path: string) => {
    void api
      .POST("/api/files/recent", { body: { path } })
      .then(() => qc.invalidateQueries({ queryKey: ["households", hid, "files-recent"] }))
      .catch(() => {});
  };
}
