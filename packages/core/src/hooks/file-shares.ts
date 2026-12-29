import { ApiError, type Schemas, unwrap } from "@homy/api-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { baseUrl } from "../session";

export type FilesShareLink = Schemas["ShareLink"];
export type FilesNewShare = Schemas["NewShare"];
export type SharedInfo = Schemas["SharedInfo"];
export type SharedTree = Schemas["SharedTree"];
export type SharedFile = Schemas["SharedFile"];
export type FilesUpdateShare = Schemas["UpdateShare"];
export type SharedAlbum = Schemas["SharedAlbum"];
export type SharedPhoto = Schemas["SharedPhoto"];

/** What links to files lead to, as the API names it. */
export interface SharedItem {
  path?: string;
  album_id?: string;
  document_id?: string;
  folder_id?: string;
}

/** The member's share links: those of one item, or all of theirs (a manager's whole household with
 * `all`). */
export function useFilesShares(
  { all = false, ...item }: SharedItem & { all?: boolean } = {},
  enabled = true,
) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-shares", item, all],
    enabled,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/files/shares", {
          params: { query: { ...item, all: all || undefined } },
        }),
      ),
  });
}

/** Make, change, stop, delete and (guardians) approve share links. */
export function useFilesShareOps() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const refresh = () =>
    void qc.invalidateQueries({ queryKey: ["households", hid, "files-shares"] });
  return {
    create: async (input: FilesNewShare) => {
      const link = unwrap(await api.POST("/api/files/shares", { body: input }));
      refresh();
      return link;
    },
    /** Its address stays the same; what is left out of `change` stays as it is. */
    update: async (id: string, change: FilesUpdateShare) => {
      const link = unwrap(
        await api.PATCH("/api/files/shares/{id}", { params: { path: { id } }, body: change }),
      );
      refresh();
      return link;
    },
    /** Delete a link that doesn't work any more. */
    forget: async (id: string) => {
      unwrap(
        await api.DELETE("/api/files/shares/{id}", {
          params: { path: { id }, query: { forever: true } },
        }),
      );
      refresh();
    },
    revoke: async (id: string) => {
      unwrap(await api.DELETE("/api/files/shares/{id}", { params: { path: { id } } }));
      refresh();
    },
    decide: async (id: string, approve: boolean) => {
      unwrap(
        await api.POST("/api/files/shares/{id}/decision", {
          params: { path: { id } },
          body: { approve },
        }),
      );
      refresh();
    },
  };
}

/** The address a share link opens at: the public address when remote access has one, else
 * `origin` (where this app is served). */
export function shareUrl(link: FilesShareLink, origin: string): string {
  return link.url ?? `${origin.replace(/\/$/, "")}/s/${link.token}`;
}

// ------------------------------------------------------------ the visitor's side

/** URLs of a share link's API, for a visitor (no account; `grant` after the password). */
export function sharedUrl(
  base: string,
  token: string,
  what:
    | ""
    | "tree"
    | "content"
    | "thumbnail"
    | "zip"
    | "unlock"
    | "album"
    | "photos"
    | "files"
    | "picture"
    | "rename"
    | `photos/${string}/${"thumbnail" | "file" | "video"}`,
  query: { path?: string; album?: string; grant?: string | null; download?: boolean } = {},
): string {
  const q = new URLSearchParams();
  if (query.path) q.set("path", query.path);
  if (query.album) q.set("album", query.album);
  if (query.grant) q.set("grant", query.grant);
  if (query.download) q.set("download", "true");
  const qs = q.toString();
  return `${base.replace(/\/$/, "")}/api/s/${encodeURIComponent(token)}${what ? `/${what}` : ""}${qs ? `?${qs}` : ""}`;
}

/** Plain requests: a visitor may be signed in to another household, and a share's 401 (a wrong
 * password) must not sign them out. */
export async function visit<T>(url: string, init?: RequestInit): Promise<T> {
  const r = await fetch(url, init);
  const body = await r.json().catch(() => null);
  if (!r.ok) {
    throw new ApiError(
      r.status,
      body?.error?.code ?? "unknown",
      body?.error?.message ?? r.statusText,
    );
  }
  return body as T;
}

