import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import type { Space, SpaceFilter } from "../spaces";
import { searchWords } from "../tokens";
import { useAppEnabled } from "./index";

export type Document = Schemas["Document"];
export type DocumentDetail = Schemas["DocumentDetail"];
export type Folder = Schemas["Folder"];
export type DocumentSettings = Schemas["DocumentSettings"];
export type DocumentPreferences = Schemas["DocumentPreferences"];
export type DocumentSort = Schemas["DocumentSort"];
export type DocumentEntries = Schemas["DocumentEntries"];
export type DocumentEntry = Schemas["DocumentEntry"];
export type DocumentTranslations = Schemas["DocumentTranslations"];
export type DocumentTranslation = Schemas["Translation"];
export type EntryLink = Schemas["EntryLink"];
export type EntryTarget = Schemas["EntryTarget"];

export interface DocumentFilters {
  q?: string;
  folder_id?: string;
  tag?: string;
  kind?: string;
  space?: SpaceFilter;
  /** Order without a search: document date (default), date added or title. */
  sort?: DocumentSort;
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
  "payslip",
  "prescription",
  "vehicle",
  "school",
  "travel",
  "recipe",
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
  settings: (hid: string | null) => ["documents", hid, "settings"] as const,
  preferences: (hid: string | null) => ["documents", hid, "preferences"] as const,
  entries: (hid: string | null, id: string) => ["documents", hid, "entries", id] as const,
  translations: (hid: string | null, id: string) => ["documents", hid, "translations", id] as const,
  translation: (hid: string | null, id: string, lang: string) =>
    ["documents", hid, "translations", id, lang] as const,
  source: (hid: string | null, target: EntryTarget, id: string) =>
    ["documents", hid, "source", target, id] as const,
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

/** The languages a document was translated to, and whether the member can ask for others. */
export function useDocumentTranslations(id: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.translations(hid, id),
    queryFn: async () =>
      unwrap(await api.GET("/api/documents/{id}/translations", { params: { path: { id } } })),
  });
}

/** A translation, with the parts that are ready. Polls while the rest is made. */
export function useDocumentTranslation(id: string, lang: string, enabled: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.translation(hid, id, lang),
    enabled,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/documents/{id}/translations/{lang}", {
          params: { path: { id, lang } },
        }),
      ),
    refetchInterval: (q) => (q.state.data?.status === "pending" ? 1500 : false),
  });
}

/** Translate a document's text; `again` makes a new translation when there is one. */
export function useTranslateDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, ...body }: Schemas["TranslateDocument"] & { id: string }) =>
      unwrap(
        await api.POST("/api/documents/{id}/translations", { params: { path: { id } }, body }),
      ),
    onSuccess: (data, { id, lang }) => {
      qc.setQueryData(docKeys.translation(hid, id, lang), data);
      return qc.invalidateQueries({ queryKey: docKeys.translations(hid, id), exact: true });
    },
  });
}

export function useDeleteTranslation() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, lang }: { id: string; lang: string }) => {
      unwrap(
        await api.DELETE("/api/documents/{id}/translations/{lang}", {
          params: { path: { id, lang } },
        }),
      );
    },
    onSuccess: async (_, { id, lang }) => {
      // The list first, so nothing asks for the one that is gone.
      await qc.invalidateQueries({ queryKey: docKeys.translations(hid, id), exact: true });
      qc.removeQueries({ queryKey: docKeys.translation(hid, id, lang) });
    },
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

/** A document's file, to save it. */
export function useDownloadDocument() {
  const api = useApi();
  return async (id: string): Promise<Blob> =>
    unwrap(
      await api.GET("/api/documents/{id}/file", { params: { path: { id } }, parseAs: "blob" }),
    ) as unknown as Blob;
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

export type TagCount = Schemas["TagCount"];

/** A tag as the server keeps it: without `#`, in lower case, at most 40 characters. */
export const cleanTag = (s: string) =>
  [...s.trim().replace(/^#+/, "").trim().toLowerCase()].slice(0, 40).join("");

/** The tags with the query at the start of one of their words, whatever its case and accents. */
export function findTags(tags: TagCount[], query: string): TagCount[] {
  const q = searchWords(query).trimEnd();
  return tags.filter((x) => searchWords(x.tag).includes(q));
}

/** The household's tags, the most used first; none while Documents is off. */
export function useTags() {
  const on = useAppEnabled("documents");
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.tags(hid),
    enabled: on,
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

/** Take a document out of the folder Homy filed it in; it stays where the member leaves it. */
export function useUnfileDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/documents/{id}/unfile", { params: { path: { id } } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

/** File every unfiled document the member can see by the household's rules. */
export function useOrganizeDocuments() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/documents/organize")),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

/** Move a document into a folder (or out of any, with `null`), as its member's choice. */
export function useMoveDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, folder_id }: { id: string; folder_id: string | null }) =>
      unwrap(
        await api.PATCH("/api/documents/{id}", { params: { path: { id } }, body: { folder_id } }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: docKeys.all(hid) }),
  });
}

