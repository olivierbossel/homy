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
export type ModelScore = Schemas["ModelScore"];
export type ModelTask = Schemas["ModelTask"];

/** The AI settings by what they are about, in the order Settings shows them. */
export const AI_CATEGORIES: { id: "photos" | "documents" | "assistant"; uses: AiCapability[] }[] = [
  { id: "photos", uses: ["photo_vision", "faces", "photo_captions", "photo_quality"] },
  {
    id: "documents",
    uses: ["document_text", "document_reading", "embeddings", "sorting", "translation"],
  },
  { id: "assistant", uses: ["chat", "voice"] },
];
/** What a language model does. */
export const LANGUAGE_USES: AiCapability[] = [
  "chat",
  "document_reading",
  "sorting",
  "translation",
  "photo_captions",
];
export const AI_CAPABILITIES: AiCapability[] = AI_CATEGORIES.flatMap((c) => c.uses);

/** How soon to ask for the models again: `busy` ms while one downloads, then until the server has
 * timed a language model that just arrived. */
export function modelsRefresh(
  models: Pick<Schemas["LocalChoice"], "status" | "language">[] | undefined,
  busy: number,
): number | false {
  if (models?.some((m) => m.status === "downloading")) return busy;
  const untimed = models?.some(
    (m) => m.status === "ready" && m.language && m.language.read_ms == null,
  );
  return untimed ? 5000 : false;
}

/** The household's providers, what each capability uses, and the models on this server. */
export function useAiSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.ai(hid),
    queryFn: async () => unwrap(await api.GET("/api/ai/settings")),
    refetchInterval: (q) => modelsRefresh(q.state.data?.local_models, 2000),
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
      void qc.invalidateQueries({ queryKey: [...keys.ai(hid), "voice"] });
      // A photo capability's new choice starts analysing the library, and changes what photos say.
      void qc.invalidateQueries({ queryKey: ["photos", hid] });
      void qc.invalidateQueries({ queryKey: ["documents", hid, "translations"] });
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
    refetchInterval: (q) => modelsRefresh(q.state.data?.models, 1000),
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
    photo_vision: "image_search",
    faces: "faces",
    photo_quality: "image_search",
    document_text: "ocr",
    embeddings: "embeddings",
    voice: "voice",
    chat: "language",
    document_reading: "language",
    sorting: "language",
    translation: "language",
    photo_captions: "language",
  };
  const n = need[capability];
  return n !== undefined && capabilities.includes(n);
}

/** The model that listens at a service: never the one that answers. Others can't listen. */
const VOICE_MODELS: Partial<Record<AiProviderKind, string>> = {
  openai: "gpt-transcribe",
  compatible: "whisper-1",
};

