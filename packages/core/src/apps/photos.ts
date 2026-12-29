import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { canEditPicture } from "../hooks/files";
import { useCurrentHousehold, useMe } from "../hooks/households";
import { useIsGuest } from "../hooks/members";
import { useApi, useSession } from "../provider";
import { baseUrl } from "../session";
import { type Space, type SpaceFilter, useSpaces } from "../spaces";
import { searchWords } from "../tokens";
import { useAppEnabled } from "./index";

export type Photo = Schemas["Photo"];
export type Album = Schemas["Album"];

/** Image types Photos takes (matches the server). HEIC is shown as a JPEG the server makes. */
export const IMAGE_TYPES = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "image/heic",
  "image/heif",
] as const;

/** Video types Photos takes (matches the server). HEVC is played from an H.264 copy. */
export const VIDEO_TYPES = [
  "video/mp4",
  "video/quicktime",
  "video/x-m4v",
  "video/webm",
  "video/3gpp",
] as const;

export const PHOTO_TYPES = [...IMAGE_TYPES, ...VIDEO_TYPES] as const;

/** For file pickers: browsers often give HEIC and MOV files no type, so extensions are listed too. */
export const PHOTO_ACCEPT = [...PHOTO_TYPES, ".heic", ".heif", ".mov", ".mp4", ".m4v"].join(",");

const untyped = (file: { type: string }) => !file.type || file.type === "application/octet-stream";

/** Whether this file is a video Photos takes, by type or, when the browser gives none, by extension. */
export function isVideoFile(file: { type: string; name: string }): boolean {
  if ((VIDEO_TYPES as readonly string[]).includes(file.type)) return true;
  return untyped(file) && /\.(mov|mp4|m4v|qt)$/i.test(file.name);
}

/** Whether Photos takes this file, by type or, when the browser gives none, by extension. */
export function isPhotoFile(file: { type: string; name: string }): boolean {
  if ((IMAGE_TYPES as readonly string[]).includes(file.type)) return true;
  return isVideoFile(file) || (untyped(file) && /\.(heic|heif)$/i.test(file.name));
}

/**
 * Files to upload, with each Live Photo's still and motion together: an iPhone exports a Live
 * Photo as `IMG_1234.HEIC` and `IMG_1234.MOV`.
 */
export function pairLivePhotos<F extends { type: string; name: string }>(
  files: F[],
): { file: F; motion?: F }[] {
  const stem = (f: F) => f.name.replace(/\.[^.]+$/, "").toLowerCase();
  const stills = new Map<string, F>();
  for (const f of files) if (!isVideoFile(f)) stills.set(stem(f), f);
  const motions = new Map<F, F>();
  for (const f of files) {
    const still = isVideoFile(f) ? stills.get(stem(f)) : undefined;
    if (still && !motions.has(still)) motions.set(still, f);
  }
  const paired = new Set(motions.values());
  return files
    .filter((f) => !paired.has(f))
    .map((file) => ({ file, ...(motions.has(file) && { motion: motions.get(file) }) }));
}

/** `0:07`, `12:30`, `1:02:03`. */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const sec = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

export interface PhotoFilters {
  space?: SpaceFilter;
  album_id?: string;
  /** With `album_id`, the photos of its sub-albums too. */
  nested?: boolean;
  month?: string;
  /** Oldest first (else newest first). */
  oldest_first?: boolean;
  /** Leave out screenshots and photos of documents. */
  hide_documents?: boolean;
  limit?: number;
}

export const photoKeys = {
  all: (hid: string | null) => ["photos", hid] as const,
  list: (hid: string | null, f: PhotoFilters) => ["photos", hid, "list", f] as const,
  image: (hid: string | null, id: string, thumb: boolean) =>
    ["photos", hid, "image", id, thumb] as const,
  onThisDay: (hid: string | null, day: string) => ["photos", hid, "on-this-day", day] as const,
};

/** Photos taken on this day (the member's local day) in earlier years, newest first. */
export function useOnThisDay() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  const today = isoDay();
  return useQuery({
    queryKey: photoKeys.onThisDay(hid, today),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/photos/on-this-day", { params: { query: { today } } })),
  });
}

/** The first photos of the timeline (`usePhotoTimeline` has all of it). Refreshes while thumbnails are being made. */
export function usePhotos(filters: PhotoFilters = {}) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  const query = Object.fromEntries(
    Object.entries(filters).filter(([, v]) => v !== undefined && v !== ""),
  ) as PhotoFilters;
  return useQuery({
    queryKey: photoKeys.list(hid, query),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos", { params: { query } })),
    placeholderData: keepPreviousData,
    refetchInterval: (q) =>
      q.state.data?.items.some((p) => p.status === "pending") ? 2500 : false,
  });
}

