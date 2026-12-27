import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type AuthorizeRequest = Schemas["AuthorizeRequest"] & { state?: string; resource?: string };
export type AgentRequest = Schemas["AgentRequest"];
export type ConnectedAgent = Schemas["ConnectedAgent"];

/** What an agent put in the address of the approval page, or null when something is missing. */
export function authorizeRequest(search: string): AuthorizeRequest | null {
  const p = new URLSearchParams(search);
  const need = (k: string) => p.get(k) ?? "";
  const r = {
    client_id: need("client_id"),
    redirect_uri: need("redirect_uri"),
    response_type: need("response_type"),
    code_challenge: need("code_challenge"),
    code_challenge_method: need("code_challenge_method"),
    state: p.get("state") ?? undefined,
    resource: p.get("resource") ?? undefined,
  };
  return r.client_id && r.redirect_uri ? r : null;
}

/** Who asks to connect, in the current household. */
export function useAgentRequest(request: AuthorizeRequest | null) {
  const api = useApi();
  const signedIn = useSession((s) => !!s.token);
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["agent-request", hid, request],
    enabled: signedIn && !!request,
    retry: false,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/agents/request", {
          params: { query: request as AuthorizeRequest },
        }),
      ),
  });
}

export function useAllowAgent() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Schemas["Allow"]) => unwrap(await api.POST("/api/agents", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["agents"] }),
  });
}

export function useAgents() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["agents", hid],
    queryFn: async () => unwrap(await api.GET("/api/agents")),
  });
}

export function useDisconnectAgent() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/agents/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["agents"] }),
  });
}