/** Whether a provider can serve a capability (embeddings need an embedding model; not Claude). */
export function providerServes(p: Schemas["AiProviderInfo"], capability: AiCapability): boolean {
  if (capability === "embeddings") {
    return (
      p.kind === "openai" || p.kind === "ollama" || (p.kind === "compatible" && !!p.embed_model)
    );
  }
  if (capability === "voice") return p.kind in VOICE_MODELS;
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

/** Where a capability's work is done. `local` is this server, or a provider at home. */
export type AiPlace = "simple" | "local" | "online" | "off";

/** One thing a capability can use at home or online. */
export type AiOption = {
  /** Identifies it among the options. */
  key: string;
  choice: Omit<Schemas["CapabilityInput"], "source"> & { source: AiSource };
  recommended: boolean;
  /** A model of this server's catalog. */
  model?: Schemas["LocalChoice"];
  /** Who runs it, and with which model. */
  service?: { kind: AiProviderKind; name: string | null; model: string };
};

export type AiChoices = {
  /** The places it can be done at, even when nothing is set up there yet. */
  places: AiPlace[];
  place: AiPlace;
  /** The option in use, when `place` is `local` or `online`. */
  current: string | null;
  local: AiOption[];
  online: AiOption[];
};

/** What a provider would be used with for a capability: the recommended model where there is one. */
export function providerChoice(
  p: { id: string; kind: AiProviderKind },
  state: Pick<Schemas["CapabilityState"], "recommended">,
): AiOption["choice"] {
  const r = state.recommended;
  return {
    source: "provider",
    provider_id: p.id,
    provider_model: r?.kind === p.kind ? (r.model ?? null) : null,
  };
}

/** The model a service uses for a capability when none is chosen for it. */
function usualModel(
  kind: AiProviderKind,
  p: { model: string; embed_model?: string | null },
  capability: AiCapability,
): string {
  const special =
    capability === "embeddings"
      ? p.embed_model
      : capability === "voice"
        ? VOICE_MODELS[kind]
        : null;
  return special ?? p.model;
}

/** What a capability can use, by place, the recommended option first. */
export function aiChoices(data: AiSettings, state: Schemas["CapabilityState"]): AiChoices {
  const { capability, sources, recommended } = state;
  const local: AiOption[] = [];
  const online: AiOption[] = [];
  const optionKey = (c: AiOption["choice"]) =>
    [c.source, c.provider_id ?? c.model_id, c.provider_model].filter(Boolean).join(":");
  const add = (list: AiOption[], o: Omit<AiOption, "key">) => {
    const key = optionKey(o.choice);
    if (!list.some((x) => x.key === key)) list.push({ ...o, key });
  };

  if (sources.includes("local"))
    for (const model of data.local_models)
      if (modelServes(model.capabilities, capability))
        add(local, {
          choice: { source: "local", model_id: model.id },
          recommended: model.id === state.default_model || model.language?.fit === "recommended",
          model,
        });

  const sd = data.server_default;
  const serverList = isLocalProvider({ kind: sd.provider }) ? local : online;
  if (state.server_ready) {
    const model = usualModel(sd.provider, sd, capability);
    add(serverList, {
      choice: { source: "default" },
      recommended: false,
      service: { kind: sd.provider, name: null, model },
    });
  }

  if (sources.includes("provider"))
    for (const p of data.providers) {
      if (!providerServes(p, capability)) continue;
      const list = isLocalProvider(p) ? local : online;
      const own = usualModel(p.kind, p, capability);
      const best = recommended?.kind === p.kind;
      const option = (model: string | null, good: boolean) =>
        add(list, {
          choice: { source: "provider", provider_id: p.id, provider_model: model },
          recommended: good,
          service: { kind: p.kind, name: p.name, model: model ?? own },
        });
      if (best && recommended.model) option(recommended.model, true);
      if (!best || !recommended.model || recommended.model !== own)
        option(null, best && !recommended.model);
      if (state.provider_id === p.id) option(state.provider_model ?? null, false);
    }

  // What this server can't run comes last.
  const rank = (o: AiOption) => (o.recommended ? 0 : o.model?.language?.fit === "too_big" ? 2 : 1);
  for (const list of [local, online]) list.sort((a, b) => rank(a) - rank(b));

  const current = optionKey({
    source: state.source,
    provider_id: state.provider_id,
    provider_model: state.provider_model,
    model_id: state.model_id,
  });
  const place: AiPlace =
    state.source === "simple" || state.source === "off"
      ? state.source
      : local.some((o) => o.key === current)
        ? "local"
        : "online";
  const places: AiPlace[] = [];
  if (sources.includes("simple")) places.push("simple");
  if (sources.includes("local") || sources.includes("provider")) places.push("local");
  if (sources.includes("provider")) places.push("online");
  if (sources.includes("off")) places.push("off");
  return {
    places,
    place,
    current: place === "local" || place === "online" ? current : null,
    local,
    online,
  };
}

/** Whether an option can be chosen: a model that isn't on the server takes an installation admin,
 * and one it has no memory for can't be chosen at all. */
export const modelUsable = (o: AiOption, current: string | null, isAdmin: boolean): boolean =>
  !o.model ||
  o.key === current ||
  ["ready", "downloading"].includes(o.model.status) ||
  (isAdmin && o.model.language?.fit !== "too_big");

/** How long this server takes to read a bill with a language model, in seconds, once measured. */
export const readingSeconds = (l: Schemas["LanguageModel"]): number | null =>
  l.read_ms == null ? null : Math.max(1, Math.round(l.read_ms / 1000));

/** A lighter model to suggest when this one makes people wait. */
export function lighterModel(data: AiSettings, id: string): Schemas["LocalChoice"] | null {
  const now = data.local_models.find((m) => m.id === id);
  if (!now?.language || (readingSeconds(now.language) ?? 0) < 40) return null;
  const { memory } = now.language;
  const lighter = data.local_models.filter(
    (m) => m.language && m.language.fit !== "too_big" && m.language.memory < memory,
  );
  lighter.sort((a, b) => (b.language?.memory ?? 0) - (a.language?.memory ?? 0));
  return lighter[0] ?? null;
}

/** Whether to suggest a provider just added for a capability: the recommended service for it, or
 * one at home for what takes a language model. */
export function suggestsProvider(
  p: Schemas["AiProviderInfo"],
  state: Schemas["CapabilityState"],
): boolean {
  if (state.recommended?.kind === p.kind) return true;
  return (
    isLocalProvider(p) &&
    ["document_reading", "sorting", "translation", "chat"].includes(state.capability)
  );
}

export type ModelRating = "excellent" | "good" | "fair" | "weak";

/** A score in words. The steps are wide: the tests are small, and a point or two means nothing. */
export function modelRating({ right, of }: Pick<ModelScore, "right" | "of">): ModelRating {
  const share = right / of;
  if (share >= 0.9) return "excellent";
  if (share >= 0.75) return "good";
  return share >= 0.6 ? "fair" : "weak";
}

/** What Homy's tests measured for each use. The others were never scored. */
const TASKS: Partial<Record<AiCapability, ModelTask[]>> = {
  photo_vision: ["tags", "animals_right", "animals_found", "not_documents"],
  faces: ["same_person", "people_apart"],
  document_reading: ["reading"],
  sorting: ["sorting"],
  translation: ["translation"],
  chat: ["assistant"],
};

/** A model's scores, those for `capability` first, and whether it has any for it. */
export function scoresFor(
  model: Pick<LocalModel, "tests">,
  capability?: AiCapability,
): { scores: ModelScore[]; scored: boolean } {
  const wanted = (capability && TASKS[capability]) ?? [];
  const all = model.tests?.scores ?? [];
  const first = all.filter((s) => wanted.includes(s.task));
  return {
    scores: [...first, ...all.filter((s) => !wanted.includes(s.task))],
    scored: first.length > 0,
  };
}

export type ModelGroupId = "photos" | "faces" | "ocr" | "embeddings" | "voice" | "language";
export type ModelGroup<M> = {
  id: ModelGroupId;
  models: M[];
  /** `ready`: a model is here. `missing`: Homy's default isn't. `optional`: nothing here, and
   * nothing comes unless someone asks. */
  state: "ready" | "downloading" | "missing" | "optional";
};

const GROUPS: [ModelGroupId, Schemas["ModelCapability"][]][] = [
  ["photos", ["image_search", "tags", "documents"]],
  ["faces", ["faces"]],
  ["ocr", ["ocr"]],
  ["embeddings", ["embeddings"]],
  ["voice", ["voice"]],
  ["language", ["language"]],
];

/** The models by what they are for, each in one group. In a group, what suits best comes first. */
export function modelGroups<
  M extends Pick<LocalModel, "capabilities" | "default_for" | "status" | "language">,
>(models: M[]): ModelGroup<M>[] {
  const rank = (m: M) =>
    m.default_for.length || m.language?.fit === "recommended"
      ? 0
      : m.language?.fit === "too_big"
        ? 2
        : 1;
  const home = (m: M) => GROUPS.find(([, caps]) => caps.some((c) => m.capabilities.includes(c)));
  return GROUPS.flatMap(([id]) => {
    const inIt = models.filter((m) => home(m)?.[0] === id).sort((a, b) => rank(a) - rank(b));
    if (!inIt.length) return [];
    const some = (status: LocalModel["status"]) => inIt.some((m) => m.status === status);
    const state = some("ready")
      ? "ready"
      : some("downloading")
        ? "downloading"
        : inIt.some((m) => m.default_for.length)
          ? "missing"
          : "optional";
    return [{ id, models: inIt, state }];
  });
}

/** What to tell about language models on this server. */
export type ServerAdvice<M> =
  | { kind: "unsupported"; why: string }
  /** `needs`: the memory a server takes for the lightest one. */
  | { kind: "too_small"; needs: number }
  | { kind: "download" | "downloading"; model: M }
  /** `better`: the one recommended here, when another is on the server. */
  | { kind: "ready"; model: M; better: M | null };

/** The language model to get, or why there is none. `null`: the catalog has none. */
export function serverAdvice<M extends Pick<LocalModel, "status" | "language">>(
  models: M[],
  hardware: Pick<Schemas["Hardware"], "unsupported">,
): ServerAdvice<M> | null {
  const language = models.filter((m) => m.language);
  if (!language.length) return null;
  if (hardware.unsupported) return { kind: "unsupported", why: hardware.unsupported };
  const best = language.find((m) => m.language?.fit === "recommended");
  if (!best)
    return {
      kind: "too_small",
      needs: Math.min(...language.map((m) => m.language?.needs ?? Number.POSITIVE_INFINITY)),
    };
  if (best.status === "ready") return { kind: "ready", model: best, better: null };
  if (best.status === "downloading") return { kind: "downloading", model: best };
  const here = language.find((m) => m.status === "ready");
  return here ? { kind: "ready", model: here, better: best } : { kind: "download", model: best };
}