/**
 * A photo's image as a Blob: the thumbnail, or the original. The thumbnail of a photo still being
 * processed is the original, so it is refetched once the photo is ready (`version`).
 */
export function usePhotoImage(id: string | null, thumb: boolean, version = "") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...photoKeys.image(hid, id ?? "", thumb), version],
    enabled: !!id,
    staleTime: Number.POSITIVE_INFINITY,
    // A long timeline shows thousands of thumbnails: keep only those just scrolled past.
    gcTime: thumb ? 60_000 : undefined,
    queryFn: async ({ signal }) => {
      const r = thumb
        ? await api.GET("/api/photos/{id}/thumbnail", {
            signal,
            params: { path: { id: id ?? "" }, query: { v: version || undefined } },
            parseAs: "blob",
          })
        : await api.GET("/api/photos/{id}/file", {
            signal,
            params: { path: { id: id ?? "" }, query: { v: version || undefined } },
            parseAs: "blob",
          });
      return unwrap(r) as unknown as Blob;
    },
  });
}

/** The `version` of a photo for `usePhotoImage`: it changes when the photo is ready, or edited. */
export const photoVersion = (p: Photo) => `${p.status}-${p.file_id}`;

/** Whether the member may edit the picture of a photo: only the one who added it. */
export function useCanEditPhoto() {
  const me = useMe().data?.user.id;
  const spaces = useSpaces().data;
  return (p: Photo) =>
    !!me &&
    p.created_by === me &&
    p.kind !== "video" &&
    p.status === "ready" &&
    canEditPicture(p.mime) &&
    spaces?.find((s) => s.id === p.space_id)?.role === "edit";
}

/** A photo's file to download: the original (HEIC stays HEIC), or with `compatible` one any
 * device opens (a JPEG for HEIC, an MP4 for converted videos). */
export function useDownloadPhoto() {
  const api = useApi();
  return async (id: string, compatible = false): Promise<Blob> =>
    unwrap(
      await api.GET("/api/photos/{id}/file", {
        params: { path: { id }, query: { download: true, compatible: compatible || undefined } },
        parseAs: "blob",
      }),
    ) as unknown as Blob;
}

/** The file name a download gets: a compatible file takes the extension of its type. */
export function downloadName(filename: string, type: string): string {
  const ext = type === "image/jpeg" ? "jpg" : type === "video/mp4" ? "mp4" : null;
  if (!ext) return filename;
  const base = filename.replace(/\.[^.]+$/, "");
  return `${base}.${ext}`;
}

function usePhotoMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSettled: () => qc.invalidateQueries({ queryKey: photoKeys.all(hid) }),
  });
}

export function useUploadPhoto() {
  return usePhotoMutation(async (api, input: { file: Blob; filename: string; space?: Space }) => {
    const form = new FormData();
    form.append("file", input.file, input.filename);
    if (input.space) form.append("space", input.space);
    return unwrap(
      await api.POST("/api/photos", {
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });
}

/** Add the motion video of a Live Photo to its still. */
export function useAttachMotion() {
  return usePhotoMutation(async (api, input: { id: string; file: Blob; filename: string }) => {
    const form = new FormData();
    form.append("file", input.file, input.filename);
    return unwrap(
      await api.POST("/api/photos/{id}/motion", {
        params: { path: { id: input.id } },
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });
}

/**
 * A URL a `<video>` element plays a video (or a Live Photo's motion) from: signed by the server
 * for a few hours, as the element can't send the session.
 */
export function useVideoUrl(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const server = useSession(baseUrl) ?? "";
  return useQuery({
    queryKey: ["photos", hid, "stream", id],
    enabled: !!id,
    staleTime: 4 * 60 * 60 * 1000,
    queryFn: async () => {
      const r = unwrap(
        await api.POST("/api/photos/{id}/stream", { params: { path: { id: id ?? "" } } }),
      );
      return `${server.replace(/\/$/, "")}${r.url}`;
    },
  });
}

/** What the server can do with videos (`video`: ffmpeg is installed). */
export function usePhotoSupport() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: ["photos", hid, "support"],
    enabled: on,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => unwrap(await api.GET("/api/photos/support")),
  });
}

export function useMovePhoto() {
  return usePhotoMutation(async (api, { id, space }: { id: string; space: Space }) =>
    unwrap(await api.PATCH("/api/photos/{id}", { params: { path: { id } }, body: { space } })),
  );
}

export function useDeletePhoto() {
  return usePhotoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/photos/{id}", { params: { path: { id } } })),
  );
}

export function useAlbums() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "albums"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/albums")),
  });
}

