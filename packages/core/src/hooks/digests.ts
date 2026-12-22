import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type DigestSettings = Schemas["DigestSettings"];
export type DigestEvery = "off" | "daily" | "weekly";
export const DIGEST_EVERY: DigestEvery[] = ["off", "daily", "weekly"];

const digestKeys = {
  all: (hid: string | null) => ["digest", hid] as const,
  settings: (hid: string | null) => ["digest", hid, "settings"] as const,
  preview: (hid: string | null) => ["digest", hid, "preview"] as const,
};

/** My digest in the current household: when it comes, and whether I have a chat to get it in. */
export function useDigest() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: digestKeys.settings(hid),
    queryFn: async () => unwrap(await api.GET("/api/me/digest")),
  });
}

/** What my digest would say today (`text: null` when there is nothing to tell). */
export function useDigestPreview() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: digestKeys.preview(hid),
    queryFn: async () => unwrap(await api.GET("/api/me/digest/preview")),
  });
}

export function useSetDigest() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["SetDigest"]) =>
      unwrap(await api.PUT("/api/me/digest", { body })),
    onSuccess: (data) => qc.setQueryData(digestKeys.settings(hid), data),
    onSettled: () => qc.invalidateQueries({ queryKey: digestKeys.all(hid) }),
  });
}

/** Send today's digest to my linked chats now. */
export function useSendDigest() {
  const api = useApi();
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/me/digest/send")),
  });
}
