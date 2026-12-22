import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { keys } from "./keys";

export type FilesTree = Schemas["Tree"];
export type FilesFolder = Schemas["TreeFolder"];
export type FilesFile = Schemas["TreeFile"];

/** One folder of the Files view (`""` for the top): its sub-folders and files. */
export function useFilesTree(path: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.files(hid, path),
    queryFn: async () => unwrap(await api.GET("/api/files/tree", { params: { query: { path } } })),
    placeholderData: keepPreviousData,
  });
}

/** A folder as a ZIP (`""` for everything the member can see), and one file, to save. */
export function useFilesDownload() {
  const api = useApi();
  return {
    zip: async (path: string): Promise<Blob> =>
      unwrap(
        await api.GET("/api/files/zip", { params: { query: { path } }, parseAs: "blob" }),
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
