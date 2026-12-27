import { type Schemas, unwrap } from "@homy/api-client";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { useApi, useSession } from "../provider";

export type Activity = Schemas["Activity"];
export type JobGroup = Schemas["JobGroup"];
export type ActivityBadge = Schemas["ActivityBadge"];
export type ModelDownload = Schemas["ModelDownload"];
export type JobItem = Schemas["JobItem"];
export type JobListName = "running" | "waiting" | "failed" | "history";

const HISTORY_PAGE = 50;

function activityKey(hid: string | null, ...rest: string[]) {
  return ["households", hid, "activity", ...rest] as const;
}

/** Something runs, or waits and may run any moment. */
export function activityBusy(a: Activity | undefined) {
  return (
    !!a &&
    (a.downloads.length > 0 ||
      a.groups.some((g) => g.running > 0 || (g.queued > 0 && !a.paused_at && !g.paused_at)))
  );
}

/** The household's background work, refreshed every 2 s while something runs. */
export function useActivity() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid),
    queryFn: async () => unwrap(await api.GET("/api/activity")),
    refetchInterval: (q) => (activityBusy(q.state.data) ? 2_000 : 10_000),
  });
}

/** Jobs running, waiting (of one kind of work), or failed and not dismissed. */
export function useActivityJobs(
  list: Exclude<JobListName, "history">,
  { poll, group }: { poll: boolean; group?: string },
) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid, "jobs", list, group ?? ""),
    queryFn: async () =>
      unwrap(await api.GET("/api/activity/jobs", { params: { query: { list, group } } })),
    refetchInterval: poll ? 2_000 : 10_000,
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

/** Loads failures and the last 7 days again when a job starts or ends: neither list polls quickly. */
export function useRefreshFinishedJobs(activity: Activity | undefined) {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const now = activity?.groups
    .map((g) => [g.running, g.queued, g.failed, g.done_today].join())
    .join(";");
  const seen = useRef(now);
  useEffect(() => {
    if (now === undefined || seen.current === now) return;
    const first = seen.current === undefined;
    seen.current = now;
    if (first) return;
    for (const list of ["failed", "history"])
      void qc.invalidateQueries({ queryKey: activityKey(hid, "jobs", list) });
  }, [now, qc, hid]);
}

/** What the sidebar shows of the background work: what runs, and failures for managers. */
export function useActivityBadge(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: activityKey(hid, "badge"),
    queryFn: async () => unwrap(await api.GET("/api/activity/badge")),
    enabled: enabled && !!hid,
    refetchInterval: (q) => {
      const b = q.state.data;
      return b && (b.running > 0 || b.downloads > 0 || b.job) ? 5_000 : 20_000;
    },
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

/** Pause, resume or stop one job. */
export function useControlJob() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async ({ id, action }: { id: string; action: "pause" | "resume" | "cancel" }) => {
      const params = { params: { path: { id } } };
      unwrap(
        action === "pause"
          ? await api.POST("/api/activity/jobs/{id}/pause", params)
          : action === "resume"
            ? await api.POST("/api/activity/jobs/{id}/resume", params)
            : await api.POST("/api/activity/jobs/{id}/cancel", params),
      );
    },
    // Even refused: the job may be over, so show what it is now.
    onSettled: () => invalidate(),
  });
}

/** Pause a kind of work, or turn it off or on. */
export function useUpdateJobGroup() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async ({ id, ...body }: { id: string; paused?: boolean; enabled?: boolean }) =>
      unwrap(
        await api.PUT("/api/activity/groups/{group}", { params: { path: { group: id } }, body }),
      ),
    onSuccess: () => invalidate(),
  });
}

/** Pause or resume all of the household's work. */
export function usePauseJobs() {
  const api = useApi();
  const invalidate = useInvalidateActivity();
  return useMutation({
    mutationFn: async (paused: boolean) =>
      unwrap(await api.PUT("/api/activity/pause", { body: { paused } })),
    onSuccess: () => invalidate(),
  });
}
