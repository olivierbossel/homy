import {
  AI_CAPABILITIES,
  type AiCapability,
  type AiProviderKind,
  type AiSettings,
  formatBytes,
  isLocalProvider,
  modelProgress,
  modelServes,
  type PhotoSettings,
  providerServes,
  type Schemas,
  useAiSettings,
  useAnalyseLibrary,
  useAppEnabled,
  useDeleteAiProvider,
  useDeleteFaces,
  useMe,
  usePhotoAnalysis,
  usePhotoSettings,
  useSaveAiProvider,
  useSetAiCapability,
  useTestAiCapability,
  useTestAiProvider,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Loader2, Pencil, PlugZap, Plus, ShieldCheck, Trash2 } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

type Provider = Schemas["AiProviderInfo"];
type TestResult = Schemas["AiTestResult"];

function useTestToast() {
  const { t } = useTranslation();
  return (r: TestResult) =>
    r.ok
      ? toast.success(t("ai.testOk", { target: r.target, ms: r.latency_ms }))
      : toast.error(t("ai.testFailed", { target: r.target, error: r.error ?? "" }));
}

export function AiSettingsPanel() {
  const { t } = useTranslation();
  const me = useMe().data;
  const settings = useAiSettings();
  const canEdit = me?.role === "owner" || me?.role === "admin";
  const data = settings.data;
  const [adding, setAdding] = useState(false);

  if (!data) {
    return (
      <Section title={t("settings.ai")}>
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      </Section>
    );
  }
  return (
    <div className="grid gap-4">
      <Section title={t("ai.uses")} hint={t("ai.usesHint")}>
        <ul className="grid divide-y divide-border">
          {AI_CAPABILITIES.map((c) => (
            <CapabilityRow
              key={c}
              capability={c}
              data={data}
              canEdit={canEdit}
              isAdmin={!!me?.is_admin}
              onAddProvider={() => setAdding(true)}
            />
          ))}
        </ul>
        {!canEdit && <p className="mt-4 text-sm text-muted-foreground">{t("ai.adminOnly")}</p>}
      </Section>
      <PhotoAnalysis canEdit={canEdit} isOwner={me?.role === "owner"} />
      <Providers data={data} canEdit={canEdit} />
      {adding && <ProviderDialog provider={null} onClose={() => setAdding(false)} />}
    </div>
  );
}