export function useCreateAlbum() {
  return usePhotoMutation(async (api, body: Schemas["NewAlbum"]) =>
    unwrap(await api.POST("/api/albums", { body })),
  );
}

export function useUpdateAlbum() {
  return usePhotoMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdateAlbum"]) =>
    unwrap(await api.PATCH("/api/albums/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteAlbum() {
  return usePhotoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/albums/{id}", { params: { path: { id } } })),
  );
}

export function useAddToAlbum() {
  return usePhotoMutation(async (api, { id, photo_ids }: { id: string; photo_ids: string[] }) =>
    unwrap(
      await api.POST("/api/albums/{id}/photos", { params: { path: { id } }, body: { photo_ids } }),
    ),
  );
}

/** An album of the photos a search finds (an event, a place), up to the 300 the view shows. */
export function useAlbumFromSearch() {
  return usePhotoMutation(
    async (api, { search, ...album }: { search: PhotoSearch } & Schemas["NewAlbum"]) => {
      const found = unwrap(
        await api.GET("/api/photos/search", { params: { query: { ...search, limit: 300 } } }),
      );
      const made = unwrap(await api.POST("/api/albums", { body: album }));
      unwrap(
        await api.POST("/api/albums/{id}/photos", {
          params: { path: { id: made.id } },
          body: { photo_ids: found.items.map((p) => p.id) },
        }),
      );
      return made;
    },
  );
}

export function useRemoveFromAlbum() {
  return usePhotoMutation(async (api, { id, photo_id }: { id: string; photo_id: string }) =>
    unwrap(
      await api.DELETE("/api/albums/{id}/photos/{photo_id}", {
        params: { path: { id, photo_id } },
      }),
    ),
  );
}

/** File photos in an album (their folder on storages), by date with a pattern; `null` takes them out. */
export function useFilePhotos() {
  return usePhotoMutation(async (api, body: Schemas["FilePhotos"]) =>
    unwrap(await api.POST("/api/photos/file", { body })),
  );
}

/** Albums at the top: those without a parent, or whose parent the member can't see. */
export function topAlbums(albums: Album[]): Album[] {
  const ids = new Set(albums.map((a) => a.id));
  return albums.filter((a) => !a.parent_id || !ids.has(a.parent_id));
}

/** The sub-albums of an album the member can see. */
export function subAlbums(albums: Album[], parentId: string): Album[] {
  return albums.filter((a) => a.parent_id === parentId);
}

/** The albums from the top down to `id` (empty when unknown). */
export function albumTrail(albums: Album[], id: string | null | undefined): Album[] {
  const byId = new Map(albums.map((a) => [a.id, a]));
  const trail: Album[] = [];
  let next = id ? byId.get(id) : undefined;
  while (next && trail.length < 32) {
    trail.unshift(next);
    next = next.parent_id ? byId.get(next.parent_id) : undefined;
  }
  return trail;
}

/** Every album with its path (`Trips › 2026`), in tree order, for pickers. */
export function albumOptions(albums: Album[]): { album: Album; path: string; depth: number }[] {
  const out: { album: Album; path: string; depth: number }[] = [];
  const walk = (list: Album[], prefix: string, depth: number) => {
    for (const a of list) {
      const path = prefix ? `${prefix} › ${a.name}` : a.name;
      out.push({ album: a, path, depth });
      if (depth < 32) walk(subAlbums(albums, a.id), path, depth + 1);
    }
  };
  walk(topAlbums(albums), "", 0);
  return out;
}

/**
 * The albums with every word of `query` at the start of a word of their path, whatever its case and
 * accents: first those whose own name starts with it, then those it is in the name of, then the
 * albums inside them.
 */
export function findAlbums(albums: Album[], query: string): ReturnType<typeof albumOptions> {
  const options = albumOptions(albums);
  const q = searchWords(query).trimEnd();
  if (!q) return options;
  const asked = q.trim().split(" ");
  const has = (text: string) => asked.every((w) => searchWords(text).includes(` ${w}`));
  const rank = (name: string) => (searchWords(name).startsWith(q) ? 0 : has(name) ? 1 : 2);
  return options
    .filter((o) => has(o.path))
    .map((o) => ({ o, rank: rank(o.album.name) }))
    .sort((a, b) => a.rank - b.rank)
    .map(({ o }) => o);
}

/** Ready-made filing patterns. */
export const ALBUM_PATTERNS = ["%year", "%year/%month", "%year/%month_name", "%year/%month/%day"];

/** The sub-album names a pattern gives for a date (matches the server): `%year/%month` → 2026, 12. */
export function patternNames(pattern: string, date: Date, lang: string): string[] {
  const month = date.toLocaleDateString(lang === "fr" ? "fr" : "en", { month: "long" });
  const values: Record<string, string> = {
    "%month_name": month.charAt(0).toUpperCase() + month.slice(1),
    "%month": String(date.getMonth() + 1).padStart(2, "0"),
    "%year": String(date.getFullYear()),
    "%day": String(date.getDate()).padStart(2, "0"),
  };
  return pattern
    .split("/")
    .map((level) => level.replace(/%month_name|%month|%year|%day/g, (t) => values[t] ?? t).trim())
    .filter(Boolean);
}

/** `YYYY-MM` of when a photo was taken (or added), in local time. */
export function photoMonth(p: Photo): string {
  const d = new Date(p.taken_at ?? p.created_at);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** The timeline section of a photo, in local time: `YYYY-MM-DD`, `YYYY-MM` or `YYYY`. */
export function photoSection(
  p: { taken_at?: string | null; created_at?: string },
  grouping: "day" | "month" | "year",
): string {
  const d = new Date(p.taken_at ?? p.created_at ?? 0);
  const y = String(d.getFullYear());
  const m = String(d.getMonth() + 1).padStart(2, "0");
  if (grouping === "year") return y;
  if (grouping === "month") return `${y}-${m}`;
  return `${y}-${m}-${String(d.getDate()).padStart(2, "0")}`;
}

/** A section's title, such as "12 May 2026", "May 2026" or "2026"; `short` is for a phone's bar. */
export function sectionLabel(key: string, locale: string, short = false): string {
  const [y, m, d] = key.split("-").map(Number);
  if (m === undefined) return String(y);
  const date = new Date(y ?? 2000, m - 1, d ?? 1);
  return date.toLocaleDateString(locale, {
    year: "numeric",
    month: short ? "short" : "long",
    ...(d !== undefined ? { day: "numeric", weekday: short ? undefined : "long" } : {}),
  });
}

// ---------------------------------------------------------------- what analysis finds

export type Person = Schemas["Person"];
export type Face = Schemas["Face"];
export type PhotoPlace = Schemas["PlaceCount"];
export type PhotoEvent = Schemas["PhotoEvent"];
export type DuplicateGroup = Schemas["DuplicateGroup"];
export type PhotoSearch = {
  q?: string;
  person_id?: string;
  place?: string;
  from?: string;
  to?: string;
  kind?: "photo" | "video" | "live";
  album_id?: string;
  documents?: boolean;
  space?: SpaceFilter;
};

/** Whether a search asks for anything. */
export function isSearch(s: PhotoSearch | null | undefined): s is PhotoSearch {
  return !!s && Object.values(s).some((v) => v !== undefined && v !== "");
}

/** Photos matching a search, best first. Off while the search is empty. */
export function usePhotoSearch(search: PhotoSearch | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  const query = Object.fromEntries(
    Object.entries(search ?? {}).filter(([, v]) => v !== undefined && v !== ""),
  ) as PhotoSearch;
  return useQuery({
    queryKey: [...photoKeys.all(hid), "search", query],
    enabled: on && isSearch(query),
    queryFn: async () =>
      unwrap(await api.GET("/api/photos/search", { params: { query: { ...query, limit: 300 } } })),
    placeholderData: keepPreviousData,
  });
}

/** The people recognised in photos the member can see, most photographed first. */
export function usePeople(hidden = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "people", hidden],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/photos/people", { params: { query: { hidden } } })),
  });
}

