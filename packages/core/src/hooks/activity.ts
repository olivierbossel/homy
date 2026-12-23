import { type Schemas, unwrap } from "@homy/api-client";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type Activity = Schemas["Activity"];
export type ActivityKind = Schemas["KindSummary"];
export type JobItem = Schemas["JobItem"];
export type JobListName = "now" | "failed" | "history";

const HISTORY_PAGE = 50;

function activityKey(hid: string | null, ...rest: string[]) {
  return ["households", hid, "activity", ...rest] as const;
}

function busy(a: Activity | undefined) {
  return !!a?.kinds.some((k) => k.queued + k.running > 0);
}

/** The household's background work, refreshed every 3 s while something runs or waits. */
export function useActivity(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid),
    queryFn: async () => unwrap(await api.GET("/api/activity")),
    enabled,
    refetchInterval: (q) => (busy(q.state.data) ? 3_000 : 10_000),
  });
}

/** Jobs running and waiting (`now`) or failures not dismissed (`failed`). */
export function useActivityJobs(list: Exclude<JobListName, "history">, poll: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid, "jobs", list),
    queryFn: async () =>
      unwrap(await api.GET("/api/activity/jobs", { params: { query: { list } } })),
    refetchInterval: poll ? 3_000 : 10_000,
  });
}

/** The last 7 days, newest first, a page at a time. */
export function useActivityHistory() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useInfiniteQuery({
    queryKey: activityKey(hid, "jobs", "history"),
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) =>
      unwrap(
        await api.GET("/api/activity/jobs", {
          params: { query: { list: "history", before: pageParam, limit: HISTORY_PAGE } },
        }),
      ),
    getNextPageParam: (last) =>
      last.length === HISTORY_PAGE ? last[last.length - 1]?.updated_at : undefined,
  });
}

/** Undismissed failures for the Settings badge; 0 for members who don't manage the household. */
export function useActivityBadge(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid, "badge"),
    queryFn: async () => unwrap(await api.GET("/api/activity/badge")).failed,
    enabled: enabled && !!hid,
    refetchInterval: 60_000,
  });
}

function useInvalidateActivity() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => qc.invalidateQueries({ queryKey: activityKey(hid) });
}

export function useRetryJob() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.POST("/api/activity/jobs/{id}/retry", { params: { path: { id } } }));
    },
    onSuccess: () => invalidate(),
  });
}

/** Dismiss one failure, or every failure without an id. */
export function useDismissJobs() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async (id?: string) =>
      id
        ? unwrap(await api.POST("/api/activity/jobs/{id}/dismiss", { params: { path: { id } } }))
        : unwrap(await api.POST("/api/activity/jobs/dismiss-failed", {})),
    onSuccess: () => invalidate(),
  });
}

export function usePauseJobs() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async (paused: boolean) =>
      unwrap(await api.PUT("/api/activity/pause", { body: { paused } })),
    onSuccess: () => invalidate(),
  });
}
