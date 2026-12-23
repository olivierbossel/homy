import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { type SpaceFilter, useViewSpace } from "../spaces";
import { useAppEnabled } from "./index";

export type MoneyAlert = Schemas["Alert"];
export type Forecast = Schemas["Forecast"];
export type AccountForecast = Schemas["AccountForecast"];
export type ForecastEvent = Schemas["ForecastEvent"];
export type MonthReview = Schemas["MonthReview"];
export type MoneySettings = Schemas["MoneySettings"];

// Under "accounts": every change to accounts, transactions, the budget or recurring charges
// refreshes them.
const key = (hid: string | null, ...rest: unknown[]) => ["accounts", hid, "insights", ...rest];

/** One space of a merged view, or none for every space the member sees. */
const only = (filter: SpaceFilter) => (filter === "all" ? undefined : filter);

/** What stands out in the member's money, newest first (in every space, or one). */
export function useMoneyAlerts(filter: SpaceFilter = "all") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  const space = only(filter);
  return useQuery({
    queryKey: key(hid, "alerts", today, filter),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/alerts", { params: { query: { today, space } } })),
  });
}

/** Where each account is heading until the end of the month (every space, or one). */
export function useForecast(filter: SpaceFilter = "all") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  const space = only(filter);
  return useQuery({
    queryKey: key(hid, "forecast", today, filter),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/forecast", { params: { query: { today, space } } })),
  });
}

/** A month in review (`YYYY-MM`; last month by default) of the space the member is viewing. */
export function useMonthReview(month?: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const [space] = useViewSpace();
  return useQuery({
    queryKey: key(hid, "review", month ?? "last", space),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/review", { params: { query: { month, space } } })),
  });
}

export function useDismissAlert() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (k: string) =>
      unwrap(await api.POST("/api/money/alerts/dismiss", { body: { key: k } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: key(hid, "alerts") }),
  });
}

/** The member's Money settings: alerts, and what goes to their chats. */
export function useMoneySettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["money-settings", hid],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/money/settings")),
  });
}

export function useSetMoneySettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: MoneySettings) =>
      unwrap(await api.PUT("/api/money/settings", { body })),
    onSuccess: (data) => {
      qc.setQueryData(["money-settings", hid], data);
      void qc.invalidateQueries({ queryKey: key(hid, "alerts") });
    },
  });
}
