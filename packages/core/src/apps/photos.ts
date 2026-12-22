import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import type { Space, SpaceFilter } from "../spaces";
import { useAppEnabled } from "./index";

export type Photo = Schemas["Photo"];
export type Album = Schemas["Album"];

/** Image types Photos takes (matches the server). HEIC is shown as a JPEG the server makes. */
export const PHOTO_TYPES = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "image/heic",
  "image/heif",
] as const;

/** For file pickers: browsers often give HEIC files no type, so their extensions are listed too. */
export const PHOTO_ACCEPT = [...PHOTO_TYPES, ".heic", ".heif"].join(",");

/** Whether Photos takes this file, by type or, when the browser gives none, by extension. */
export function isPhotoFile(file: { type: string; name: string }): boolean {
  if ((PHOTO_TYPES as readonly string[]).includes(file.type)) return true;
  return (
    (!file.type || file.type === "application/octet-stream") && /\.(heic|heif)$/i.test(file.name)
  );
}

export interface PhotoFilters {
  space?: SpaceFilter;
  album_id?: string;
  month?: string;
  limit?: number;
}

const photoKeys = {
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

/** The timeline, newest first. Refreshes while thumbnails are being made. */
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
    queryFn: async () => {
      const r = thumb
        ? await api.GET("/api/photos/{id}/thumbnail", {
            params: { path: { id: id ?? "" } },
            parseAs: "blob",
          })
        : await api.GET("/api/photos/{id}/file", {
            params: { path: { id: id ?? "" } },
            parseAs: "blob",
          });
      return unwrap(r) as unknown as Blob;
    },
  });
}

/** The original file of a photo (HEIC stays HEIC), to download. */
export function useDownloadPhoto() {
  const api = useApi();
  return async (id: string): Promise<Blob> =>
    unwrap(
      await api.GET("/api/photos/{id}/file", {
        params: { path: { id }, query: { download: true } },
        parseAs: "blob",
      }),
    ) as unknown as Blob;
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

export function useRemoveFromAlbum() {
  return usePhotoMutation(async (api, { id, photo_id }: { id: string; photo_id: string }) =>
    unwrap(
      await api.DELETE("/api/albums/{id}/photos/{photo_id}", {
        params: { path: { id, photo_id } },
      }),
    ),
  );
}

/** `YYYY-MM` of when a photo was taken (or added), in local time. */
export function photoMonth(p: Photo): string {
  const d = new Date(p.taken_at ?? p.created_at);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}
