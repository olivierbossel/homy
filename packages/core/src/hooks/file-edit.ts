import { ApiError, type Schemas, unwrap } from "@homy/api-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { ImageEdit } from "../image-edit";
import { useApi, useSession } from "../provider";
import { baseUrl } from "../session";
import type { Space } from "../spaces";
import { type SharedFile, type SharedInfo, type SharedTree, sharedUrl, visit } from "./file-shares";
import { editorKind } from "./files";

export type FileVersion = Schemas["FileVersion"];

/** A share link as a visitor holds it. */
export interface VisitedLink {
  token: string;
  /** What its password gave. */
  grant: string | null;
  /** It opens a folder, where new files can go. */
  folder: boolean;
}

/** A file as the editor knows it: one of the Files area or of Documents, a photo, or a file that a
 * visitor changes through a share link (`shared`). */
export interface EditableFile {
  app: "files" | "documents" | "photos" | "shared";
  /** Shared: the link. `path` is the file's inside it, empty when the link is to the file. */
  link?: VisitedLink;
  path?: string;
  /** The item, which stays the same whatever its content. `null`: not saved yet. */
  id: string | null;
  /** Its content when it was opened: what a save says it started from. */
  fileId: string | null;
  name: string;
  mime: string;
  size: number;
  /** Its content can't be replaced (a folder Homy only reads): a save makes a copy. */
  copyOnly?: boolean;
  /** Files: the folder it is in, for a new file or a copy. */
  folder?: string;
  /** Documents: what a new file or a copy gets. */
  title?: string;
  folderId?: string | null;
  space?: Space;
  tags?: string[];
}

/** What the editor needs to edit a file of the Files area. */
export const editableFile = (f: Schemas["TreeFile"]): EditableFile => ({
  app: "files",
  id: f.item_id,
  fileId: f.id,
  name: f.name,
  mime: f.mime,
  size: f.size,
  folder: f.path.split("/").slice(0, -1).join("/"),
});

/** What the editor needs to edit a document; `space` is where its copies go. */
export const editableDocument = (d: Schemas["Document"], space: Space): EditableFile => ({
  app: "documents",
  id: d.id,
  fileId: d.file_id,
  name: d.filename,
  mime: d.mime,
  size: d.size_bytes,
  copyOnly: d.imported,
  title: d.title,
  folderId: d.folder_id,
  space,
  tags: d.tags,
});

/** What the editor needs to edit a photo. */
export const editablePhoto = (p: Schemas["Photo"]): EditableFile => ({
  app: "photos",
  id: p.id,
  fileId: p.file_id,
  name: p.filename,
  mime: p.mime,
  size: p.size_bytes,
  // Its motion would no longer fit the picture.
  copyOnly: p.kind === "live",
});

/** What the editor needs to edit a file of a share link. */
export const editableShared = (f: SharedFile, link: VisitedLink): EditableFile => ({
  app: "shared",
  link,
  path: f.path,
  id: f.path || f.name,
  fileId: f.file_id,
  name: f.name,
  mime: f.mime,
  size: f.size,
  folder: f.path.split("/").slice(0, -1).join("/"),
});

/** Whether its earlier versions can be listed: those of a shared file are its household's. */
export const listsVersions = (f: EditableFile) => !!f.id && !f.copyOnly && f.app !== "shared";

/** Whether it can be saved as another file: visitors only add files to a folder, and the server
 * edits their pictures in place. */
export const takesCopies = (f: EditableFile) =>
  f.app !== "shared" || (!!f.link?.folder && editorOf(f) !== "picture");

/** What the editor edits a file with. Photos are always pictures, HEIC ones too. */
export const editorOf = (f: EditableFile) =>
  f.app === "photos" ? "picture" : editorKind(f.mime, f.name);

const formOf = (parts: Record<string, string | null | undefined>, file: Blob, name: string) => {
  const form = new FormData();
  for (const [k, v] of Object.entries(parts)) if (v) form.append(k, v);
  form.append("file", file, name);
  // biome-ignore lint/suspicious/noExplicitAny: a multipart body is sent as FormData
  return { body: form as any, bodySerializer: (b: unknown) => b as FormData };
};

/** Everything that shows files, documents or their content, to refresh after a change. */
function useRefresh() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => {
    void qc.invalidateQueries({ queryKey: ["households", hid] });
    void qc.invalidateQueries({ queryKey: ["documents", hid] });
    void qc.invalidateQueries({ queryKey: ["photos", hid] });
    void qc.invalidateQueries({ queryKey: ["shared"] });
  };
}