/** The server visitors reach (this app's own server). */
export function useShareBase(): string {
  return useSession(baseUrl) ?? "";
}

/** What a share link shows. */
export function useSharedInfo(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared", token, grant],
    queryFn: () => visit<SharedInfo>(sharedUrl(base, token, "", { grant })),
    retry: false,
  });
}

/** A folder of a shared folder. */
export function useSharedTree(token: string, path: string, grant: string | null, enabled = true) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared", token, grant, "tree", path],
    enabled,
    queryFn: () => visit<SharedTree>(sharedUrl(base, token, "tree", { path, grant })),
    retry: false,
  });
}

/** The album of a share link, or one inside it (`album`): its sub-albums and all its photos. */
export function useSharedAlbum(token: string, album: string | undefined, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared", token, grant, "album", album ?? ""],
    queryFn: () => visit<SharedAlbum>(sharedUrl(base, token, "album", { album, grant })),
    retry: false,
  });
}

/** Send a photo or a video to a shared album that takes them; it waits there to be accepted. */
export function useSendToAlbum(token: string, grant: string | null) {
  const base = useShareBase();
  return async (file: File, name: string) => {
    const form = new FormData();
    if (name.trim()) form.append("name", name.trim());
    form.append("file", file, file.name);
    await visit<null>(sharedUrl(base, token, "photos", { grant }), { method: "POST", body: form });
  };
}

/** Give a link's password; resolves to the grant. */
export function useShareUnlock(token: string) {
  const base = useShareBase();
  return async (password: string) =>
    (
      await visit<{ grant: string }>(sharedUrl(base, token, "unlock"), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ password }),
      })
    ).grant;
}

/** A shared file's bytes (for previews); another `version` is read again. */
export function useSharedContent(
  token: string,
  path: string | null,
  grant: string | null,
  version = "",
) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared", token, grant, "content", path, version],
    enabled: path !== null,
    queryFn: async () => {
      const r = await fetch(sharedUrl(base, token, "content", { path: path ?? "", grant }));
      if (!r.ok) throw new ApiError(r.status, "unknown", r.statusText);
      return r.blob();
    },
    retry: false,
  });
}

/** Add, rename and delete files of a shared folder that lets visitors change it. */
export function useSharedFiles(token: string, grant: string | null) {
  const base = useShareBase();
  const qc = useQueryClient();
  const refresh = () => qc.invalidateQueries({ queryKey: ["shared", token] });
  return {
    /** Send a file to `folder`; resolves to its path (a name already there gets a number). */
    add: async (folder: string, file: File) => {
      const form = new FormData();
      form.append("file", file, file.name);
      const url = sharedUrl(base, token, "files", { path: folder, grant });
      const added = await visit<Schemas["AddedFile"]>(url, { method: "POST", body: form });
      await refresh();
      return added.path;
    },
    rename: async (path: string, name: string) => {
      await visit<null>(sharedUrl(base, token, "rename", { path, grant }), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ name }),
      });
      await refresh();
    },
    /** It goes to the household's Trash. */
    remove: async (path: string) => {
      await visit<null>(sharedUrl(base, token, "content", { path, grant }), { method: "DELETE" });
      await refresh();
    },
  };
}

// ------------------------------------------------------------ mounting Files (WebDAV)

export type FilesAppPassword = Schemas["ApiToken"];

/** The WebDAV address a computer mounts Files at; the user name is the member's email. */
export function filesDavUrl(serverUrl: string): string {
  return `${serverUrl.replace(/\/$/, "")}/dav/files/`;
}

/** The member's app passwords (shared with calendar and contacts sync). */
export function useFilesAppPasswords(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "files-app-passwords"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/files/app-passwords")),
  });
}

/** Create (its secret is only returned here) and revoke app passwords. */
export function useFilesAppPasswordOps() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const refresh = () =>
    void qc.invalidateQueries({ queryKey: ["households", hid, "files-app-passwords"] });
  return {
    create: async (name: string) => {
      const t = unwrap(await api.POST("/api/files/app-passwords", { body: { name } }));
      refresh();
      return t;
    },
    revoke: async (id: string) => {
      unwrap(await api.DELETE("/api/files/app-passwords/{id}", { params: { path: { id } } }));
      refresh();
    },
  };
}