/** A folder's full path ("Finance/Taxes/2026"), from the folder list. */
export function folderPath(folders: readonly Folder[], id: string | null | undefined): string {
  const parts: string[] = [];
  let f = folders.find((x) => x.id === id);
  // A cycle can't happen on the server; the bound keeps a stale list from looping anyway.
  for (let i = 0; f && i < 32; i++) {
    parts.unshift(f.name);
    const parent = f.parent_id;
    f = parent ? folders.find((x) => x.id === parent) : undefined;
  }
  return parts.join("/");
}

/** The tokens a folder rule accepts, written `{year}` (the server's `settings::PLACEHOLDERS`). */
export const folderTokens = ["year", "person", "issuer"] as const;

/**
 * The folder the Standard preset gives each kind, as the server files it (`filing::standard`):
 * the placeholder of the household's rules. `{year}`, `{person}` and `{issuer}` come from the
 * document.
 */
export const standardFolders: Record<"en" | "fr", Partial<Record<DocumentKind, string>>> = {
  en: {
    invoice: "Bills/{year}",
    receipt: "Bills/{year}",
    statement: "Finance/Bank/{year}",
    tax: "Finance/Taxes/{year}",
    payslip: "Finance/Payslips/{person}",
    contract: "Contracts/{issuer}",
    insurance: "Insurance/{issuer}",
    id: "Identity/{person}",
    certificate: "Identity/{person}/Certificates",
    medical: "Health/{person}",
    prescription: "Health/{person}/Prescriptions",
    warranty: "Purchases/Warranties",
    manual: "Purchases/Manuals",
    letter: "Letters/{year}",
    vehicle: "Vehicles",
    school: "Work & school/{person}",
    travel: "Travel/{year}",
    recipe: "Recipes",
  },
  fr: {
    invoice: "Factures/{year}",
    receipt: "Factures/{year}",
    statement: "Finances/Banque/{year}",
    tax: "Finances/Impôts/{year}",
    payslip: "Finances/Salaires/{person}",
    contract: "Contrats/{issuer}",
    insurance: "Assurances/{issuer}",
    id: "Identité/{person}",
    certificate: "Identité/{person}/Certificats",
    medical: "Santé/{person}",
    prescription: "Santé/{person}/Ordonnances",
    warranty: "Achats/Garanties",
    manual: "Achats/Modes d’emploi",
    letter: "Courrier/{year}",
    vehicle: "Véhicules",
    school: "Travail et école/{person}",
    travel: "Voyages/{year}",
    recipe: "Recettes",
  },
};

/** The household's Documents settings: filing, tags, duplicates and the scan mode. */
export function useDocumentSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("documents");
  return useQuery({
    queryKey: docKeys.settings(hid),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/documents/settings")),
  });
}

/** Change the household's Documents settings (owner and admins). */
export function useSetDocumentSettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: DocumentSettings) =>
      unwrap(await api.PUT("/api/documents/settings", { body })),
    onSuccess: (data) => qc.setQueryData(docKeys.settings(hid), data),
  });
}

/** My own Documents preferences: chat filing, scanner and how the list looks. */
export function useDocumentPreferences() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("documents");
  return useQuery({
    queryKey: docKeys.preferences(hid),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/documents/preferences")),
  });
}

const preferencesMutation = ["documents", "set-preferences"] as const;

/** Each change sends every preference: saved in order, so the last one made is the one kept. */
export function useSetDocumentPreferences() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationKey: preferencesMutation,
    scope: { id: "documents-preferences" },
    mutationFn: async (body: DocumentPreferences) =>
      unwrap(await api.PUT("/api/documents/preferences", { body })),
    onSuccess: (data) => {
      // An older answer would show the values from before a change still being saved.
      if (qc.isMutating({ mutationKey: preferencesMutation }) <= 1)
        qc.setQueryData(docKeys.preferences(hid), data);
    },
  });
}

