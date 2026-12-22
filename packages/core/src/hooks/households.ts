import { ApiError, type Schemas, unwrap } from "@homy/api-client";
import {
  keepPreviousData,
  type QueryClient,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useEffect } from "react";
import { useApi, useHomy, useSession } from "../provider";
import type { SessionStore } from "../session";
import { keys } from "./keys";

export function useMe() {
  const api = useApi();
  const signedIn = useSession((s) => !!s.token);
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...keys.me, hid],
    enabled: signedIn,
    // Switching households keeps the shell on screen while the new one loads.
    placeholderData: keepPreviousData,
    queryFn: async () => unwrap(await api.GET("/api/me")),
  });
}

/** The household the app currently acts on, from `useMe`. */
export function useCurrentHousehold(): Schemas["Household"] | undefined {
  const me = useMe().data;
  return me?.households.find((h) => h.id === me.current_household_id);
}

/**
 * Keeps the session's household in step with the server: adopts the one `/me` opened when none
 * is chosen, and drops a stored one the user is no longer in (left, removed or deleted).
 */
export function useHouseholdSync() {
  const { session, queryClient } = useHomy();
  const me = useMe();
  const hid = useSession((s) => s.householdId);
  const current = me.data?.current_household_id ?? null;
  const stale =
    !!hid &&
    me.error instanceof ApiError &&
    me.error.status === 403 &&
    me.error.message.includes("not a member");
  useEffect(() => {
    if (!hid && current && me.data && !me.isPlaceholderData) {
      queryClient.setQueryData([...keys.me, current], me.data);
      session.getState().setHousehold(current);
      queryClient.removeQueries({ queryKey: [...keys.me, null], exact: true });
    }
  }, [hid, current, me.data, me.isPlaceholderData, session, queryClient]);
  useEffect(() => {
    if (stale) resetHousehold(session, queryClient);
  }, [stale, session, queryClient]);
  return { stale };
}

/** Forget the chosen household: the server opens the one used last. */
function resetHousehold(session: SessionStore, qc: QueryClient) {
  session.getState().setHousehold(null);
  qc.removeQueries({ queryKey: [...keys.me, null], exact: true });
  void qc.invalidateQueries();
}

export function useSwitchHousehold() {
  const { api, session, queryClient } = useHomy();
  return (id: string) => {
    session.getState().setHousehold(id);
    void queryClient.invalidateQueries();
    // Opens by default next time; a failure only loses that.
    void api.POST("/api/households/{id}/use", { params: { path: { id } } });
  };
}

/** Every household I'm in, even when the current one refuses me. */
export function useMyHouseholds(enabled = true) {
  const api = useApi();
  return useQuery({
    queryKey: ["my-households"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/households")),
  });
}

export function useCreateHousehold() {
  const api = useApi();
  const switchTo = useSwitchHousehold();
  return useMutation({
    mutationFn: async (body: { name: string; currency?: string | null }) =>
      unwrap(await api.POST("/api/households", { body })),
    onSuccess: (h) => switchTo(h.id),
  });
}

/** Join a household with an invite code, then open it. */
export function useJoinHousehold() {
  const api = useApi();
  const switchTo = useSwitchHousehold();
  return useMutation({
    mutationFn: async (code: string) =>
      unwrap(await api.POST("/api/invites/accept", { body: { code: code.trim() } })),
    onSuccess: (h) => switchTo(h.id),
  });
}

/** Leave the current household; the app opens another one, if any. */
export function useLeaveHousehold() {
  const { api, session, queryClient } = useHomy();
  return useMutation({
    mutationFn: async () => {
      unwrap(await api.POST("/api/households/current/leave"));
    },
    onSuccess: () => resetHousehold(session, queryClient),
  });
}

/** Delete the current household. `name` repeats its name to confirm. */
export function useDeleteHousehold() {
  const { api, session, queryClient } = useHomy();
  return useMutation({
    mutationFn: async (name: string) => {
      unwrap(await api.DELETE("/api/households/current", { body: { name } }));
    },
    onSuccess: () => resetHousehold(session, queryClient),
  });
}

export function useMembers() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.members(hid),
    queryFn: async () => unwrap(await api.GET("/api/households/current/members")),
  });
}

export function useUpdateHousehold() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Schemas["UpdateHousehold"]) =>
      unwrap(await api.PATCH("/api/households/current", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.me }),
  });
}

export function useCreateInvite() {
  const api = useApi();
  return useMutation({
    mutationFn: async (body: Schemas["CreateInvite"]) =>
      unwrap(await api.POST("/api/households/current/invites", { body })),
  });
}

export function useRemoveMember() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (userId: string) => {
      unwrap(
        await api.DELETE("/api/households/current/members/{user_id}", {
          params: { path: { user_id: userId } },
        }),
      );
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["households"] }),
  });
}
