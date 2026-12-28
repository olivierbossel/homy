import {
  AI_CATEGORIES,
  type AiCapability,
  type AiOption,
  type AiPlace,
  type AiProviderKind,
  type AiSettings,
  aiChoices,
  formatBytes,
  isLocalProvider,
  LANGUAGE_USES,
  lighterModel,
  modelProgress,
  modelUsable,
  type PhotoSettings,
  providerChoice,
  providerServes,
  readingSeconds,
  type Schemas,
  suggestsProvider,
  useAiSettings,
  useAnalyseLibrary,
  useAppEnabled,
  useDeleteAiProvider,
  useDeleteFaces,
  useDeleteModel,
  useMe,
  usePhotoAnalysis,
  usePhotoSettings,
  useSaveAiProvider,
  useSetAiCapability,
  useTestAiCapability,
  useTestAiProvider,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ChevronDown, Loader2, Pencil, PlugZap, Plus, ShieldCheck, Trash2, X } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { HardwareNote } from "@/components/model-guide";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { errorMessage } from "@/lib/errors";
import { ModelPicker } from "./settings-ai-models";
import { Section } from "./settings-ui";

type Provider = Schemas["AiProviderInfo"];
type TestResult = Schemas["AiTestResult"];
type CapabilityState = Schemas["CapabilityState"];

/** A provider to add: which service to start from, and what it is wanted for. */
type Adding = { kind?: AiProviderKind; wantedFor?: AiCapability };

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
  const [adding, setAdding] = useState<Adding | null>(null);
  const [added, setAdded] = useState<(Adding & { id: string }) | null>(null);

  if (!data) {
    return (
      <Section title={t("settings.ai")}>
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      </Section>
    );
  }
  const newProvider = data.providers.find((p) => p.id === added?.id);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <LanguageAdvice
        data={data}
        canEdit={canEdit}
        isAdmin={!!me?.is_admin}
        onAddProvider={(wantedFor) => setAdding({ kind: "ollama", wantedFor })}
      />
      <Section title={t("ai.uses")} hint={t("ai.usesHint")}>
        <div className="grid grid-cols-[minmax(0,1fr)] gap-8">
          {AI_CATEGORIES.map((category) => (
            <section key={category.id} aria-label={t(`ai.categories.${category.id}`)}>
              {category.uses.length > 1 && (
                <h3 className="mb-4 font-medium">{t(`ai.categories.${category.id}`)}</h3>
              )}
              <ul className="grid grid-cols-[minmax(0,1fr)] divide-y divide-border">
                {category.uses.map((c) => (
                  <CapabilityRow
                    key={c}
                    capability={c}
                    data={data}
                    canEdit={canEdit}
                    isAdmin={!!me?.is_admin}
                    onAddProvider={(kind) => setAdding({ kind, wantedFor: c })}
                  />
                ))}
              </ul>
            </section>
          ))}
        </div>
        {!canEdit && <p className="mt-4 text-sm text-muted-foreground">{t("ai.adminOnly")}</p>}
      </Section>
      <PhotoAnalysis canEdit={canEdit} isOwner={me?.role === "owner"} />
      <Providers data={data} canEdit={canEdit} onAdd={() => setAdding({})} />
      {adding && (
        <ProviderDialog
          provider={null}
          kind={adding.kind}
          onClose={() => setAdding(null)}
          onAdded={(id) => setAdded({ ...adding, id })}
        />
      )}
      {newProvider && added && (
        <UseForDialog
          provider={newProvider}
          data={data}
          wantedFor={added.wantedFor}
          onClose={() => setAdded(null)}
        />
      )}
    </div>
  );
}

