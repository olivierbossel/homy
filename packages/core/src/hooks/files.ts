import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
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

/**
 * A file's bytes to preview in the browser: a photo's browser-friendly copy (a JPEG for HEIC, a
 * playable copy of a video), or the file itself. `blob.type` is what to show it as.
 */
export function useFilesPreview(file: FilesFile | null, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-preview", file?.id],
    enabled: !!file && enabled,
    staleTime: 60_000,
    gcTime: 60_000,
    retry: false,
    queryFn: async (): Promise<Blob> => {
      if (!file) throw new Error("no file");
      const r =
        file.kind === "photo"
          ? await api.GET("/api/photos/{id}/file", {
              params: {
                path: { id: file.item_id },
                // A video's view is its poster: its playable copy comes as a download.
                query: file.mime.startsWith("video/") ? { download: true, compatible: true } : {},
              },
              parseAs: "blob",
            })
          : await api.GET("/api/files/{id}/content", {
              params: { path: { id: file.id } },
              parseAs: "blob",
            });
      return unwrap(r) as unknown as Blob;
    },
  });
}

/** A folder as a ZIP (`""` for everything the member can see), a selection as a ZIP, and one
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

/** The folder a path is in: `"a/b/c"` → `"a/b"`, `"a"` → `""`. */
export function parentFilesPath(path: string): string {
  return splitFilesPath(path).slice(0, -1).join("/");
}

/** The paths from the top down to `path`: `"a/b"` → `["", "a", "a/b"]`. */
export function filesPathChain(path: string): string[] {
  const parts = splitFilesPath(path);
  return ["", ...parts.map((_, i) => parts.slice(0, i + 1).join("/"))];
}

export type FilesSortKey = "name" | "size" | "modified" | "kind";
export interface FilesSort {
  key: FilesSortKey;
  desc: boolean;
}

/** What a file is, for icons, the Kind column and previews. */
export type FilesType =
  "image" | "video" | "audio" | "pdf" | "text" | "spreadsheet" | "archive" | "other";

const TEXT_EXT = new Set([
  "txt",
  "md",
  "markdown",
  "csv",
  "tsv",
  "json",
  "xml",
  "yaml",
  "yml",
  "toml",
  "ini",
  "log",
  "ics",
  "vcf",
  "html",
  "css",
  "js",
  "ts",
  "tsx",
  "rs",
  "py",
  "sh",
]);
const SHEET_EXT = new Set(["xls", "xlsx", "ods", "numbers"]);
const ARCHIVE_EXT = new Set(["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz"]);

export function fileExtension(name: string): string {
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(i + 1).toLowerCase() : "";
}

export function filesType(mime: string, name: string): FilesType {
  const ext = fileExtension(name);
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
  if (mime.startsWith("text/") || mime === "application/json" || TEXT_EXT.has(ext)) {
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
          Date.parse(a.modified_at) - Date.parse(b.modified_at) || collator.compare(a.name, b.name)
        );
      case "kind":
        return collator.compare(kind(a), kind(b)) || collator.compare(a.name, b.name);
      default:
        return collator.compare(a.name, b.name);
    }
  };
  const ordered = (list: FilesItem[], keepServer: boolean) => {
    if (keepServer && sort.key === "name" && !sort.desc) return list;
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
