import { type paths, unwrap } from "@homy/api-client";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

/** The logs of the whole installation (its admins), or of the current household (its owner). */
export type LogScope = "instance" | "household";
export type LogFilters = Omit<
  NonNullable<paths["/api/instance/logs"]["get"]["parameters"]["query"]>,
  "cursor" | "limit"
>;

const PAGE = 50;

const logsKey = (scope: LogScope, hid: string | null, ...rest: unknown[]) =>
  ["logs", scope, scope === "household" ? hid : null, ...rest] as const;

/** Newest first, a page at a time. */
export function useLogs(scope: LogScope, filters: LogFilters) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useInfiniteQuery({
    queryKey: logsKey(scope, hid, "list", filters),
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) => {
      const params = { query: { ...filters, cursor: pageParam, limit: PAGE } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/logs", { params })
          : await api.GET("/api/logs", { params }),
      );
    },
    getNextPageParam: (last) => last.next ?? undefined,
  });
}

/** Everything one action caused, in order. */
export function useLogTrace(scope: LogScope, id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: logsKey(scope, hid, "trace", id),
    queryFn: async () => {
      const params = { path: { id: id ?? "" } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/logs/traces/{id}", { params })
          : await api.GET("/api/logs/traces/{id}", { params }),
      );
    },
    enabled: !!id,
  });
}