/** The language model that suits this server, while something it does goes without one. */
function LanguageAdvice({
  data,
  canEdit,
  isAdmin,
  onAddProvider,
}: {
  data: AiSettings;
  canEdit: boolean;
  isAdmin: boolean;
  onAddProvider: (wantedFor: AiCapability) => void;
}) {
  const { t, i18n } = useTranslation();
  const [picking, setPicking] = useState<AiCapability | null>(null);
  const best = data.local_models.find((m) => m.language?.fit === "recommended");
  const without = LANGUAGE_USES.filter((c) =>
    data.capabilities.some(
      (s) => s.capability === c && (s.source === "simple" || s.source === "off"),
    ),
  );
  const [first] = without;
  if (!canEdit || !first || !best) return null;
  return (
    <Section title={t("models.advice.household", { name: best.name })}>
      <div className="grid gap-4">
        <HardwareNote hardware={data.hardware}>
          <p className="max-w-prose text-muted-foreground">
            {t("models.advice.householdWhy", {
              uses: new Intl.ListFormat(i18n.language).format(
                without.map((c) => t(`ai.capabilities.${c}`)),
              ),
            })}
          </p>
          {!isAdmin && best.status !== "ready" && (
            <p className="text-muted-foreground">{t("models.advice.householdMember")}</p>
          )}
        </HardwareNote>
        <Button
          type="button"
          variant="outline"
          className="justify-self-start rounded-full"
          onClick={() => setPicking(first)}
        >
          {t("models.advice.choose")}
        </Button>
      </div>
      {picking && (
        <ModelPicker
          capability={picking}
          data={data}
          isAdmin={isAdmin}
          onAddProvider={() => {
            setPicking(null);
            onAddProvider(picking);
          }}
          onClose={() => setPicking(null)}
        />
      )}
    </Section>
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
    photo_vision: s.tags || s.content_search || s.documents,
    photo_captions: s.descriptions,
  };
  // Measured for every photo, analysis or not.
  if (capability === "photo_quality") return !s.duplicates;
  const on = switches[capability];
  return on !== undefined && (!s.analysis || !on);
}

