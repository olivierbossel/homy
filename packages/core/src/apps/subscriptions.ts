import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Subscription = Schemas["Subscription"];
export type SubscriptionSuggestion = Schemas["SubscriptionSuggestion"];
export type SubscriptionStatus = "current" | "active" | "paused" | "cancelled" | "all";
export const subscriptionIntervals = ["week", "month", "quarter", "year"] as const;
export type SubscriptionInterval = (typeof subscriptionIntervals)[number];

const subKeys = {
  all: (hid: string | null) => ["subscriptions", hid] as const,
};

export function useSubscriptions(status: SubscriptionStatus = "current", enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  return useQuery({
    queryKey: [...subKeys.all(hid), "list", status, today],
    enabled,
    queryFn: async () =>
      unwrap(await api.GET("/api/subscriptions", { params: { query: { status, today } } })),
    placeholderData: keepPreviousData,
  });
}

/** One subscription, e.g. to open it from a link. */
export function useSubscription(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...subKeys.all(hid), "one", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/subscriptions/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

/** Monthly/yearly totals, renewals and cancel-by deadlines in the next 30 days. */
export function useSubscriptionSummary() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: [...subKeys.all(hid), "summary", today],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/subscriptions/summary", { params: { query: { today } } })),
  });
}

/** Recurring payees found in bills that aren't tracked yet. */
export function useSubscriptionSuggestions() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  return useQuery({
    queryKey: [...subKeys.all(hid), "suggestions", today],
    queryFn: async () =>
      unwrap(await api.GET("/api/subscriptions/suggestions", { params: { query: { today } } })),
  });
}

function useSubMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: subKeys.all(hid) });
      qc.invalidateQueries({ queryKey: ["inbox", hid] });
      qc.invalidateQueries({ queryKey: ["calendar", hid] });
    },
  });
}

/** Don't suggest this payee to me again. */
export function useIgnoreSubscription() {
  return useSubMutation(async (api, body: Schemas["IgnoreSuggestion"]) =>
    unwrap(await api.POST("/api/subscriptions/suggestions/ignore", { body })),
  );
}

export function useCreateSubscription() {
  return useSubMutation(async (api, body: Schemas["NewSubscription"]) =>
    unwrap(await api.POST("/api/subscriptions", { params: { query: { today: isoDay() } }, body })),
  );
}

export function useUpdateSubscription() {
  return useSubMutation(
    async (api, { id, ...body }: Schemas["UpdateSubscription"] & { id: string }) =>
      unwrap(
        await api.PATCH("/api/subscriptions/{id}", {
          params: { path: { id }, query: { today: isoDay() } },
          body,
        }),
      ),
  );
}

export function useDeleteSubscription() {
  return useSubMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/subscriptions/{id}", { params: { path: { id } } })),
  );
}
