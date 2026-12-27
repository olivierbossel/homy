import { type paths, type Schemas, unwrap } from "@homy/api-client";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useHomy, useSession } from "../provider";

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

export type LogIssue = Schemas["LogIssue"];

/** Errors grouped into issues, the latest first. */
export function useLogIssues(scope: LogScope, status: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: logsKey(scope, hid, "issues", status),
    queryFn: async () => {
      const params = { query: { status } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/issues", { params })
          : await api.GET("/api/logs/issues", { params }),
      );
    },
  });
}

/** One issue: its notes, its latest times and what changed just before it began. */
export function useLogIssue(scope: LogScope, id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: logsKey(scope, hid, "issue", id),
    queryFn: async () => {
      const params = { path: { id: id ?? "" } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/issues/{id}", { params })
          : await api.GET("/api/logs/issues/{id}", { params }),
      );
    },
    enabled: !!id,
  });
}

/** Installation admins only. */
export function useUpdateLogIssue() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, ...body }: { id: string } & Schemas["UpdateIssue"]) =>
      unwrap(await api.PATCH("/api/instance/issues/{id}", { params: { path: { id } }, body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["logs"] }),
  });
}

/** Issues that need an installation admin's look: new or back in the last week. */
export function useFreshIssues(enabled: boolean) {
  const api = useApi();
  return useQuery({
    queryKey: logsKey("instance", null, "fresh"),
    enabled,
    refetchInterval: 5 * 60_000,
    queryFn: async () => unwrap(await api.GET("/api/instance/issues/fresh")).count,
  });
}

export type ProblemReport = Schemas["ProblemReport"];

/** Problems members reported, the latest first. */
export function useProblemReports(scope: LogScope, handled: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: logsKey(scope, hid, "reports", handled),
    queryFn: async () => {
      const params = { query: { handled } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/reports", { params })
          : await api.GET("/api/logs/reports", { params }),
      );
    },
  });
}

/** One report, with what the app did just before and the problems it met. */
export function useProblemReport(scope: LogScope, id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: logsKey(scope, hid, "report", id),
    queryFn: async () => {
      const params = { path: { id: id ?? "" } };
      return unwrap(
        scope === "instance"
          ? await api.GET("/api/instance/reports/{id}", { params })
          : await api.GET("/api/logs/reports/{id}", { params }),
      );
    },
    enabled: !!id,
  });
}

/** Installation admins only. */
export function useHandleReport() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, handled }: { id: string; handled: boolean }) =>
      unwrap(
        await api.PATCH("/api/instance/reports/{id}", {
          params: { path: { id } },
          body: { handled },
        }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["logs"] }),
  });
}

/** Report a problem in the member's words, with what the app knows of it. */
export function useReportProblem() {
  const { api, problems } = useHomy();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ text, screen }: { text: string; screen: string | null }) =>
      unwrap(
        await api.POST("/api/logs/reports", {
          body: {
            text,
            screen,
            version: problems.info.version,
            platform: problems.info.platform,
            traces: [...problems.traces()],
          },
        }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["logs"] }),
  });
}
