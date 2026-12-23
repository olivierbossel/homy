import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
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

/** What stands out in the member's money, newest first. */
export function useMoneyAlerts() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  return useQuery({
    queryKey: key(hid, "alerts", today),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/alerts", { params: { query: { today } } })),
  });
}

/** Where each account is heading until the end of the month. */
export function useForecast() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  return useQuery({
    queryKey: key(hid, "forecast", today),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/forecast", { params: { query: { today } } })),
  });
}

/** A month in review (`YYYY-MM`; last month by default). */
export function useMonthReview(month?: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: key(hid, "review", month ?? "last"),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/review", { params: { query: { month } } })),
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