export function useUpdatePerson() {
  return usePhotoMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdatePerson"]) =>
    unwrap(await api.PATCH("/api/photos/people/{id}", { params: { path: { id } }, body })),
  );
}

export function useMergePerson() {
  return usePhotoMutation(async (api, { id, into }: { id: string; into: string }) =>
    unwrap(
      await api.POST("/api/photos/people/{id}/merge", {
        params: { path: { id } },
        body: { into },
      }),
    ),
  );
}

/** What analysis found in a photo: tags, faces, coordinates. */
export function usePhotoDetails(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...photoKeys.all(hid), "details", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/photos/{id}/details", { params: { path: { id: id ?? "" } } })),
  });
}

export function useUpdateFace() {
  return usePhotoMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdateFace"]) =>
    unwrap(await api.PATCH("/api/photos/faces/{id}", { params: { path: { id } }, body })),
  );
}

/** Say that someone is in a photo: a person Homy knows, or a name. */
export function useNameOnPhoto() {
  return usePhotoMutation(async (api, { id, ...body }: { id: string } & Schemas["NamePerson"]) =>
    unwrap(await api.POST("/api/photos/{id}/people", { params: { path: { id } }, body })),
  );
}

/** Delete every face and person of the household (owner). */
export function useDeleteFaces() {
  return usePhotoMutation(async (api, _: undefined) =>
    unwrap(await api.DELETE("/api/photos/faces", {})),
  );
}

