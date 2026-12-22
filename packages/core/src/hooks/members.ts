import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { useMe } from "./households";
import { keys } from "./keys";

export type MemberPolicy = Schemas["MemberPolicy"];
export type MemberUsage = Schemas["MemberUsage"];
export type Preferences = Schemas["Preferences"];
export type Profile = Schemas["Profile"];

/** A member's policy (owner, or the member themself). */
export function useMemberPolicy(userId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.policy(hid, userId ?? ""),
    enabled: !!userId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/households/current/members/{user_id}/policy", {
          params: { path: { user_id: userId ?? "" } },
        }),
      ),
  });
}

/** Owner only: change what a member may use. `null` clears a limit. */
export function useUpdateMemberPolicy(userId: string) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["UpdatePolicy"]) =>
      unwrap(
        await api.PATCH("/api/households/current/members/{user_id}/policy", {
          params: { path: { user_id: userId } },
          body,
        }),
      ),
    onSuccess: (policy) => {
      qc.setQueryData(keys.policy(hid, userId), policy);
      void qc.invalidateQueries({ queryKey: keys.members(hid) });
      void qc.invalidateQueries({ queryKey: keys.usage(hid, userId) });
    },
  });
}

/** A member's storage and AI use this month (owner, or the member themself). */
export function useMemberUsage(userId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.usage(hid, userId ?? ""),
    enabled: !!userId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/households/current/members/{user_id}/usage", {
          params: { path: { user_id: userId ?? "" } },
        }),
      ),
  });
}

/** My storage and AI use this month. */
export function useMyUsage() {
  const userId = useMe().data?.user.id ?? null;
  return useMemberUsage(userId);
}

/** My preferences, from `/me`. */
export function usePreferences(): Preferences | undefined {
  return useMe().data?.preferences;
}

/** Merge preferences on the server (an empty string clears one). */
export function useUpdatePreferences() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Preferences) =>
      unwrap(await api.PATCH("/api/me/preferences", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.me }),
  });
}

export function useHouseholdQuotas() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.quotas(hid),
    queryFn: async () => unwrap(await api.GET("/api/households/current/quotas")),
  });
}

/** Owner only: default member quota and Family space quota (`null` = no limit). */
export function useSetHouseholdQuotas() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["HouseholdQuotas"]) =>
      unwrap(await api.PUT("/api/households/current/quotas", { body })),
    onSuccess: (q) => {
      qc.setQueryData(keys.quotas(hid), q);
      void qc.invalidateQueries({ queryKey: ["households", hid, "usage"] });
    },
  });
}

/** Share of a limit used, 0–1; `null` when there is no limit. */
export function usedShare(used: number, limit: number | null | undefined): number | null {
  if (limit == null) return null;
  if (limit <= 0) return 1;
  return Math.min(1, used / limit);
}
