import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { keys } from "./keys";

export type AiProviderKind = Schemas["ProviderKind"];
export type AiCapability = Schemas["Capability"];
export type AiSource = Schemas["Source"];
export type AiSettings = Schemas["AiSettings"];
export type AiProviderInput = Schemas["AiProviderInput"];
export type LocalModel = Schemas["LocalModel"];

/** Capabilities in the order Settings shows them. */
export const AI_CAPABILITIES: AiCapability[] = [
  "chat",
  "embeddings",
  "document_text",
  "photo_search",
  "photo_tags",
  "photo_captions",
  "photo_documents",
  "faces",
];

/** The household's providers, what each capability uses, and the models on this server. */
export function useAiSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.ai(hid),
    queryFn: async () => unwrap(await api.GET("/api/ai/settings")),
    refetchInterval: (q) =>
      q.state.data?.local_models.some((m) => m.status === "downloading") ? 2000 : false,
  });
}

function useInvalidateAi() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => qc.invalidateQueries({ queryKey: keys.ai(hid) });
}

/** Register a provider (`id` absent) or replace one. Leave `api_key` undefined to keep it. */
export function useSaveAiProvider() {
  const api = useApi();
  const invalidate = useInvalidateAi();
  return useMutation({
    mutationFn: async ({ id, ...body }: AiProviderInput & { id?: string }) =>
      id
        ? unwrap(await api.PUT("/api/ai/providers/{id}", { params: { path: { id } }, body }))
        : unwrap(await api.POST("/api/ai/providers", { body })),
    onSuccess: () => invalidate(),
  });
}

export function useDeleteAiProvider() {
  const api = useApi();
  const invalidate = useInvalidateAi();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/ai/providers/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => invalidate(),
  });
}

export function useTestAiProvider() {
  const api = useApi();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/ai/providers/{id}/test", { params: { path: { id } } })),
  });
}

/** Choose what a capability uses. */
export function useSetAiCapability() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({
      capability,
      ...body
    }: Schemas["CapabilityInput"] & { capability: AiCapability }) =>
      unwrap(
        await api.PUT("/api/ai/capabilities/{capability}", {
          params: { path: { capability } },
          body,
        }),
      ),
    onSuccess: (data) => {
      qc.setQueryData(keys.ai(hid), data);
      // A photo capability's new choice starts analysing the library, and changes what photos say.
      void qc.invalidateQueries({ queryKey: ["photos", hid] });
      // Choosing a model that isn't on the server starts its download.
      void qc.invalidateQueries({ queryKey: keys.instance("models") });
    },
  });
}

export function useTestAiCapability() {
  const api = useApi();
  return useMutation({
    mutationFn: async (capability: AiCapability) =>
      unwrap(
        await api.POST("/api/ai/capabilities/{capability}/test", {
          params: { path: { capability } },
        }),
      ),
  });
}

/** How far a model's download is, in whole percent. */
export const modelProgress = (m: { bytes_done: number; size: number }) =>
  Math.min(100, Math.floor((m.bytes_done / Math.max(1, m.size)) * 100));

/** Models this server can download (installation admins). Polls while one downloads. */
export function useLocalModels() {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("models"),
    queryFn: async () => unwrap(await api.GET("/api/instance/models")),
    refetchInterval: (q) =>
      q.state.data?.models.some((m) => m.status === "downloading") ? 1000 : false,
  });
}

function useInvalidateModels() {
  const qc = useQueryClient();
  return () => {
    void qc.invalidateQueries({ queryKey: keys.instance("models") });
    void qc.invalidateQueries({ queryKey: ["ai"] });
  };
}

export function useDownloadModel() {
  const api = useApi();
  const invalidate = useInvalidateModels();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.PUT("/api/instance/models/{id}", { params: { path: { id } } })),
    onSuccess: () => invalidate(),
  });
}

export function useDeleteModel() {
  const api = useApi();
  const invalidate = useInvalidateModels();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/instance/models/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => invalidate(),
  });
}

export function useTestModel() {
  const api = useApi();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/instance/models/{id}/test", { params: { path: { id } } })),
  });
}

/** Whether a local model can serve a capability. */
export function modelServes(
  capabilities: Schemas["ModelCapability"][],
  capability: AiCapability,
): boolean {
  const need: Partial<Record<AiCapability, Schemas["ModelCapability"]>> = {
    photo_search: "image_search",
    photo_tags: "tags",
    photo_documents: "documents",
    faces: "faces",
    document_text: "ocr",
  };
  const n = need[capability];
  return n !== undefined && capabilities.includes(n);
}

/** Whether a provider can serve a capability (embeddings need an embedding model; not Claude). */
export function providerServes(p: Schemas["AiProviderInfo"], capability: AiCapability): boolean {
  if (capability === "embeddings") {
    return (
      p.kind === "openai" || p.kind === "ollama" || (p.kind === "compatible" && !!p.embed_model)
    );
  }
  return true;
}

/** Whether a provider's models run on the household's own hardware, not at an online service. */
export function isLocalProvider(p: { kind: AiProviderKind; base_url?: string | null }): boolean {
  if (p.kind !== "ollama" && p.kind !== "compatible") return false;
  if (!p.base_url) return p.kind === "ollama";
  try {
    const host = new URL(p.base_url).hostname.replace(/^\[|\]$/g, "");
    return (
      host === "::1" ||
      !(host.includes(".") || host.includes(":")) ||
      /\.(local|lan|home|internal)$/.test(host) ||
      /^(127|10|192\.168|172\.(1[6-9]|2\d|3[01]))\./.test(host)
    );
  } catch {
    return false;
  }
}
