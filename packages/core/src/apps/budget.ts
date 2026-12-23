import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { useViewSpace } from "../spaces";
import { useAppEnabled } from "./index";

export type BudgetMonth = Schemas["BudgetMonth"];
export type BudgetLine = Schemas["BudgetLine"];
export type MonthTotals = Schemas["MonthTotals"];

/** `YYYY-MM` of a date (local). */
export function monthKey(d: Date = new Date()): string {
  return isoDay(d).slice(0, 7);
}

/** Shift a `YYYY-MM` key by `n` months. */
export function shiftMonth(key: string, n: number): string {
  const [y, m] = key.split("-").map(Number);
  return monthKey(new Date(y ?? 2000, (m ?? 1) - 1 + n, 1));
}

/** The budget of the space the member is viewing ([`useViewSpace`]). */
export function useBudget(month: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const [space] = useViewSpace();
  const today = isoDay();
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["budget", hid, space, "month", month, today],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/budget", { params: { query: { month, today, space } } })),
    placeholderData: keepPreviousData,
  });
}

export function useBudgetHistory(month: string, months = 6) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const [space] = useViewSpace();
  return useQuery({
    queryKey: ["budget", hid, space, "history", month, months],
    queryFn: async () =>
      unwrap(await api.GET("/api/budget/history", { params: { query: { month, months, space } } })),
    placeholderData: keepPreviousData,
  });
}

export function useBudgetSuggestions(month: string) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const [space] = useViewSpace();
  return useQuery({
    queryKey: ["budget", hid, space, "suggestions", month],
    queryFn: async () =>
      unwrap(await api.GET("/api/budget/suggestions", { params: { query: { month, space } } })),
  });
}

/** A change to the budget of the space the member is viewing. */
function useBudgetMutation<T, R>(
  fn: (api: ReturnType<typeof useApi>, arg: T, space: string) => Promise<R>,
) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const [space] = useViewSpace();
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg, space),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["budget", hid] }),
  });
}

/** Set (amount) or remove (null) a category's monthly budget. */
export function useSetBudget() {
  return useBudgetMutation(
    async (api, { categoryId, amount }: { categoryId: string; amount: number | null }, space) => {
      const params = { path: { category_id: categoryId }, query: { space } };
      return amount === null
        ? unwrap(await api.DELETE("/api/budget/{category_id}", { params }))
        : unwrap(
            await api.PUT("/api/budget/{category_id}", { params, body: { amount_minor: amount } }),
          );
    },
  );
}

export type BudgetItem = Schemas["BudgetItem"];
export type NewBudgetItem = Schemas["NewBudgetItem"];
export type UpdateBudgetItem = Schemas["UpdateBudgetItem"];

/** Set the monthly amount and, optionally, whether what is left carries over. */
export function useSetBudgetPlan() {
  return useBudgetMutation(
    async (
      api,
      { categoryId, amount, rollover }: { categoryId: string; amount: number; rollover?: boolean },
      space,
    ) =>
      unwrap(
        await api.PUT("/api/budget/{category_id}", {
          params: { path: { category_id: categoryId }, query: { space } },
          body: { amount_minor: amount, rollover },
        }),
      ),
  );
}

/** Set (amount) or clear (null) the amount of one month only. */
export function useSetBudgetMonth() {
  return useBudgetMutation(
    async (
      api,
      { categoryId, month, amount }: { categoryId: string; month: string; amount: number | null },
      space,
    ) => {
      const params = { path: { category_id: categoryId, month }, query: { space } };
      return amount === null
        ? unwrap(await api.DELETE("/api/budget/{category_id}/months/{month}", { params }))
        : unwrap(
            await api.PUT("/api/budget/{category_id}/months/{month}", {
              params,
              body: { amount_minor: amount },
            }),
          );
    },
  );
}

/** Planned costs: one-offs and yearly costs, due in a month or spread up to it. */
export function useBudgetItems() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const [space] = useViewSpace();
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["budget", hid, space, "items"],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/budget/items", { params: { query: { space } } })),
  });
}

export function useAddBudgetItem() {
  return useBudgetMutation(async (api, body: NewBudgetItem, space) =>
    unwrap(await api.POST("/api/budget/items", { params: { query: { space } }, body })),
  );
}

export function useUpdateBudgetItem() {
  return useBudgetMutation(async (api, { id, ...body }: UpdateBudgetItem & { id: string }) =>
    unwrap(await api.PATCH("/api/budget/items/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteBudgetItem() {
  return useBudgetMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/budget/items/{id}", { params: { path: { id } } })),
  );
}