export function usePhotoPlaces() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "places"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/places")),
  });
}

export function usePhotoEvents() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "events"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/events", { params: { query: {} } })),
  });
}

/** The search that opens an event: from its first photo to just after its last. */
export function eventSearch(e: PhotoEvent): PhotoSearch {
  return { from: e.start, to: new Date(new Date(e.end).getTime() + 1000).toISOString() };
}

export function usePhotoDuplicates() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "duplicates"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/duplicates")),
  });
}

/** Photos where nothing is sharp, blurriest first, except those a member keeps. */
export function useBlurryPhotos() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "blurry"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/blurry")),
  });
}

/** Keep a blurry photo: it is not suggested again. */
export function useKeepBlurry() {
  return usePhotoMutation(async (api, id: string) => {
    unwrap(await api.POST("/api/photos/{id}/keep-blurry", { params: { path: { id } } }));
  });
}

/** Photos that look like documents, found without AI, waiting for an answer. */
export function useDocumentSuggestions() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "documents"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/documents")),
  });
}

/** Send a photo of a document to my Inbox (it leaves Photos), or keep it as a photo. */
export function useAnswerDocument() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, document }: { id: string; document: boolean }) => {
      unwrap(
        await api.POST("/api/photos/{id}/document", {
          params: { path: { id } },
          body: { document },
        }),
      );
    },
    onSettled: (_data, _error, { document }) => {
      if (document) void qc.invalidateQueries({ queryKey: ["inbox", hid] });
      return qc.invalidateQueries({ queryKey: photoKeys.all(hid) });
    },
  });
}

/**
 * A photo described without AI, from what is known: "Lisbon, 12 May 2026" and who is in it.
 * `null` when neither the place nor anyone is known: the date alone says nothing new.
 */
export function photoFacts(
  photo: Pick<Photo, "place_city" | "taken_at">,
  names: string[],
  locale: string,
): { when: string; people: string } | null {
  if (!photo.place_city && names.length === 0) return null;
  const date =
    photo.taken_at && new Date(photo.taken_at).toLocaleDateString(locale, { dateStyle: "long" });
  return {
    when: [photo.place_city, date].filter(Boolean).join(", "),
    people: new Intl.ListFormat(locale, { type: "conjunction" }).format([...new Set(names)]),
  };
}

/** How far analysis has come; refreshes while photos wait for it. */
export function usePhotoAnalysis() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "analysis"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/analysis")),
    refetchInterval: (q) => {
      const d = q.state.data;
      return d && d.on.length > 0 && d.analysed < d.total ? 2000 : false;
    },
  });
}

export function useAnalyseLibrary() {
  return usePhotoMutation(async (api, _: undefined) =>
    unwrap(await api.POST("/api/photos/analysis")),
  );
}

export type PhotoSettings = Schemas["PhotoSettings"];

/** The household's Photos settings (everyone reads them). */
export function usePhotoSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "settings"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/settings")),
  });
}

/** Change the household's Photos settings (owner and admins). */
export function useSetPhotoSettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: PhotoSettings) =>
      unwrap(await api.PUT("/api/photos/settings", { body })),
    onSuccess: (data) => qc.setQueryData([...photoKeys.all(hid), "settings"], data),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: photoKeys.all(hid), predicate: notImage });
      qc.invalidateQueries({ queryKey: ["households", hid, "activity"] });
    },
  });
}

/** Every photos query but images: those don't change with settings and would all reload. */
const notImage = (q: { queryKey: readonly unknown[] }) =>
  q.queryKey[2] !== "image" && q.queryKey[2] !== "stream";

/** Whether I may name, hide and merge people and fix faces: not guests, and only the owner and
 * admins when the household's Photos settings say so. */
