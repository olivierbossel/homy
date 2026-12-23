import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { useViewSpace } from "../spaces";
import { useAppEnabled } from "./index";

export type Goal = Schemas["Goal"];
export type NewGoal = Schemas["NewGoal"];
export type UpdateGoal = Schemas["UpdateGoal"];
export type SharedSummary = Schemas["SharedSummary"];
export type SharedExpense = Schemas["SharedExpense"];
export type NewSharedExpense = Schemas["NewSharedExpense"];
export type NewSettlement = Schemas["NewSettlement"];
export type MemberBalance = Schemas["MemberBalance"];
export type Settlement = Schemas["Settlement"];
export type NetWorth = Schemas["NetWorth"];
export type NetWorthSeries = Schemas["NetWorthSeries"];
export type TaxReport = Schemas["TaxReport"];
export type TaxGroup = Schemas["TaxGroup"];
export type TaxSettings = Schemas["TaxSettings"];
export type TaxCountry = Schemas["TaxCountry"];

// Under "accounts": balances and transactions move goals, net worth and the tax year.
const key = (hid: string | null, ...rest: unknown[]) => ["accounts", hid, "planning", ...rest];

/** The savings goals the member sees. */
export function useGoals() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  return useQuery({
    queryKey: key(hid, "goals", today),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/goals", { params: { query: { today } } })),
  });
}

function useInvalidate(...rest: unknown[]) {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => qc.invalidateQueries({ queryKey: key(hid, ...rest) });
}

export function useCreateGoal() {
  const api = useApi();
  const done = useInvalidate("goals");
  return useMutation({
    mutationFn: async (body: NewGoal) =>
      unwrap(await api.POST("/api/money/goals", { params: { query: { today: isoDay() } }, body })),
    onSuccess: done,
  });
}

export function useUpdateGoal() {
  const api = useApi();
  const done = useInvalidate("goals");
  return useMutation({
    mutationFn: async ({ id, ...body }: UpdateGoal & { id: string }) =>
      unwrap(
        await api.PATCH("/api/money/goals/{id}", {
          params: { path: { id }, query: { today: isoDay() } },
          body,
        }),
      ),
    onSuccess: done,
  });
}

export function useDeleteGoal() {
  const api = useApi();
  const done = useInvalidate("goals");
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/money/goals/{id}", { params: { path: { id } } })),
    onSuccess: done,
  });
}

/** Who owes whom, how to settle it, and the latest shared expenses. */
export function useSharedExpenses() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: key(hid, "shared"),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/money/shared")),
  });
}

export function useAddSharedExpense() {
  const api = useApi();
  const done = useInvalidate("shared");
  return useMutation({
    mutationFn: async (body: NewSharedExpense) =>
      unwrap(await api.POST("/api/money/shared", { params: { query: { today: isoDay() } }, body })),
    onSuccess: done,
  });
}

export function useSettleUp() {
  const api = useApi();
  const done = useInvalidate("shared");
  return useMutation({
    mutationFn: async (body: NewSettlement) =>
      unwrap(
        await api.POST("/api/money/shared/settle", {
          params: { query: { today: isoDay() } },
          body,
        }),
      ),
    onSuccess: done,
  });
}

export function useDeleteSharedExpense() {
  const api = useApi();
  const done = useInvalidate("shared");
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/money/shared/{id}", { params: { path: { id } } })),
    onSuccess: done,
  });
}

/** Net worth at the end of each of the last `months` months. */
/** Net worth of the space the member is viewing. */
export function useNetWorth(months = 12) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  const today = isoDay();
  const [space] = useViewSpace();
  return useQuery({
    queryKey: key(hid, "net-worth", months, today, space),
    enabled: on,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/money/net-worth", { params: { query: { months, today, space } } }),
      ),
  });
}

/** The countries the tax-year help knows. */
export function useTaxCountries() {
  const api = useApi();
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["tax-countries"],
    enabled: on,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => unwrap(await api.GET("/api/money/tax/countries")),
  });
}

export function useTaxSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["tax-settings", hid],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/money/tax/settings")),
  });
}

export function useSetTaxSettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: TaxSettings) =>
      unwrap(await api.PUT("/api/money/tax/settings", { body })),
    onSuccess: (data) => {
      qc.setQueryData(["tax-settings", hid], data);
      void qc.invalidateQueries({ queryKey: key(hid, "tax") });
    },
  });
}

/** The tax year's report; `lang` sets the notice's language. */
export function useTaxReport(year: number, lang: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: key(hid, "tax", year, lang),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/money/tax", { params: { query: { year, lang } } })),
  });
}

/** The tax year as a file to save: CSV or PDF, the notice included. */
export function useExportTaxReport() {
  const api = useApi();
  return useMutation({
    mutationFn: async (q: { year: number; lang: string; format: "csv" | "pdf" }) => {
      const r = await api.GET("/api/money/tax/export", {
        params: { query: q },
        parseAs: "blob",
      });
      if (r.error || !r.data) throw new Error("export failed");
      return r.data as unknown as Blob;
    },
  });
}
