import { type Schemas, unwrap } from "@homy/api-client";
import { sha256 } from "@noble/hashes/sha2.js";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { keys } from "./hooks/keys";
import { useApi, useSession } from "./provider";
import { baseUrl } from "./session";

/** An export of a member's data (a `.homy` archive kept 7 days). */
export type DataExport = Schemas["DataExport"];
/** An import of a `.homy` archive, with what it brought in once done. */
export type DataImport = Schemas["DataImport"];
/** `mine`: your space and what you added elsewhere; `everything`: also what others share. */
export type ExportScope = Schemas["Scope"];
/** Where an import goes: your own space, or the household's (owners and admins). */
export type ImportTarget = "mine" | "family";

/** What an import brought in, and what it left out (per table, then per reason), per table. */
export interface ImportSummary {
  /** Records of added apps that wait until the owner adds their app. */
  waiting?: number;
  imported?: Record<string, number>;
  skipped?: Record<string, Record<string, number>>;
}

/** How many rows an import left out. */
export function skippedCount(summary: ImportSummary): number {
  return Object.values(summary.skipped ?? {})
    .flatMap((reasons) => Object.values(reasons))
    .reduce((a, b) => a + b, 0);
}

const busy = (s: string) => s === "queued" || s === "running";

/** The member's exports, polled while one is being built. */
export function useExports() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.exports(hid),
    enabled: !!hid,
    queryFn: async () => unwrap(await api.GET("/api/portability/exports")),
    refetchInterval: (q) => (q.state.data?.some((e) => busy(e.status)) ? 2000 : false),
  });
}

/** Ask for an export; the list shows it until it is ready. */
export function useRequestExport() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (scope: ExportScope) =>
      unwrap(await api.POST("/api/portability/exports", { body: { scope } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.exports(hid) }),
  });
}

/** The owner exports what a former member left, to hand it to them. */
export function useExportFormerSpace() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(
        await api.POST("/api/households/current/former-spaces/{id}/export", {
          params: { path: { id } },
        }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.exports(hid) }),
  });
}

/** Delete an export and its archive. */
export function useDeleteExport() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/portability/exports/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.exports(hid) }),
  });
}

/** The download link of a ready export: a plain link, so the archive is saved as it comes. */
export function useExportLink() {
  const server = useSession(baseUrl) ?? "";
  return (e: DataExport) =>
    `${server}/api/portability/exports/${e.id}/download?key=${encodeURIComponent(e.download_key)}`;
}

/** The member's imports, polled while one runs. */
export function useImports() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.imports(hid),
    enabled: !!hid,
    queryFn: async () => unwrap(await api.GET("/api/portability/imports")),
    refetchInterval: (q) => (q.state.data?.some((i) => busy(i.status)) ? 2000 : false),
  });
}

/** Bytes per request of a resumable upload (the server takes at most 16 MB). */
export const UPLOAD_CHUNK = 8 * 1024 * 1024;

/** SHA-256 of a file read in chunks, in lowercase hex. `onRead` gets the bytes read so far. */
export async function hashFile(file: Blob, onRead?: (read: number) => void): Promise<string> {
  const h = sha256.create();
  for (let at = 0; at < file.size; at += UPLOAD_CHUNK) {
    h.update(new Uint8Array(await file.slice(at, at + UPLOAD_CHUNK).arrayBuffer()));
    onRead?.(Math.min(at + UPLOAD_CHUNK, file.size));
  }
  return Array.from(h.digest(), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Where an import stands while the archive is read and sent. */
export type ImportProgress = { step: "hashing" | "sending"; done: number; total: number } | null;

/**
 * Import a `.homy` archive: hash it, send it in chunks (the upload resumes where the server is),
 * then hand it to the import job. `progress` says how far it is.
 */
export function useImportArchive() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const [progress, setProgress] = useState<ImportProgress>(null);
  const mutation = useMutation({
    mutationFn: async ({ file, target }: { file: File; target: ImportTarget }) => {
      const total = file.size;
      setProgress({ step: "hashing", done: 0, total });
      const sha = await hashFile(file, (done) => setProgress({ step: "hashing", done, total }));
      const up = unwrap(
        await api.POST("/api/uploads", {
          body: { filename: file.name, mime: "application/zip", size: total, sha256: sha },
        }),
      );
      let offset = up.offset;
      setProgress({ step: "sending", done: offset, total });
      while (offset < total) {
        const chunk = file.slice(offset, offset + UPLOAD_CHUNK);
        const res = await api.PATCH("/api/uploads/{id}", {
          params: { path: { id: up.id }, header: { "Upload-Offset": offset } },
          body: chunk as unknown as number[],
          bodySerializer: (b) => b as unknown as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        });
        if (res.response.status === 409) {
          // Out of step (a retry after a cut): go on from where the server is.
          offset = unwrap(
            await api.GET("/api/uploads/{id}", { params: { path: { id: up.id } } }),
          ).offset;
        } else {
          offset = unwrap(res).offset;
        }
        setProgress({ step: "sending", done: offset, total });
      }
      return unwrap(
        await api.POST("/api/portability/imports", { body: { upload_id: up.id, target } }),
      );
    },
    onSettled: () => {
      setProgress(null);
      qc.invalidateQueries({ queryKey: keys.imports(hid) });
    },
  });
  return { ...mutation, progress };
}