/** What an option is called: a model of this server with its state, or a service and its model. */
function useOptionLabel() {
  const { t, i18n } = useTranslation();
  return (o: AiOption) => {
    let label: string;
    if (o.model) {
      const { name, status, size } = o.model;
      if (status === "ready") label = t("ai.onServer", { name });
      else if (status === "downloading") label = t("ai.onItsWay", { name });
      else label = t("ai.toDownload", { name, size: formatBytes(size, i18n.language) });
    } else {
      const { kind, name, model } = o.service as NonNullable<AiOption["service"]>;
      label = `${name ?? kindLabel(t, kind)} · ${model}`;
    }
    return o.recommended ? t("ai.recommended", { name: label }) : label;
  };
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
  onAddProvider: (kind: AiProviderKind) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const set = useSetAiCapability();
  const test = useTestAiCapability();
  const showTest = useTestToast();
  const label = useOptionLabel();
  const photos = usePhotoSettings().data;
  const cancel = useDeleteModel();
  const [picking, setPicking] = useState(false);
  const state = data.capabilities.find((c) => c.capability === capability);
  if (!state) return null;
  const { places, place, current, local, online } = aiChoices(data, state);
  const use = t(`ai.capabilities.${capability}`);
  const offInPhotos = photos && photoSwitchOff(photos, capability);

  // A model that isn't here yet downloads when the installation admin picks it.
  const usable = (o: AiOption) => modelUsable(o, current, isAdmin);
  const byLanguage = LANGUAGE_USES.includes(capability);
  // Models to choose between are worth a look at what sets them apart.
  const compares = byLanguage || local.filter((o) => o.model).length > 1;
  const options = place === "local" ? local : place === "online" ? online : [];
  const option = options.find((o) => o.key === current);
  const model = option?.model;
  const waiting =
    model && model.status !== "ready"
      ? `${
          model.status === "downloading"
            ? t("ai.modelDownloading", { name: model.name, percent: modelProgress(model) })
            : t("ai.modelMissing", { name: model.name })
        } ${state.sources.includes("simple") ? t("ai.simpleMeanwhile") : ""}`
      : null;
  const needsAdmin = !byLanguage && local.length > 0 && !local.some(usable);
  const seconds = model?.status === "ready" && model.language && readingSeconds(model.language);
  const lighter = model && lighterModel(data, model.id);
  const swaps =
    model?.language &&
    data.capabilities.some(
      (c) =>
        LANGUAGE_USES.includes(c.capability) && c.source === "local" && c.model_id !== model.id,
    );
  const serviceName =
    option?.service?.name ?? (option?.service && kindLabel(t, option.service.kind));
  const placeHint =
    place === "simple"
      ? t(`ai.simpleHints.${capability}`)
      : place === "online"
        ? t(`ai.sent.${capability}`, { name: serviceName })
        : option?.service
          ? t("ai.staysHome")
          : null;

  const choose = (o: AiOption["choice"]) =>
    set.mutate(
      { capability, ...o },
      {
        onSuccess: () => toast.success(t("ai.saved")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  const goTo = (to: AiPlace) => {
    if (to === "simple" || to === "off") return choose({ source: to });
    // Which language model is worth a thought: it is large, and depends on the server.
    if (to === "local" && byLanguage && local.length > 0) return setPicking(true);
    const best = (to === "local" ? local : online).find(usable);
    if (best) return choose(best.choice);
    // Ollama answers, but doesn't listen.
    const home = capability === "voice" ? "compatible" : "ollama";
    onAddProvider(to === "local" ? home : (state.recommended?.kind ?? "claude"));
  };

  return (
    <li className="grid grid-cols-[minmax(0,1fr)] gap-3 py-5 first:pt-0 last:pb-0">
      <div className="min-w-0">
        <p className="flex items-center gap-2 text-sm font-medium" id={id}>
          {capability === "faces" && (
            <ShieldCheck className="size-4 text-muted-foreground" aria-hidden />
          )}
          {use}
        </p>
        <p className="mt-1 text-sm text-muted-foreground">
          {t(`ai.capabilityHints.${capability}`)}
        </p>
      </div>
      <ToggleGroup
        type="single"
        variant="outline"
        value={place}
        onValueChange={(v) => v && v !== place && goTo(v as AiPlace)}
        disabled={!canEdit || set.isPending}
        aria-labelledby={id}
        className="w-full flex-wrap"
      >
        {places.map((p) => (
          <ToggleGroupItem
            key={p}
            value={p}
            className="h-11 rounded-full px-4"
            disabled={p === "local" && p !== place && needsAdmin}
          >
            {t(`ai.places.${p}`)}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {option && (
        <div className="flex max-w-md items-center gap-2">
          {place === "local" && compares ? (
            <Button
              type="button"
              variant="outline"
              className="h-11 min-w-0 flex-1 justify-start gap-2 rounded-xl px-3 font-normal border bg-transparent"
              aria-label={`${t("ai.modelFor", { use })}: ${label(option)}`}
              disabled={!canEdit || set.isPending}
              onClick={() => setPicking(true)}
            >
              <StatusDot ready={state.ready} />
              <span className="min-w-0 flex-1 truncate text-left">{label(option)}</span>
              <ChevronDown className="size-4 text-muted-foreground" />
            </Button>
          ) : options.length > 1 ? (
            <Select
              value={option.key}
              onValueChange={(key) => {
                const o = options.find((x) => x.key === key);
                if (o) choose(o.choice);
              }}
              disabled={!canEdit || set.isPending}
            >
              <SelectTrigger
                aria-label={t("ai.modelFor", { use })}
                className="h-11 w-full min-w-0 rounded-xl"
              >
                <span className="flex min-w-0 flex-1 items-center gap-2 overflow-hidden">
                  <StatusDot ready={state.ready} />
                  <span className="min-w-0 flex-1 truncate text-left">
                    <SelectValue />
                  </span>
                </span>
              </SelectTrigger>
              <SelectContent>
                {options.map((o) => (
                  <SelectItem key={o.key} value={o.key} disabled={!usable(o)}>
                    {label(o)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ) : (
            <p className="flex min-w-0 flex-1 items-center gap-2 text-sm">
              <StatusDot ready={state.ready} />
              <span className="truncate">{label(option)}</span>
            </p>
          )}
          {canEdit && (
            <Button
              type="button"
              variant="ghost"
              size="icon"
              className="size-11 shrink-0 rounded-full"
              aria-label={`${t("ai.test")} · ${use}`}
              disabled={test.isPending}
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
      )}
      <div className="grid gap-1 text-sm text-muted-foreground empty:hidden">
        {waiting && (
          <p className="tabular-nums" role="status">
            {waiting}
          </p>
        )}
        {isAdmin && model?.language && model.status === "downloading" && (
          <Button
            type="button"
            variant="ghost"
            className="-ml-4 justify-self-start rounded-full"
            disabled={cancel.isPending}
            onClick={() =>
              cancel.mutate(model.id, {
                onSuccess: () => toast.success(t("ai.language.cancelled")),
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            <X />
            {t("ai.language.cancel")}
          </Button>
        )}
        {seconds && (
          <p>
            {t("ai.language.speedLine", { count: seconds })}
            {lighter && ` ${t("ai.language.lighter", { name: lighter.name })}`}
          </p>
        )}
        {swaps && <p>{t("ai.language.swaps")}</p>}
        {placeHint && <p>{placeHint}</p>}
        {capability === "photo_vision" && option && <p>{t("ai.aiDocuments")}</p>}
        {capability === "photo_quality" && option && <p>{t("ai.alikeShots")}</p>}
        {needsAdmin && place !== "local" && (
          <p>
            {t("ai.noLocalModel")} {t("ai.noLocalModelMember")}
          </p>
        )}
        {place !== "online" && state.recommended && (
          <p>{t("ai.recommendedOnline", { name: kindLabel(t, state.recommended.kind) })}</p>
        )}
        {offInPhotos && (
          <Link
            to="/household/$section"
            params={{ section: "photos" }}
            className="justify-self-start text-primary underline-offset-4 hover:underline"
          >
            {t("photoSettings.offInPhotos")}
          </Link>
        )}
      </div>
      {picking && (
        <ModelPicker
          capability={capability}
          data={data}
          isAdmin={isAdmin}
          onAddProvider={() => {
            setPicking(false);
            onAddProvider("ollama");
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </li>
  );
}

/** After a provider is added: what it does from now on. Nothing changes until confirmed. */
function UseForDialog({
  provider,
  data,
  wantedFor,
  onClose,
}: {
  provider: Provider;
  data: AiSettings;
  wantedFor?: AiCapability;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const set = useSetAiCapability();
  const label = useOptionLabel();
  const [saving, setSaving] = useState(false);
  const states = AI_CATEGORIES.flatMap((c) => c.uses)
    .map((c) => data.capabilities.find((s) => s.capability === c))
    .filter(
      (s): s is CapabilityState =>
        !!s && s.sources.includes("provider") && providerServes(provider, s.capability),
    );
  const [chosen, setChosen] = useState<AiCapability[]>(() =>
    states
      .filter((s) => s.capability === wantedFor || suggestsProvider(provider, s))
      .map((s) => s.capability),
  );
  const now = (s: CapabilityState) => {
    const c = aiChoices(data, s);
    const option = [...c.local, ...c.online].find((o) => o.key === c.current);
    return option ? label({ ...option, recommended: false }) : t(`ai.places.${c.place}`);
  };
  const apply = async () => {
    setSaving(true);
    try {
      for (const s of states)
        if (chosen.includes(s.capability))
          await set.mutateAsync({ capability: s.capability, ...providerChoice(provider, s) });
      toast.success(t("ai.saved"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setSaving(false);
    }
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{t("ai.useFor.title", { name: provider.name })}</DialogTitle>
          <DialogDescription>{t("ai.useFor.hint")}</DialogDescription>
        </DialogHeader>
        <ul className="-mx-2 grid max-h-[55dvh] gap-1 overflow-y-auto px-2 py-1">
          {states.map((s) => (
            <li key={s.capability} className="flex items-start gap-3 py-2">
              <Checkbox
                id={`${id}-${s.capability}`}
                className="mt-0.5"
                checked={chosen.includes(s.capability)}
                aria-describedby={`${id}-${s.capability}-hint`}
                onCheckedChange={(on) =>
                  setChosen((c) =>
                    on ? [...c, s.capability] : c.filter((x) => x !== s.capability),
                  )
                }
              />
              <div className="min-w-0">
                <Label variant="choice" htmlFor={`${id}-${s.capability}`}>
                  {t(`ai.capabilities.${s.capability}`)}
                </Label>
                <p id={`${id}-${s.capability}-hint`} className="mt-1 text-sm text-muted-foreground">
                  {!isLocalProvider(provider) &&
                    `${t(`ai.sent.${s.capability}`, { name: provider.name })} `}
                  {t("ai.useFor.now", { value: now(s) })}
                </p>
              </div>
            </li>
          ))}
        </ul>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("ai.useFor.later")}
          </Button>
          <Button
            className="rounded-full px-6"
            disabled={saving || chosen.length === 0}
            onClick={apply}
          >
            {saving && <Loader2 className="animate-spin" />}
            {t("ai.useFor.apply", { count: chosen.length })}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function Providers({
  data,
  canEdit,
  onAdd,
}: {
  data: AiSettings;
  canEdit: boolean;
  onAdd: () => void;
}) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<Provider | null>(null);
  const [removing, setRemoving] = useState<Provider | null>(null);
  const test = useTestAiProvider();
  const showTest = useTestToast();
  const remove = useDeleteAiProvider();
  const sd = data.server_default;

  return (
    <Section title={t("ai.providers")} hint={t("ai.providersHint")}>
      {sd.ready && (
        <p className="mb-4 flex items-center gap-2 text-sm text-muted-foreground">
          <StatusDot ready />
          {t("ai.serverLine", { value: `${kindLabel(t, sd.provider)} · ${sd.model}` })}
        </p>
      )}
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
        <Button variant="outline" className="mt-5 h-11 rounded-full px-5" onClick={onAdd}>
          <Plus />
          {t("ai.addProvider")}
        </Button>
      )}
      {editing && <ProviderDialog provider={editing} onClose={() => setEditing(null)} />}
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

function ProviderDialog({
  provider,
  kind: startKind = "claude",
  onClose,
  onAdded,
}: {
  provider: Provider | null;
  kind?: AiProviderKind;
  onClose: () => void;
  onAdded?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const save = useSaveAiProvider();
  const [kind, setKind] = useState<AiProviderKind>(provider?.kind ?? startKind);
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
        onSuccess: (saved) => {
          toast.success(t("ai.saved"));
          onClose();
          if (!provider) onAdded?.(saved.id);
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