/** The same for a visitor, through the link they hold and nothing else. */
function useSharedEdit() {
  const base = useSession(baseUrl) ?? "";
  const url = (f: EditableFile, what: Parameters<typeof sharedUrl>[2], path = f.path) =>
    sharedUrl(base, f.link?.token ?? "", what, { path, grant: f.link?.grant });
  /** The file as it is now, found again by its path. */
  const now = async (f: EditableFile, path = f.path): Promise<EditableFile> => {
    const link = f.link as VisitedLink;
    const folder = path?.split("/").slice(0, -1).join("/");
    const file = link.folder
      ? (await visit<SharedTree>(url(f, "tree", folder))).files.find((x) => x.path === path)
      : (await visit<SharedInfo>(url(f, ""))).file;
    if (!file) throw new ApiError(404, "not_found", "the file is not there any more");
    return editableShared(file, link);
  };
  const form = (content: Blob, name: string, from?: string | null) => {
    const form = new FormData();
    if (from) form.append("base", from);
    form.append("file", content, name);
    return form;
  };
  return {
    read: async (f: EditableFile) => {
      const file = await now(f);
      const r = await fetch(url(f, "content"), { cache: "no-store" });
      if (!r.ok) throw new ApiError(r.status, "unknown", r.statusText);
      return { content: await r.blob(), file };
    },
    save: async (f: EditableFile, content: Blob): Promise<EditableFile> => {
      const saved = await visit<Schemas["Saved"]>(url(f, "content"), {
        method: "PUT",
        body: form(content, f.name, f.fileId),
      });
      return { ...f, fileId: saved.file_id, size: saved.size };
    },
    create: async (f: EditableFile, content: Blob) => {
      const added = await visit<Schemas["AddedFile"]>(url(f, "files", f.folder), {
        method: "POST",
        body: form(content, f.name),
      });
      return now(f, added.path);
    },
    editPicture: async (f: EditableFile, edit: ImageEdit) => {
      await visit<unknown>(url(f, "picture"), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ base: f.fileId, edit }),
      });
    },
  };
}

