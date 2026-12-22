import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useHomy, useSession } from "../provider";
import { keys } from "./keys";

export function useMe() {
  const api = useApi();
  const signedIn = useSession((s) => !!s.token);
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...keys.me, hid],
    enabled: signedIn,
    queryFn: async () => unwrap(await api.GET("/api/me")),
  });
}

/** The household the app currently acts on, from `useMe`. */
export function useCurrentHousehold(): Schemas["Household"] | undefined {
  const me = useMe().data;
  return me?.households.find((h) => h.id === me.current_household_id);
}

export function useSwitchHousehold() {
  const { session, queryClient } = useHomy();
  return (id: string) => {
    session.getState().setHousehold(id);
    void queryClient.invalidateQueries();
  };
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
    mutationFn: async (role: Schemas["Role"]) =>
      unwrap(await api.POST("/api/households/current/invites", { body: { role } })),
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
