import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useHomy, useSession } from "../provider";
import type { LoginForm, RegisterForm } from "../schemas";
import { keys } from "./keys";

/** Probe a server URL: resolves with its health payload or throws. */
export function useServerHealth(url: string | null) {
  return useQuery({
    queryKey: keys.health(url),
    enabled: !!url,
    retry: false,
    queryFn: async (): Promise<Schemas["Health"]> => {
      const res = await fetch(`${url}/api/health`);
      if (!res.ok) throw new Error(`Server answered ${res.status}`);
      return res.json();
    },
  });
}

export function useLogin() {
  const api = useApi();
  const { session, queryClient } = useHomy();
  return useMutation({
    mutationFn: async (input: LoginForm) =>
      unwrap(await api.POST("/api/auth/login", { body: input })),
    onSuccess: (data) => {
      queryClient.clear();
      session.getState().signIn(data.token);
    },
  });
}

export function useRegister() {
  const api = useApi();
  const { session, queryClient } = useHomy();
  return useMutation({
    mutationFn: async (input: RegisterForm) =>
      unwrap(
        await api.POST("/api/auth/register", {
          body: {
            ...input,
            household_name: input.household_name || null,
            invite_code: input.invite_code || null,
          },
        }),
      ),
    onSuccess: (data) => {
      queryClient.clear();
      session.getState().signIn(data.token);
    },
  });
}

export function useLogout() {
  const api = useApi();
  const { session, queryClient } = useHomy();
  return useMutation({
    mutationFn: async () => {
      await api.POST("/api/auth/logout");
    },
    onSettled: () => {
      session.getState().signOut();
      queryClient.clear();
    },
  });
}

export function useIsSignedIn(): boolean {
  return useSession((s) => !!s.token);
}

export function useApiTokens() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.tokens(hid),
    queryFn: async () => unwrap(await api.GET("/api/tokens")),
  });
}

export function useCreateApiToken() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: { name: string; can_logs: boolean }) =>
      unwrap(await api.POST("/api/tokens", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["tokens"] }),
  });
}

export function useRevokeApiToken() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/tokens/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["tokens"] }),
  });
}
