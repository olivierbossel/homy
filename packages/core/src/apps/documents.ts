import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import type { Space, SpaceFilter } from "../spaces";

export type Document = Schemas["Document"];
export type DocumentDetail = Schemas["DocumentDetail"];
export type Folder = Schemas["Folder"];

export interface DocumentFilters {
  q?: string;
  folder_id?: string;
  tag?: string;
  kind?: string;
  space?: SpaceFilter;
  limit?: number;
  offset?: number;
}

/** Document kinds, in the order the app offers them. */
export const documentKinds = [
  "contract",
  "invoice",
  "receipt",
  "statement",
  "tax",
  "insurance",
  "id",
  "certificate",
  "medical",
  "warranty",
  "manual",
  "letter",
  "other",
] as const;
export type DocumentKind = (typeof documentKinds)[number];

const docKeys = {
  all: (hid: string | null) => ["documents", hid] as const,
  list: (hid: string | null, f: DocumentFilters) => ["documents", hid, "list", f] as const,
  one: (hid: string | null, id: string) => ["documents", hid, "one", id] as const,
  file: (hid: string | null, id: string) => ["documents", hid, "file", id] as const,
  folders: (hid: string | null) => ["documents", hid, "folders"] as const,
  tags: (hid: string | null) => ["documents", hid, "tags"] as const,
};

function clean(f: DocumentFilters) {
  return Object.fromEntries(
    Object.entries(f).filter(([, v]) => v !== undefined && v !== ""),
  ) as DocumentFilters;
}

export function useDocuments(filters: DocumentFilters) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const query = clean(filters);
  return useQuery({
    queryKey: docKeys.list(hid, query),
    queryFn: async () => unwrap(await api.GET("/api/documents", { params: { query } })),
    placeholderData: keepPreviousData,
    // Poll while something is still being indexed.
    refetchInterval: (q) =>
      q.state.data?.items.some((d) => d.status === "pending") ? 3000 : false,
  });
}

export function useDocument(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.one(hid, id ?? ""),
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/documents/{id}", { params: { path: { id: id ?? "" } } })),
    refetchInterval: (q) => (q.state.data?.status === "pending" ? 3000 : false),
  });
}

/** The original file as a Blob (the app turns it into an object URL for previews). */
export function useDocumentFile(id: string | null, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.file(hid, id ?? ""),
    enabled: !!id && enabled,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => {
      const r = await api.GET("/api/documents/{id}/file", {
        params: { path: { id: id ?? "" } },
        parseAs: "blob",
      });
      return unwrap(r) as unknown as Blob;
    },
  });
}

export interface UploadInput {
  file: Blob;
  filename: string;
  title?: string;
  folder_id?: string;
  tags?: string[];
  kind?: DocumentKind;
  space?: Space;
}

export function useUploadDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (input: UploadInput) => {
      const form = new FormData();
      form.append("file", input.file, input.filename);
      if (input.title) form.append("title", input.title);
      if (input.folder_id) form.append("folder_id", input.folder_id);
      if (input.tags?.length) form.append("tags", input.tags.join(","));
      if (input.kind) form.append("kind", input.kind);
      if (input.space) form.append("space", input.space);
      return unwrap(
        await api.POST("/api/documents", {
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      );
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

export function useUpdateDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, ...body }: Schemas["UpdateDocument"] & { id: string }) =>
      unwrap(await api.PATCH("/api/documents/{id}", { params: { path: { id } }, body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

export function useDeleteDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/documents/{id}", { params: { path: { id } } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

export function useFolders() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.folders(hid),
    queryFn: async () => unwrap(await api.GET("/api/folders")),
  });
}

export function useCreateFolder() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["NewFolder"]) =>
      unwrap(await api.POST("/api/folders", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.folders(hid) }),
  });
}

export function useUpdateFolder() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, ...body }: Schemas["UpdateFolder"] & { id: string }) =>
      unwrap(await api.PATCH("/api/folders/{id}", { params: { path: { id } }, body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.folders(hid) }),
  });
}

export function useDeleteFolder() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/folders/{id}", { params: { path: { id } } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

export function useTags() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.tags(hid),
    queryFn: async () => unwrap(await api.GET("/api/tags")),
  });
}

/** Rename a tag on every document the member can see; an existing tag's name merges the two. */
export function useRenameTag() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ tag, name }: { tag: string; name: string }) =>
      unwrap(await api.PATCH("/api/tags/{tag}", { params: { path: { tag } }, body: { name } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

/** Take a tag off every document the member can see. */
export function useDeleteTag() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (tag: string) =>
      unwrap(await api.DELETE("/api/tags/{tag}", { params: { path: { tag } } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

/** A piece of a search snippet, marked when it matches a word of the query. */
export interface SnippetPart {
  text: string;
  match: boolean;
}

/**
 * Split a snippet into parts, marking the words that start with a query word (as search matches
 * prefixes), case-insensitively.
 */
export function highlightSnippet(snippet: string, query: string): SnippetPart[] {
  const words = query
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter((w) => w.length > 0);
  if (words.length === 0) return [{ text: snippet, match: false }];
  const parts: SnippetPart[] = [];
  const push = (text: string, match: boolean) => {
    const last = parts[parts.length - 1];
    if (last && last.match === match) last.text += text;
    else parts.push({ text, match });
  };
  for (const token of snippet.split(/([\p{L}\p{N}]+)/u)) {
    if (token === "") continue;
    const lower = token.toLowerCase();
    push(token, /[\p{L}\p{N}]/u.test(token) && words.some((w) => lower.startsWith(w)));
  }
  return parts;
}