/** How far photo analysis has come; analyse again, or delete all face data (owner). */
function PhotoAnalysis({ canEdit, isOwner }: { canEdit: boolean; isOwner: boolean }) {
  const { t, i18n } = useTranslation();
  const photosOn = useAppEnabled("photos");
  const status = usePhotoAnalysis().data;
  const analyse = useAnalyseLibrary();
  const deleteFaces = useDeleteFaces();
  const [confirm, setConfirm] = useState(false);
  if (!photosOn || !status) return null;
  const n = (x: number) => x.toLocaleString(i18n.language);
  const pct = status.total ? Math.round((status.analysed / status.total) * 100) : 100;
  return (
    <Section title={t("ai.analysisTitle")} hint={t("ai.analysisHint")}>
      {status.on.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("ai.analysisOff")}</p>
      ) : (
        <div className="grid gap-2">
          <p className="text-sm tabular-nums" role="status">
            {t("ai.analysisProgress", { done: n(status.analysed), total: n(status.total) })}
          </p>
          <div
            className="h-1.5 overflow-hidden rounded-full bg-secondary"
            role="progressbar"
            aria-label={t("ai.analysisTitle")}
            aria-valuenow={pct}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <div
              className="h-full rounded-full bg-primary transition-all"
              style={{ width: `${pct}%` }}
            />
          </div>
          {status.on.includes("faces") && (
            <p className="text-sm text-muted-foreground tabular-nums">
              {t("ai.facesCount", { count: status.faces })} ·{" "}
              {t("ai.peopleCount", { count: status.people })}
            </p>
          )}
        </div>
      )}
      {(canEdit || isOwner) && (
        <div className="mt-5 flex flex-wrap gap-2">
          {canEdit && status.on.length > 0 && (
            <Button
              variant="outline"
              className="rounded-full"
              disabled={analyse.isPending}
              onClick={() =>
                analyse.mutate(undefined, {
                  onSuccess: () => toast.success(t("ai.analyseQueued")),
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("ai.analyseAgain")}
            </Button>
          )}
          {isOwner && status.faces > 0 && (
            <Button
              variant="ghost"
              className="rounded-full text-destructive"
              onClick={() => setConfirm(true)}
            >
              <Trash2 />
              {t("ai.deleteFaces")}
            </Button>
          )}
        </div>
      )}
      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("ai.deleteFacesTitle")}</DialogTitle>
            <DialogDescription>{t("ai.deleteFacesHint")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
              {t("photos.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full px-6"
              disabled={deleteFaces.isPending}
              onClick={() =>
                deleteFaces.mutate(undefined, {
                  onSuccess: () => {
                    toast.success(t("ai.facesDeleted"));
                    setConfirm(false);
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("ai.deleteFaces")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Section>
  );
}

function StatusDot({ ready }: { ready: boolean }) {
  return (
    <span
      aria-hidden
      className={`size-1.5 shrink-0 rounded-full ${ready ? "bg-success" : "bg-muted-foreground"}`}
    />
  );
}

function kindLabel(t: (k: string) => string, k: AiProviderKind) {
  return t(`ai.kinds.${k}`);
}

/** Whether the household's Photos settings turn this analysis off, whatever the choice here. */
function photoSwitchOff(s: PhotoSettings, capability: AiCapability) {
  const switches: Partial<Record<AiCapability, boolean>> = {
    faces: s.people,
    photo_tags: s.tags,
    photo_captions: s.descriptions,
    photo_search: s.content_search,
    photo_documents: true,
  };
  const on = switches[capability];
  return on !== undefined && (!s.analysis || !on);
}

function CapabilityRow({
  capability,
  data,
  canEdit,
  isAdmin,
  onAddProvider,
}: {
  capability: AiCapability;
  data: AiSettings;
  canEdit: boolean;
  isAdmin: boolean;
  onAddProvider: () => void;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const set = useSetAiCapability();
  const test = useTestAiCapability();
  const showTest = useTestToast();
  const state = data.capabilities.find((c) => c.capability === capability);
  const photos = usePhotoSettings().data;
  if (!state) return null;
  const offInPhotos = photos && photoSwitchOff(photos, capability);

  const value =
    state.source === "provider"
      ? `provider:${state.provider_id}`
      : state.source === "local"
        ? `local:${state.model_id}`
        : state.source;
  const providers = state.sources.includes("provider")
    ? data.providers.filter((p) => providerServes(p, capability))
    : [];
  const models = state.sources.includes("local")
    ? data.local_models.filter((m) => modelServes(m.capabilities, capability))
    : [];
  const sd = data.server_default;
  // Document search uses the default's search model, which a chat-only service (Claude) lacks.
  const defaultModel = capability === "embeddings" ? sd.embed_model : sd.model;
  const serverDefault =
    sd.provider === "off"
      ? t("ai.off")
      : defaultModel
        ? `${kindLabel(t, sd.provider)} · ${defaultModel}`
        : t("ai.noSearchModel", { kind: kindLabel(t, sd.provider) });
  // The server's default is always there: only the photo uses can lack an AI to choose.
  const takesDefault = state.sources.includes("default");
  const takesLocal = state.sources.includes("local");
  const takesProvider = state.sources.includes("provider");
  const atHome = providers.filter(isLocalProvider);
  const online = providers.filter((p) => !isLocalProvider(p));
  const here = models.filter((m) => m.status === "ready" || m.status === "downloading");
  const needsAdmin = takesLocal && !isAdmin && models.length > 0 && here.length === 0;
  const model = models.find((m) => m.id === state.model_id);
  const waiting =
    state.source === "local" && model && model.status !== "ready"
      ? `${
          model.status === "downloading"
            ? t("ai.modelDownloading", { name: model.name, percent: modelProgress(model) })
            : t("ai.modelMissing", { name: model.name })
        } ${state.sources.includes("simple") ? t("ai.simpleMeanwhile") : ""}`
      : null;
  // With a local model doing the work, nothing is missing.
  const needsProvider =
    takesProvider && !takesDefault && providers.length === 0 && state.source !== "local";
  const chosen = providers.find((p) => p.id === state.provider_id);
  const sourceHint =
    state.source === "simple"
      ? t(`ai.simpleHints.${capability}`)
      : state.source === "provider" && !takesDefault && chosen && !isLocalProvider(chosen)
        ? t("ai.sentOnline", { name: chosen.name })
        : null;
  const providerItem = (p: Provider) => (
    <SelectItem key={p.id} value={`provider:${p.id}`}>
      {p.name} · {capability === "embeddings" ? (p.embed_model ?? p.model) : p.model}
    </SelectItem>
  );
  // A model that isn't here yet downloads when the installation admin picks it.
  const modelLabel = (m: (typeof models)[number]) => {
    if (m.status === "ready") return t("ai.onServer", { name: m.name });
    if (m.status === "downloading") return t("ai.onItsWay", { name: m.name });
    return t("ai.toDownload", { name: m.name, size: formatBytes(m.size, i18n.language) });
  };

  const choose = (v: string) => {
    const [source, ref] = v.split(/:(.*)/s) as [Schemas["Source"], string | undefined];
    set.mutate(
      {
        capability,
        source,
        provider_id: source === "provider" ? ref : null,
        model_id: source === "local" ? ref : null,
      },
      {
        onSuccess: () => toast.success(t("ai.saved")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };

  return (
    <li className="grid gap-3 py-4 first:pt-0 last:pb-0 sm:grid-cols-[1fr_minmax(0,18rem)] sm:items-center">
      <div className="min-w-0">
        <Label htmlFor={id} className="flex items-center gap-2 text-sm font-medium">
          {capability === "faces" && (
            <ShieldCheck className="size-4 text-muted-foreground" aria-hidden />
          )}
          {t(`ai.capabilities.${capability}`)}
        </Label>
        <p className="mt-1 text-sm text-muted-foreground">
          {t(`ai.capabilityHints.${capability}`)}
        </p>
        {offInPhotos && (
          <Link
            to="/household/$section"
            params={{ section: "photos" }}
            className="mt-1 inline-block text-sm text-primary underline-offset-4 hover:underline"
          >
            {t("photoSettings.offInPhotos")}
          </Link>
        )}
        {waiting && (
          <p className="mt-1 text-sm text-muted-foreground tabular-nums" role="status">
            {waiting}
          </p>
        )}
        {sourceHint && <p className="mt-1 text-sm text-muted-foreground">{sourceHint}</p>}
        {capability === "photo_documents" &&
          (state.source === "local" || state.source === "provider") && (
            <p className="mt-1 text-sm text-muted-foreground">{t("ai.aiDocuments")}</p>
          )}
        {needsAdmin && (
          <p className="mt-1 text-sm text-muted-foreground">
            {t("ai.noLocalModel")} {t("ai.noLocalModelMember")}
          </p>
        )}
        {canEdit && needsProvider && (
          <p className="mt-1 text-sm">
            <button
              type="button"
              className="text-primary underline decoration-border underline-offset-4 hover:decoration-current"
              onClick={onAddProvider}
              aria-label={`${t("ai.addProvider")} · ${t(`ai.capabilities.${capability}`)}`}
            >
              {t("ai.addProvider")}
            </button>
          </p>
        )}
      </div>
      <div className="flex items-center gap-2">
        <Select value={value} onValueChange={choose} disabled={!canEdit || set.isPending}>
          <SelectTrigger id={id} className="h-11 w-full min-w-0 rounded-xl">
            <span className="flex min-w-0 flex-1 items-center gap-2 overflow-hidden">
              {state.source !== "off" && <StatusDot ready={state.ready} />}
              <span className="min-w-0 flex-1 truncate text-left">
                <SelectValue />
              </span>
            </span>
          </SelectTrigger>
          <SelectContent>
            {takesDefault && (
              <SelectItem value="default">
                {t("ai.serverDefaultValue", { value: serverDefault })}
              </SelectItem>
            )}
            {state.sources.includes("simple") && (
              <SelectGroup>
                <SelectLabel>{t("ai.groups.simple")}</SelectLabel>
                <SelectItem value="simple">{t("ai.simple")}</SelectItem>
              </SelectGroup>
            )}
            {(takesLocal || atHome.length > 0) && (
              <SelectGroup>
                <SelectLabel>{t("ai.groups.local")}</SelectLabel>
                {models.map((m) => (
                  <SelectItem
                    key={m.id}
                    value={`local:${m.id}`}
                    disabled={!isAdmin && !here.includes(m) && m.id !== state.model_id}
                  >
                    {modelLabel(m)}
                  </SelectItem>
                ))}
                {atHome.map(providerItem)}
                {models.length + atHome.length === 0 && (
                  <SelectItem value="no-model" disabled>
                    {t("ai.noneDownloaded")}
                  </SelectItem>
                )}
              </SelectGroup>
            )}
            {takesProvider && (
              <SelectGroup>
                <SelectLabel>{t("ai.groups.online")}</SelectLabel>
                {online.map(providerItem)}
                {online.length === 0 && (
                  <SelectItem value="no-service" disabled>
                    {t("ai.noneAdded")}
                  </SelectItem>
                )}
              </SelectGroup>
            )}
            <SelectSeparator />
            <SelectItem value="off">{t("ai.off")}</SelectItem>
          </SelectContent>
        </Select>
        {canEdit && (
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-11 shrink-0 rounded-full"
            aria-label={`${t("ai.test")} · ${t(`ai.capabilities.${capability}`)}`}
            disabled={state.source === "off" || state.source === "simple" || test.isPending}
            onClick={() =>
              test.mutate(capability, {
                onSuccess: showTest,
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {test.isPending ? <Loader2 className="animate-spin" /> : <PlugZap />}
          </Button>
        )}
      </div>
    </li>
  );
}

function Providers({ data, canEdit }: { data: AiSettings; canEdit: boolean }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<Provider | "new" | null>(null);
  const [removing, setRemoving] = useState<Provider | null>(null);
  const test = useTestAiProvider();
  const showTest = useTestToast();
  const remove = useDeleteAiProvider();
  const sd = data.server_default;

  return (
    <Section title={t("ai.providers")} hint={t("ai.providersHint")}>
      <p className="mb-4 flex items-center gap-2 text-sm text-muted-foreground">
        <StatusDot ready={sd.ready} />
        {t("ai.serverLine", {
          value:
            sd.provider === "off"
              ? t("ai.off")
              : `${kindLabel(t, sd.provider)} · ${sd.model} · ${sd.ready ? t("ai.ready") : t("ai.notReady")}`,
        })}
      </p>
      {data.providers.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("ai.noProviders")}</p>
      ) : (
        <ul className="grid divide-y divide-border">
          {data.providers.map((p) => (
            <li key={p.id} className="flex flex-wrap items-center gap-3 py-3 first:pt-0">
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{p.name}</p>
                <p className="truncate text-sm text-muted-foreground">
                  {kindLabel(t, p.kind)} · {p.model}
                  {p.embed_model && ` · ${p.embed_model}`}
                </p>
              </div>
              {(p.kind === "claude" || p.kind === "openai") && !p.has_api_key && (
                <Badge variant="outline" className="rounded-full">
                  {t("ai.keyNeeded")}
                </Badge>
              )}
              {canEdit && (
                <div className="flex gap-1">
                  <Button
                    variant="ghost"
                    size="icon"
                    className="rounded-full"
                    aria-label={`${t("ai.test")} ${p.name}`}
                    disabled={test.isPending}
                    onClick={() =>
                      test.mutate(p.id, {
                        onSuccess: showTest,
                        onError: (e) => toast.error(errorMessage(e, t)),
                      })
                    }
                  >
                    {test.isPending && test.variables === p.id ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <PlugZap />
                    )}
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="rounded-full"
                    aria-label={t("ai.editProvider", { name: p.name })}
                    onClick={() => setEditing(p)}
                  >
                    <Pencil />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="rounded-full"
                    aria-label={`${t("ai.remove")} ${p.name}`}
                    onClick={() => setRemoving(p)}
                  >
                    <Trash2 />
                  </Button>
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {canEdit && (
        <Button
          variant="outline"
          className="mt-5 h-11 rounded-full px-5"
          onClick={() => setEditing("new")}
        >
          <Plus />
          {t("ai.addProvider")}
        </Button>
      )}
      {editing && (
        <ProviderDialog
          provider={editing === "new" ? null : editing}
          onClose={() => setEditing(null)}
        />
      )}
      <Dialog open={!!removing} onOpenChange={(o) => !o && setRemoving(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("ai.removeTitle", { name: removing?.name ?? "" })}</DialogTitle>
            <DialogDescription>{t("ai.removeHint")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setRemoving(null)}>
              {t("ai.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={remove.isPending}
              onClick={() =>
                removing &&
                remove.mutate(removing.id, {
                  onSuccess: () => {
                    toast.success(t("ai.removed", { name: removing.name }));
                    setRemoving(null);
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("ai.remove")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Section>
  );
}

const KINDS: AiProviderKind[] = ["claude", "openai", "ollama", "compatible"];
const MODEL_PLACEHOLDER: Partial<Record<AiProviderKind, string>> = {
  claude: "claude-opus-5-5",
  openai: "gpt-5",
  ollama: "llama3.2-vision",
  compatible: "qwen3",
};

function ProviderDialog({ provider, onClose }: { provider: Provider | null; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const save = useSaveAiProvider();
  const [kind, setKind] = useState<AiProviderKind>(provider?.kind ?? "claude");
  const [name, setName] = useState(provider?.name ?? "");
  const [model, setModel] = useState(provider?.model ?? "");
  const [url, setUrl] = useState(provider?.base_url ?? "");
  const [embed, setEmbed] = useState(provider?.embed_model ?? "");
  const [key, setKey] = useState("");

  const hasUrl = kind !== "claude";
  const hasKey = kind !== "ollama";
  const urlHint =
    kind === "ollama"
      ? t("ai.urlHintOllama")
      : kind === "compatible"
        ? t("ai.urlHintCompatible")
        : t("ai.urlHintOpenai");
  const keyHint =
    provider?.has_api_key && provider.kind === kind
      ? t("ai.keyStored")
      : kind === "claude"
        ? t("ai.keyHintClaude")
        : kind === "openai"
          ? t("ai.keyHintOpenai")
          : t("ai.keyOptional");

  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate(
      {
        id: provider?.id,
        kind,
        name: name || null,
        model: model || null,
        base_url: hasUrl ? url || null : null,
        embed_model: kind === "claude" ? null : embed || null,
        ...(key ? { api_key: key } : {}),
      },
      {
        onSuccess: () => {
          toast.success(t("ai.saved"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {provider ? t("ai.editProvider", { name: provider.name }) : t("ai.addProvider")}
          </DialogTitle>
          <DialogDescription>{t("ai.providersHint")}</DialogDescription>
        </DialogHeader>
        <form id={`${ids}-form`} className="grid gap-4" onSubmit={submit}>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-kind`}>{t("ai.kind")}</Label>
            <Select value={kind} onValueChange={(v) => setKind(v as AiProviderKind)}>
              <SelectTrigger id={`${ids}-kind`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {KINDS.map((k) => (
                  <SelectItem key={k} value={k}>
                    {kindLabel(t, k)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-name`}>{t("ai.name")}</Label>
              <Input
                id={`${ids}-name`}
                value={name}
                placeholder={kindLabel(t, kind).split(" (")[0]}
                onChange={(e) => setName(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-model`}>{t("ai.model")}</Label>
              <Input
                id={`${ids}-model`}
                value={model}
                required={kind === "compatible"}
                placeholder={MODEL_PLACEHOLDER[kind]}
                onChange={(e) => setModel(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
          </div>
          {hasUrl && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-url`}>{t("ai.url")}</Label>
              <Input
                id={`${ids}-url`}
                value={url}
                required={kind === "compatible"}
                inputMode="url"
                placeholder={kind === "ollama" ? "http://localhost:11434" : "https://…/v1"}
                onChange={(e) => setUrl(e.target.value)}
                className="h-11 rounded-xl"
              />
              <p className="text-sm text-muted-foreground">{urlHint}</p>
            </div>
          )}
          {kind !== "claude" && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-embed`}>{t("ai.embedModel")}</Label>
              <Input
                id={`${ids}-embed`}
                value={embed}
                placeholder={
                  kind === "openai"
                    ? "text-embedding-3-small"
                    : kind === "ollama"
                      ? "nomic-embed-text"
                      : ""
                }
                onChange={(e) => setEmbed(e.target.value)}
                className="h-11 rounded-xl"
              />
              <p className="text-sm text-muted-foreground">{t("ai.embedHint")}</p>
            </div>
          )}
          {hasKey && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-key`}>{t("ai.apiKey")}</Label>
              <Input
                id={`${ids}-key`}
                type="password"
                autoComplete="off"
                value={key}
                required={
                  (kind === "claude" || kind === "openai") &&
                  !(provider?.has_api_key && provider.kind === kind)
                }
                placeholder={provider?.has_api_key ? "••••••••••••" : ""}
                onChange={(e) => setKey(e.target.value)}
                className="h-11 rounded-xl"
              />
              <p className="text-sm text-muted-foreground">{keyHint}</p>
            </div>
          )}
        </form>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("ai.cancel")}
          </Button>
          <Button
            type="submit"
            form={`${ids}-form`}
            className="rounded-full px-6"
            disabled={save.isPending}
          >
            {save.isPending && <Loader2 className="animate-spin" />}
            {t("ai.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