export function useCanManagePeople(): boolean {
  const guest = useIsGuest();
  const role = useCurrentHousehold()?.role;
  const managers = usePhotoSettings().data?.people_managers;
  if (guest) return false;
  return managers !== "admins" || role === "owner" || role === "admin";
}

export type Compression = Schemas["Compression"];
export type CompressionStatus = Schemas["CompressionStatus"];
export type CompressionEstimate = Schemas["CompressionEstimate"];

/** What compression the server can do, how much of the library waits, and what it saved
 * (owner and admins). Polls while a library run is going. */
export function usePhotoCompression(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "compression"],
    enabled: on && enabled,
    queryFn: async () => unwrap(await api.GET("/api/photos/compression")),
    refetchInterval: (q) => (q.state.data?.running ? 3000 : false),
  });
}

/** Estimate the space compressing the library with these settings would save. */
export function useEstimateCompression() {
  const api = useApi();
  return useMutation({
    mutationFn: async (body: Compression) =>
      unwrap(await api.POST("/api/photos/compression/estimate", { body })),
  });
}

/** Compress every photo and video stored as original, with the saved settings. Not reversible. */
export function useCompressLibrary() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/photos/compression/run")),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: [...photoKeys.all(hid), "compression"] });
      qc.invalidateQueries({ queryKey: ["households", hid, "activity"] });
    },
  });
}

/** Compress one photo or video now, with the household's settings, even when the household
 * stores originals (owner and admins). Runs in the background; the original is replaced. */
export function useCompressPhoto() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/photos/{id}/compress", { params: { path: { id } } })),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: [...photoKeys.all(hid), "compression"] });
      qc.invalidateQueries({ queryKey: ["households", hid, "activity"] });
    },
  });
}

export type PhotoPreferences = Schemas["PhotoPreferences"];
export type MyPhotos = Schemas["MyPhotos"];

/** My own Photos preferences, where my uploads go, and who I am in the photos. */
export function usePhotoPreferences() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: [...photoKeys.all(hid), "preferences"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/photos/preferences")),
  });
}

function useMyPhotosMutation<T>(
  fn: (api: ReturnType<typeof useApi>, body: T) => Promise<MyPhotos>,
) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (body: T) => fn(api, body),
    onSuccess: (data) => qc.setQueryData([...photoKeys.all(hid), "preferences"], data),
    onSettled: () => {
      qc.invalidateQueries({
        queryKey: photoKeys.all(hid),
        predicate: (q) => notImage(q) && q.queryKey[2] !== "preferences",
      });
    },
  });
}

/** Change my own Photos preferences. */
export function useSetPhotoPreferences() {
  return useMyPhotosMutation(async (api, body: PhotoPreferences) =>
    unwrap(await api.PUT("/api/photos/preferences", { body })),
  );
}

/** Say which person I am, and keep me out of face recognition or let me back in. */
export function useSetPhotoMe() {
  return useMyPhotosMutation(async (api, body: Schemas["SetMe"]) =>
    unwrap(await api.PUT("/api/photos/me", { body })),
  );
}

// ------------------------------------------------------------ links to albums

/** A photo a visitor sent through a link to an album, waiting to be accepted. */
export type VisitorPhoto = Schemas["VisitorPhoto"];

/** How much a link to an album would show: its photos, its sub-albums, and what only I see. */
export function useAlbumReach(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["photos", hid, "reach", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/albums/{id}/reach", { params: { path: { id: id ?? "" } } })),
  });
}

/** What visitors sent to albums I can edit (or to one of them), oldest first. */
export function useVisitorPhotos(album?: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  return useQuery({
    queryKey: ["photos", hid, "visitors", album ?? ""],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/visitor-photos", { params: { query: { album_id: album } } })),
  });
}

/** The picture of a visitor's photo that waits. */
export function useVisitorPhotoImage(p: VisitorPhoto) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["visitor-photo-image", hid, p.id],
    enabled: p.has_thumb,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/visitor-photos/{id}/thumbnail", {
          params: { path: { id: p.id } },
          parseAs: "blob",
        }),
      ) as unknown as Blob,
  });
}

/** Add visitors' photos to their album (`accept`), or delete them. */
export function useDecideVisitorPhotos() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: { ids: string[]; accept: boolean }) =>
      unwrap(await api.POST("/api/visitor-photos/decision", { body })),
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: ["inbox", hid] });
      return qc.invalidateQueries({ queryKey: photoKeys.all(hid) });
    },
  });
}
