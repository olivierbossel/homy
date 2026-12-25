import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { useApi, useSession } from "../provider";
import { childFolder, type FolderSource, parentFolder, startAt } from "./folder-browser";
import { keys } from "./keys";

export type StorageKind = "s3" | "webdav" | "sftp" | "smb" | "folder";
export type StorageTarget = Schemas["Target"];
export type StorageLocation = Schemas["Location"];
export type NewStorageLocation = Schemas["NewLocation"];

/** The kinds of data routed separately, in display order. */
export const STORAGE_TARGETS: StorageTarget[] = [
  "default",
  "photos",
  "documents",
  "inbox",
  "thumbnails",
];

/** Connected storages, routes and moves (household owner). Polls while files are moving. */
export function useStorage(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.storages(hid),
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/storage")),
    refetchInterval: (q) => ((q.state.data?.moves.pending ?? 0) > 0 ? 2000 : false),
  });
}

function useInvalidate() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => {
    void qc.invalidateQueries({ queryKey: keys.storages(hid) });
    void qc.invalidateQueries({ queryKey: keys.storage(hid) });
  };
}

/** Try a storage's settings without saving them. */
export function useTestStorage() {
  const api = useApi();
  return useMutation({
    mutationFn: async (body: NewStorageLocation) => {
      unwrap(await api.POST("/api/storage/locations/test", { body }));
    },
  });
}

export function useCreateStorage() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (body: NewStorageLocation) =>
      unwrap(await api.POST("/api/storage/locations", { body })),
    onSuccess: invalidate,
  });
}

export function useUpdateStorage() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async ({ id, ...body }: { id: string } & Schemas["UpdateLocation"]) =>
      unwrap(await api.PATCH("/api/storage/locations/{id}", { params: { path: { id } }, body })),
    onSuccess: invalidate,
  });
}

export function useDeleteStorage() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/storage/locations/{id}", { params: { path: { id } } }));
    },
    onSuccess: invalidate,
  });
}

/** Test a connected storage now. */
export function useCheckStorage() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/storage/locations/{id}/check", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

/** Stop using a storage and bring its files back where their routes point. */
export function useEmptyStorage() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/storage/locations/{id}/empty", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

export function useSetStorageRoutes() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (body: Schemas["SetRoutes"]) =>
      unwrap(await api.PUT("/api/storage/routes", { body })),
    onSuccess: invalidate,
  });
}

/** Move every file to where its route points. */
export function useMoveStorageFiles() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/storage/moves")),
    onSuccess: invalidate,
  });
}

/** Encrypt members' private files wherever they are stored (or stop). */
export function useSetPrivateEncryption() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (enabled: boolean) =>
      unwrap(await api.PUT("/api/storage/private-encryption", { body: { enabled } })),
    onSuccess: invalidate,
  });
}

/** An encryption key, to open files without Homy. Needs the owner's password. */
export function useExportStorageKey() {
  const api = useApi();
  return useMutation({
    mutationFn: async (body: Schemas["ExportKey"]) =>
      unwrap(await api.POST("/api/storage/keys/export", { body })),
  });
}

export type StorageImport = Schemas["Import"];
export type NewStorageImport = Schemas["NewImport"];

/** Folders of the household's storages indexed in place. Polls while one is being scanned. */
export function useStorageImports(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.storageImports(hid),
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/storage/imports")),
    refetchInterval: (q) =>
      q.state.data?.some((i) => i.status === "queued" || i.status === "scanning") ? 2000 : false,
  });
}

function useInvalidateImports() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => {
    void qc.invalidateQueries({ queryKey: keys.storageImports(hid) });
    void qc.invalidateQueries({ queryKey: keys.storages(hid) });
  };
}

/** Import a folder of a storage as photos or documents (files stay where they are). */
export function useCreateStorageImport() {
  const api = useApi();
  const invalidate = useInvalidateImports();
  return useMutation({
    mutationFn: async ({ locationId, ...body }: { locationId: string } & NewStorageImport) =>
      unwrap(
        await api.POST("/api/storage/locations/{id}/imports", {
          params: { path: { id: locationId } },
          body,
        }),
      ),
    onSuccess: invalidate,
  });
}

export function useUpdateStorageImport() {
  const api = useApi();
  const invalidate = useInvalidateImports();
  return useMutation({
    mutationFn: async ({ id, ...body }: { id: string } & Schemas["UpdateImport"]) =>
      unwrap(await api.PATCH("/api/storage/imports/{id}", { params: { path: { id } }, body })),
    onSuccess: invalidate,
  });
}

/** Stop importing a folder: its items leave Homy, its files stay on the storage. */
export function useDeleteStorageImport() {
  const api = useApi();
  const invalidate = useInvalidateImports();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/storage/imports/{id}", { params: { path: { id } } }));
    },
    onSuccess: invalidate,
  });
}

export function useScanStorageImport() {
  const api = useApi();
  const invalidate = useInvalidateImports();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/storage/imports/{id}/scan", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

/** The folders of a connected storage, from its top, to import one. */
export function useStorageFolders(locationId: string): FolderSource {
  const api = useApi();
  return useMemo(() => {
    const list = async (path: string) =>
      unwrap(
        await api.GET("/api/storage/locations/{id}/folders", {
          params: { path: { id: locationId }, query: { path } },
        }),
      );
    return { list, start: (value) => startAt(list, value) };
  }, [api, locationId]);
}

/**
 * The folders of a storage as its form describes it, saved or not, to choose where Homy keeps its
 * files. `locationId` when editing: secrets left out of `settings` are the stored ones.
 */
export function useFormStorageFolders(
  settings: NewStorageLocation["settings"],
  locationId?: string,
): FolderSource {
  const api = useApi();
  const body = (path: string) => ({ settings, location_id: locationId, path });
  const list = async (path: string) =>
    unwrap(await api.POST("/api/storage/folders/browse", { body: body(path) }));
  return {
    list,
    start: (value) => startAt(list, value),
    create: async (parent, name) =>
      unwrap(await api.POST("/api/storage/folders", { body: body(childFolder(parent, name)) })),
  };
}

/** The server's folders an installation admin may connect. */
export function useServerFolders(): FolderSource {
  const api = useApi();
  return useMemo(() => {
    const list = async (path: string) => {
      const l = unwrap(
        await api.GET("/api/storage/server-folders", { params: { query: { path } } }),
      );
      // The top only lists the allowed folders: it isn't one.
      return { ...l, selectable: l.path !== "" };
    };
    return {
      list,
      start: (value) => startAt(list, value.trim(), parentFolder(value.trim())),
      create: async (parent, name) =>
        unwrap(
          await api.POST("/api/storage/server-folders", {
            body: { path: childFolder(parent, name) },
          }),
        ),
    };
  }, [api]);
}