/** Where each kind of entry lives in the app's queries, refreshed when an entry is made. */
const entryQueries: Record<EntryTarget, string[]> = {
  bill: ["invoices", "calendar"],
  expense: ["transactions", "accounts", "budget"],
  subscription: ["subscriptions", "calendar"],
  event: ["calendar"],
};

/** What a document gave in other apps, and what it could still give. */
export function useDocumentEntries(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: docKeys.entries(hid, id ?? ""),
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/documents/{id}/entries", { params: { path: { id: id ?? "" } } })),
  });
}

function useRefreshEntries() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return (documentId: string, target: EntryTarget) => {
    qc.invalidateQueries({ queryKey: docKeys.entries(hid, documentId) });
    qc.invalidateQueries({ queryKey: ["documents", hid, "source"] });
    // Its other suggestions may still wait there.
    qc.invalidateQueries({ queryKey: ["inbox", hid] });
    for (const k of entryQueries[target]) qc.invalidateQueries({ queryKey: [k, hid] });
  };
}

/** Make an entry in another app from a document (as suggested, or edited). */
export function useCreateDocumentEntry() {
  const api = useApi();
  const refresh = useRefreshEntries();
  return useMutation({
    mutationFn: async ({ documentId, entry }: { documentId: string; entry: DocumentEntry }) =>
      unwrap(
        await api.POST("/api/documents/{id}/entries", {
          params: { path: { id: documentId } },
          body: entry,
        }),
      ),
    onSuccess: (_, { documentId, entry }) => refresh(documentId, entry.target),
  });
}

/** Stop suggesting this kind of entry for a document. */
export function useDismissDocumentEntry() {
  const api = useApi();
  const refresh = useRefreshEntries();
  return useMutation({
    /** `key` dismisses one suggestion (`event:1`); without it, every one of `target`. */
    mutationFn: async ({
      documentId,
      target,
      key,
    }: {
      documentId: string;
      target: EntryTarget;
      key?: string;
    }) =>
      unwrap(
        await api.POST("/api/documents/{id}/entries/{target}/dismiss", {
          params: { path: { id: documentId, target }, query: key ? { key } : {} },
        }),
      ),
    onSuccess: (_, { documentId, target }) => refresh(documentId, target),
  });
}

/** Unlink an entry from its document; the entry stays. */
export function useUnlinkDocumentEntry() {
  const api = useApi();
  const refresh = useRefreshEntries();
  return useMutation({
    mutationFn: async ({
      documentId,
      target,
      entryId,
    }: {
      documentId: string;
      target: EntryTarget;
      entryId: string;
    }) =>
      unwrap(
        await api.DELETE("/api/documents/{id}/entries/{target}/{entry_id}", {
          params: { path: { id: documentId, target, entry_id: entryId } },
        }),
      ),
    onSuccess: (_, { documentId, target }) => refresh(documentId, target),
  });
}

/** The document an entry (a bill, a transaction, a subscription, an event) comes from, or `null`
 * when it has none the member can see (or Documents is off). */
