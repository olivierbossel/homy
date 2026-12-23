import {
  type AiCapability,
  type PhotoSettings,
  useAiSettings,
  useCurrentHousehold,
  usePhotoSettings,
  useSetPhotoSettings,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Settings2 } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { PATTERN_KEYS } from "./albums";
import { StorageGroup } from "./compression";
import { PhotoPreferencesPanel } from "./preferences";

const NONE = "none";

type Tab = "me" | "household";

/** The gear in the Photos header and the sheet it opens, on my preferences. A link with
 * `?open=settings` opens it on the household's settings. */
export function PhotoSettingsButton({ initiallyOpen = false }: { initiallyOpen?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(initiallyOpen);
  const [tab, setTab] = useState<Tab>(initiallyOpen ? "household" : "me");
  useEffect(() => {
    if (initiallyOpen) {
      setTab("household");
      setOpen(true);
    }
  }, [initiallyOpen]);
  return (
    <>
      <Button
        variant="outline"
        className="size-11 shrink-0 rounded-full"
        aria-label={t("photoSettings.open")}
        onClick={() => {
          setTab("me");
          setOpen(true);
        }}
      >
        <Settings2 />
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent className="gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
          <SheetHeader className="border-b border-border p-6">
            <SheetTitle>{t("photoSettings.title")}</SheetTitle>
            <SheetDescription>
              {tab === "me" ? t("photoPrefs.meHint") : t("photoSettings.householdHint")}
            </SheetDescription>
          </SheetHeader>
          <Tabs value={tab} onValueChange={(v) => setTab(v as Tab)} className="gap-6 p-6">
            <TabsList className="w-full">
              <TabsTrigger value="me">{t("photoPrefs.tabMe")}</TabsTrigger>
              <TabsTrigger value="household">{t("photoPrefs.tabHousehold")}</TabsTrigger>
            </TabsList>
            <TabsContent value="me">
              <PhotoPreferencesPanel />
            </TabsContent>
            <TabsContent value="household">
              <PhotoSettingsPanel />
            </TabsContent>
          </Tabs>
        </SheetContent>
      </Sheet>
    </>
  );
}

/** The household's Photos settings: the owner and admins change them, others read them. */
export function PhotoSettingsPanel() {
  const { t } = useTranslation();
  const role = useCurrentHousehold()?.role;
  const canEdit = role === "owner" || role === "admin";
  const saved = usePhotoSettings().data;
  const save = useSetPhotoSettings();
  const [s, setS] = useState<PhotoSettings | null>(null);
  useEffect(() => {
    if (saved) setS(saved);
  }, [saved]);
  if (!s) return null;
  const update = (next: PhotoSettings) => {
    setS(next);
    save.mutate(next, {
      onSuccess: () => toast.success(t("photoSettings.saved"), { id: "photo-settings" }),
      onError: (e) => {
        toast.error(errorMessage(e, t));
        if (saved) setS(saved);
      },
    });
  };
  const set = <K extends keyof PhotoSettings>(k: K, v: PhotoSettings[K]) =>
    update({ ...s, [k]: v });
  const off = !s.analysis;
  return (
    <div className="grid gap-8">
      {!canEdit && (
        <p className="rounded-2xl bg-secondary px-4 py-3 text-sm">{t("photoSettings.readOnly")}</p>
      )}
      <Group title={t("photoSettings.analysis")}>
        <Toggle
          label={t("photoSettings.analysisOn")}
          hint={t("photoSettings.analysisOnHint")}
          checked={s.analysis}
          disabled={!canEdit}
          onChange={(v) => set("analysis", v)}
        />
        <Toggle
          label={t("photoSettings.people")}
          hint={t("photoSettings.peopleHint")}
          checked={s.people}
          disabled={!canEdit || off}
          onChange={(v) => set("people", v)}
          note={<ModelNote capability="faces" />}
        />
        <Toggle
          label={t("photoSettings.tags")}
          hint={t("photoSettings.tagsHint")}
          checked={s.tags}
          disabled={!canEdit || off}
          onChange={(v) => set("tags", v)}
          note={<ModelNote capability="photo_tags" />}
        />
        <Toggle
          label={t("photoSettings.descriptions")}
          hint={t("photoSettings.descriptionsHint")}
          checked={s.descriptions}
          disabled={!canEdit || off}
          onChange={(v) => set("descriptions", v)}
          note={<ModelNote capability="photo_captions" />}
        />
        <Toggle
          label={t("photoSettings.contentSearch")}
          hint={t("photoSettings.contentSearchHint")}
          checked={s.content_search}
          disabled={!canEdit || off}
          onChange={(v) => set("content_search", v)}
          note={<ModelNote capability="photo_search" />}
        />
      </Group>

      <Group title={t("photoSettings.organising")}>
        <Toggle
          label={t("photoSettings.places")}
          hint={t("photoSettings.placesHint")}
          checked={s.places}
          disabled={!canEdit}
          onChange={(v) => set("places", v)}
        />
        <Toggle
          label={t("photoSettings.events")}
          hint={t("photoSettings.eventsHint")}
          checked={s.events.on}
          disabled={!canEdit}
          onChange={(v) => set("events", { ...s.events, on: v })}
        />
        {s.events.on && (
          <div className="flex flex-wrap gap-4 pl-1">
            <NumberField
              label={t("photoSettings.minPhotos")}
              unit={t("photoSettings.minPhotosUnit")}
              value={s.events.min_photos}
              min={2}
              max={50}
              disabled={!canEdit}
              onChange={(n) => set("events", { ...s.events, min_photos: n })}
            />
            <NumberField
              label={t("photoSettings.maxGap")}
              unit={t("photoSettings.maxGapUnit")}
              value={s.events.max_gap_hours}
              min={1}
              max={72}
              disabled={!canEdit}
              onChange={(n) => set("events", { ...s.events, max_gap_hours: n })}
            />
          </div>
        )}
        <Toggle
          label={t("photoSettings.duplicates")}
          hint={t("photoSettings.duplicatesHint")}
          checked={s.duplicates}
          disabled={!canEdit}
          onChange={(v) => set("duplicates", v)}
        />
        <Toggle
          label={t("photoSettings.documentsToInbox")}
          hint={t("photoSettings.documentsToInboxHint")}
          checked={s.documents_to_inbox}
          disabled={!canEdit}
          onChange={(v) => set("documents_to_inbox", v)}
        />
      </Group>

      <Group title={t("photoSettings.defaults")}>
        <Choice
          label={t("photoSettings.managers")}
          hint={t("photoSettings.managersHint")}
          value={s.people_managers}
          disabled={!canEdit}
          onChange={(v) => set("people_managers", v as PhotoSettings["people_managers"])}
          options={[
            ["members", t("photoSettings.managersMembers")],
            ["admins", t("photoSettings.managersAdmins")],
          ]}
        />
        <Choice
          label={t("photoSettings.space")}
          hint={t("photoSettings.spaceHint")}
          value={s.default_space}
          disabled={!canEdit}
          onChange={(v) => set("default_space", v as PhotoSettings["default_space"])}
          options={[
            ["family", t("photoSettings.spaceFamily")],
            ["mine", t("photoSettings.spaceMine")],
          ]}
        />
        <Choice
          label={t("photoSettings.nesting")}
          hint={t("photoSettings.nestingHint")}
          value={s.album_nesting ?? NONE}
          disabled={!canEdit}
          onChange={(v) => set("album_nesting", v === NONE ? null : v)}
          options={[
            [NONE, t("photoSettings.nestingNone")],
            ...Object.entries(PATTERN_KEYS).map(
              ([p, key]) => [p, t(`photos.${key}`)] as [string, string],
            ),
          ]}
        />
        <Toggle
          label={t("photoSettings.videoConversion")}
          hint={t("photoSettings.videoConversionHint")}
          checked={s.video_conversion}
          disabled={!canEdit}
          onChange={(v) => set("video_conversion", v)}
        />
      </Group>

      <StorageGroup s={s} canEdit={canEdit} set={(c) => set("compression", c)} />
    </div>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid gap-5">
      <h3 className="text-sm font-medium text-muted-foreground">{title}</h3>
      {children}
    </section>
  );
}

export function Toggle({
  label,
  hint,
  checked,
  disabled,
  onChange,
  note,
}: {
  label: string;
  hint: string;
  checked: boolean;
  disabled: boolean;
  onChange: (v: boolean) => void;
  note?: ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-start justify-between gap-4">
      <div className="min-w-0">
        <label htmlFor={id} className="text-sm font-medium">
          {label}
        </label>
        <p className="text-sm text-muted-foreground">{hint}</p>
        {note}
      </div>
      <Switch id={id} checked={checked} disabled={disabled} onCheckedChange={onChange} />
    </div>
  );
}

export function Choice({
  label,
  hint,
  value,
  options,
  disabled,
  onChange,
}: {
  label: string;
  hint: string;
  value: string;
  /** Value, label, and whether the option can't be picked. */
  options: [string, string, boolean?][];
  disabled: boolean;
  onChange: (v: string) => void;
}) {
  const id = useId();
  return (
    <div className="grid gap-2">
      <div>
        <label htmlFor={id} className="text-sm font-medium">
          {label}
        </label>
        <p className="text-sm text-muted-foreground">{hint}</p>
      </div>
      <Select value={value} onValueChange={onChange} disabled={disabled}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {options.map(([v, l, off]) => (
            <SelectItem key={v} value={v} disabled={off}>
              {l}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

export function NumberField({
  label,
  unit,
  value,
  min,
  max,
  disabled,
  onChange,
}: {
  label: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  disabled: boolean;
  onChange: (n: number) => void;
}) {
  const id = useId();
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const n = Math.round(Number(text));
    if (!Number.isFinite(n) || n < min || n > max) {
      setText(String(value));
      return;
    }
    if (n !== value) onChange(n);
  };
  return (
    <div className="flex items-center gap-2 text-sm">
      <label htmlFor={id}>{label}</label>
      <Input
        id={id}
        type="number"
        inputMode="numeric"
        min={min}
        max={max}
        value={text}
        disabled={disabled}
        className="h-9 w-20 tabular-nums"
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
      <span className="text-muted-foreground">{unit}</span>
    </div>
  );
}

/** Which model an analysis uses, from Settings → AI. */
function ModelNote({ capability }: { capability: AiCapability }) {
  const { t } = useTranslation();
  const ai = useAiSettings().data;
  if (!ai) return null;
  const c = ai.capabilities.find((x) => x.capability === capability);
  let model: string | null = null;
  if (c?.ready && c.source === "provider")
    model = ai.providers.find((p) => p.id === c.provider_id)?.name ?? null;
  else if (c?.ready && c.source === "local")
    model = ai.local_models.find((m) => m.id === c.model_id)?.name ?? null;
  else if (c?.ready && c.source === "default") model = ai.server_default.model;
  return model ? (
    <p className="mt-1 text-xs text-muted-foreground">{t("photoSettings.uses", { model })}</p>
  ) : (
    <Link
      to="/settings"
      search={{ tab: "ai" }}
      className="mt-1 inline-block text-xs text-primary underline-offset-4 hover:underline"
    >
      {t("photoSettings.noModel")}
    </Link>
  );
}
