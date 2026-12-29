import type { Schemas } from "@homy/api-client";
import { unwrap } from "@homy/api-client";
import { keepPreviousData, useInfiniteQuery } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

/** Something the member shares in Homy: they added it, and others see it (or a guardian must agree). */
export type SharedInHomy = Schemas["SharedItem"];

/** What the member shares in Homy, in every space they see, the latest added first. */
export function useSharedItems(filters: { kind?: string; space?: string; q?: string } = {}) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const query = {
    kind: filters.kind || undefined,
    space: filters.space || undefined,
    q: filters.q?.trim() || undefined,
  };
  return useInfiniteQuery({
    queryKey: ["households", hid, "shared-items", query],
    enabled: !!hid,
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) =>
      unwrap(
        await api.GET("/api/spaces/shared", { params: { query: { ...query, cursor: pageParam } } }),
      ),
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    placeholderData: keepPreviousData,
  });
}