export function useEntrySource(target: EntryTarget, id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("documents");
  return useQuery({
    queryKey: docKeys.source(hid, target, id ?? ""),
    enabled: on && !!id,
    retry: false,
    queryFn: async () => {
      const r = await api.GET("/api/documents/sources/{target}/{entry_id}", {
        params: { path: { target, entry_id: id ?? "" } },
      });
      return r.response.status === 404 ? null : unwrap(r);
    },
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

// Scanning: photos of pages, adjusted one by one, saved as one PDF document.

export type Scan = Schemas["Scan"];
export type ScanPage = Schemas["ScanPage"];
export type ScanMode = Schemas["Mode"];
export type ScanPoint = Schemas["Point"];

/** Colour modes, in the order the scanner offers them. */
export const scanModes = [
  "auto",
  "color",
  "gray",
  "bw",
  "original",
] as const satisfies readonly ScanMode[];

const scanKeys = {
  one: (hid: string | null, id: string) => ["scans", hid, id] as const,
  image: (hid: string | null, scanId: string, pageId: string, version: number, kind: string) =>
    ["scans", hid, scanId, "image", pageId, version, kind] as const,
};

/**
 * Whether four corners (fractions of the photo, clockwise from the top left) make a page: all
 * inside the photo and a convex shape, as the server requires.
 */
export function scanCornersValid(c: readonly ScanPoint[]): boolean {
  if (c.length !== 4) return false;
  if (c.some((p) => p.x < 0 || p.x > 1 || p.y < 0 || p.y > 1)) return false;
  return [0, 1, 2, 3].every((i) => {
    const a = c[i] as ScanPoint;
    const b = c[(i + 1) % 4] as ScanPoint;
    const d = c[(i + 2) % 4] as ScanPoint;
    return (b.x - a.x) * (d.y - b.y) - (b.y - a.y) * (d.x - b.x) > 1e-4;
  });
}

export function useScan(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: scanKeys.one(hid, id ?? ""),
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/scans/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

export function useStartScan() {
  const api = useApi();
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/scans")),
  });
}

/** Add a photo as the scan's last page; the server finds the page's outline in it. */
export function useAddScanPage() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({
      scanId,
      file,
      filename,
    }: {
      scanId: string;
      file: Blob;
      filename: string;
    }) => {
      const form = new FormData();
      form.append("file", file, filename);
      return unwrap(
        await api.POST("/api/scans/{id}/pages", {
          params: { path: { id: scanId } },
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      );
    },
    onSuccess: (_, { scanId }) => qc.invalidateQueries({ queryKey: scanKeys.one(hid, scanId) }),
  });
}

export interface ScanPageChange {
  scanId: string;
  pageId: string;
  corners?: ScanPoint[];
  rotation?: number;
  mode?: ScanMode;
  /** New position, from 0. */
  ord?: number;
}

export function useUpdateScanPage() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ scanId, pageId, ...body }: ScanPageChange) =>
      unwrap(
        await api.PATCH("/api/scans/{id}/pages/{page_id}", {
          params: { path: { id: scanId, page_id: pageId } },
          body,
        }),
      ),
    onSuccess: (_, { scanId }) => qc.invalidateQueries({ queryKey: scanKeys.one(hid, scanId) }),
  });
}

export function useDeleteScanPage() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ scanId, pageId }: { scanId: string; pageId: string }) =>
      unwrap(
        await api.DELETE("/api/scans/{id}/pages/{page_id}", {
          params: { path: { id: scanId, page_id: pageId } },
        }),
      ),
    onSuccess: (_, { scanId }) => qc.invalidateQueries({ queryKey: scanKeys.one(hid, scanId) }),
  });
}

/** A page's upright photo, or the preview of the finished page (cached per page version). */
export function useScanPageImage(
  scanId: string | null,
  page: Pick<ScanPage, "id" | "version"> | null,
  kind: "preview" | "photo" = "preview",
) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: scanKeys.image(hid, scanId ?? "", page?.id ?? "", page?.version ?? 0, kind),
    enabled: !!scanId && !!page,
    staleTime: Number.POSITIVE_INFINITY,
    // The photo doesn't change with the page's settings.
    placeholderData: keepPreviousData,
    queryFn: async () => {
      const r = await api.GET("/api/scans/{id}/pages/{page_id}/image", {
        params: { path: { id: scanId ?? "", page_id: page?.id ?? "" }, query: { kind } },
        parseAs: "blob",
      });
      return unwrap(r) as unknown as Blob;
    },
  });
}

export interface FinishScanInput {
  scanId: string;
  title?: string;
  folder_id?: string;
  tags?: string[];
  space?: Space;
}

/** Save the pages as one PDF document. */
export function useFinishScan() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ scanId, ...body }: FinishScanInput) =>
      unwrap(await api.POST("/api/scans/{id}/finish", { params: { path: { id: scanId } }, body })),
    onSuccess: (_, { scanId }) => {
      qc.removeQueries({ queryKey: ["scans", hid, scanId] });
      return qc.invalidateQueries({ queryKey: docKeys.all(hid) });
    },
  });
}

/** Throw a scan away. */
export function useDiscardScan() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (scanId: string) =>
      unwrap(await api.DELETE("/api/scans/{id}", { params: { path: { id: scanId } } })),
    onSuccess: (_, scanId) => qc.removeQueries({ queryKey: ["scans", hid, scanId] }),
  });
}
