import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { keys } from "./keys";

export type AiProviderKind = Schemas["ProviderKind"];

export function useAiSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.ai(hid),
    queryFn: async () => unwrap(await api.GET("/api/ai/settings")),
  });
}

/** Replace the AI settings. Leave `api_key` undefined to keep the stored key, `""` to clear it. */
export function useUpdateAiSettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["UpdateAiSettings"]) =>
      unwrap(await api.PUT("/api/ai/settings", { body })),
    onSuccess: (data) => qc.setQueryData(keys.ai(hid), data),
  });
}

export function useTestAi() {
  const api = useApi();
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/ai/test")),
  });
}