/** Read, save, copy and restore the content of a file. */
export function useFileEdit() {
  const api = useApi();
  const refresh = useRefresh();
  const shared = useSharedEdit();

  const blob = async (r: Promise<Parameters<typeof unwrap>[0]>) =>
    unwrap(await r) as unknown as Blob;

  /** Save as a new file. Its name may get a number when it is taken. */
  const create = async (f: EditableFile, content: Blob): Promise<EditableFile> => {
    try {
      if (f.app === "shared") return await shared.create(f, content);
      if (f.app === "documents") {
        const d = unwrap(
          await api.POST(
            "/api/documents",
            formOf(
              {
                title: f.title,
                folder_id: f.folderId,
                space: f.space,
                tags: f.tags?.join(","),
              },
              content,
              f.name,
            ),
          ),
        );
        return {
          ...f,
          id: d.id,
          fileId: d.file_id,
          mime: d.mime,
          size: d.size_bytes,
          copyOnly: false,
        };
      }
      const folder = f.folder ?? "";
      const done = unwrap(
        await api.POST(
          "/api/files/upload",
          formOf({ path: folder, relative: f.name, conflict: "keep_both" }, content, f.name),
        ),
      );
      const tree = unwrap(
        await api.GET("/api/files/tree", { params: { query: { path: folder } } }),
      );
      const made = tree.files.find((x) => x.path === done?.to);
      if (!made) throw new Error("the new file is not in its folder");
      return editableFile(made);
    } finally {
      refresh();
    }
  };

  return {
    /** The current content, never one the browser kept. */
    read: async (f: EditableFile): Promise<{ content: Blob; file: EditableFile }> => {
      if (f.app === "shared") return shared.read(f);
      const id = f.id ?? "";
      if (f.app === "documents") {
        const d = unwrap(await api.GET("/api/documents/{id}", { params: { path: { id } } }));
        const content = await blob(
          api.GET("/api/documents/{id}/file", { params: { path: { id } }, parseAs: "blob" }),
        );
        return {
          content,
          file: { ...f, fileId: d.file_id, size: d.size_bytes, copyOnly: d.imported },
        };
      }
      if (f.app === "photos") {
        const v = unwrap(
          await api.GET("/api/photos/{id}/versions", { params: { path: { id } } }),
        ).current;
        const content = await blob(
          api.GET("/api/photos/{id}/file", {
            params: { path: { id }, query: { v: `edit-${v.id}` } },
            parseAs: "blob",
          }),
        );
        return { content, file: { ...f, fileId: v.id, size: v.size } };
      }
      const v = unwrap(
        await api.GET("/api/files/items/{id}/versions", { params: { path: { id } } }),
      );
      const content = await blob(
        api.GET("/api/files/{id}/content", {
          params: { path: { id: v.current.id } },
          parseAs: "blob",
        }),
      );
      return {
        content,
        file: { ...f, fileId: v.current.id, size: v.current.size, copyOnly: v.imported },
      };
    },
    /** Replace the content. Throws an `ApiError` with the code `changed` when someone else did
     * since the file was opened. */
    save: async (f: EditableFile, content: Blob): Promise<EditableFile> => {
      if (f.app === "shared") {
        const saved = await shared.save(f, content);
        refresh();
        return saved;
      }
      const params = { path: { id: f.id ?? "" } };
      const body = formOf({ base: f.fileId }, content, f.name);
      const saved = unwrap(
        f.app === "documents"
          ? await api.PUT("/api/documents/{id}/file", { params, ...body })
          : await api.PUT("/api/files/items/{id}/content", { params, ...body }),
      );
      refresh();
      return { ...f, fileId: saved.file_id, size: saved.size };
    },
    create,
    /** Edit a picture on the server, in place or (`copyAs`) as another one beside it. Throws like
     * `save` when it changed since. */
    editPicture: async (f: EditableFile, edit: ImageEdit, copyAs?: string) => {
      const path = { id: f.id ?? "" };
      const body = { base: f.fileId, copy_as: copyAs, edit };
      try {
        if (f.app === "shared") return await shared.editPicture(f, edit);
        unwrap<unknown>(
          f.app === "photos"
            ? await api.POST("/api/photos/{id}/picture", { params: { path }, body })
            : f.app === "documents"
              ? await api.POST("/api/documents/{id}/picture", { params: { path }, body })
              : await api.POST("/api/files/items/{id}/picture", {
                  params: { path, query: { folder: f.folder ?? "" } },
                  body,
                }),
        );
      } finally {
        refresh();
      }
    },
    restore: async (f: EditableFile, version: string) => {
      const params = { path: { id: f.id ?? "", version } };
      unwrap(
        f.app === "photos"
          ? await api.POST("/api/photos/{id}/versions/{version}/restore", { params })
          : f.app === "documents"
            ? await api.POST("/api/documents/{id}/versions/{version}/restore", { params })
            : await api.POST("/api/files/items/{id}/versions/{version}/restore", { params }),
      );
      refresh();
    },
  };
}

/** The current content of a file and its earlier versions. */
export function useFileVersions(f: EditableFile | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "file-versions", f?.app, f?.id],
    enabled: !!f?.id,
    queryFn: async () => {
      const params = { path: { id: f?.id ?? "" } };
      return unwrap(
        f?.app === "photos"
          ? await api.GET("/api/photos/{id}/versions", { params })
          : f?.app === "documents"
            ? await api.GET("/api/documents/{id}/versions", { params })
            : await api.GET("/api/files/items/{id}/versions", { params }),
      );
    },
  });
}

/** The content of an earlier version, to show it. */
export function useFileVersion(f: EditableFile | null, version: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["file-version", hid, f?.app, f?.id, version],
    enabled: !!f?.id && !!version,
    // What a version holds never changes.
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 60_000,
    retry: false,
    queryFn: async () => {
      const params = { path: { id: f?.id ?? "", version: version ?? "" } };
      return unwrap(
        f?.app === "photos"
          ? await api.GET("/api/photos/{id}/versions/{version}/content", {
              params,
              parseAs: "blob",
            })
          : f?.app === "documents"
            ? await api.GET("/api/documents/{id}/versions/{version}/content", {
                params,
                parseAs: "blob",
              })
            : await api.GET("/api/files/items/{id}/versions/{version}/content", {
                params,
                parseAs: "blob",
              }),
      ) as unknown as Blob;
    },
  });
}

/** `"Lease.pdf"` → `"Lease (copy).pdf"`, with the word of the member's language. */
export function copyName(name: string, label: (stem: string) => string): string {
  const i = name.lastIndexOf(".");
  return i > 0 ? label(name.slice(0, i)) + name.slice(i) : label(name);
}
