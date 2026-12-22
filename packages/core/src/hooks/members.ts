import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { useMe } from "./households";
import { keys } from "./keys";

export type MemberPolicy = Schemas["MemberPolicy"];
export type MemberUsage = Schemas["MemberUsage"];
export type Preferences = Schemas["Preferences"];
export type Profile = Schemas["Profile"];
export type Approval = Schemas["Approval"];

/** A guest sees the Family calendar and lists only: no Inbox, no files. */
export function useIsGuest(): boolean {
  return useMe().data?.policy?.profile === "guest";
}

/** Uploads children asked to share with the Family; empty for members who supervise no one. */
export function useApprovals() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const me = useMe().data;
  return useQuery({
    queryKey: keys.approvals(hid),
    enabled: !!me && me.role !== "member",
    queryFn: async () => unwrap(await api.GET("/api/households/current/approvals")),
  });
}

/** Share a waiting upload with the Family (`approve`), or leave it in the child's space. */
export function useDecideApproval() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (arg: { kind: string; id: string; approve: boolean }) => {
      unwrap(
        await api.POST("/api/households/current/approvals/{kind}/{id}", {
          params: { path: { kind: arg.kind, id: arg.id } },
          body: { approve: arg.approve },
        }),
      );
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: keys.approvals(hid) });
      void qc.invalidateQueries({
        predicate: (q) => q.queryKey[0] === "documents" || q.queryKey[0] === "photos",
      });
    },
  });
}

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
