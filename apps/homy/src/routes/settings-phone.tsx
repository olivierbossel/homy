import {
  ALBUM_PATTERNS,
  type Album,
  albumTrail,
  type Device,
  type DeviceFolder,
  type DeviceSettings,
  formatBytes,
  formatDate,
  mergeFolders,
  patternNames,
  type Space,
  useAlbums,
  useDeviceFolders,
  useDevices,
  useFreeable,
  useFreeUpSpace,
  usePhoneFolders,
  usePhoneStatus,
  usePhoneSync,
  useRequestPhonePermission,
  useSavePhoneSettings,
  useSetDeviceFolders,
  useStartPhoneBackup,
  useStopPhoneBackup,
} from "@homy/core";
import { ImageOff, Loader2, RefreshCw } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { AlbumSelect, PATTERN_KEYS } from "@/apps/photos/albums";
import { SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

const NO_PATTERN = "none";

/** Phone backup on this phone: access, on/off, progress, rules per album, freeing up space. */
export function ThisPhone() {
  const { t } = useTranslation();
  const status = usePhoneStatus();
  const devices = useDevices();
  const s = status.data;
  const device = devices.data?.find((d) => d.id === s?.deviceId) ?? null;
  return (
    <Section title={t("phone.title")} hint={t("phone.hint")}>
      {!s ? (
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      ) : s.permission === "prompt" || s.permission === "denied" ? (
        <Access denied={s.permission === "denied"} />
      ) : !s.configured || !device ? (
        <TurnOn />
      ) : (
        <div className="grid gap-8">
          {s.permission === "limited" && (
            <p className="text-sm text-muted-foreground">{t("phone.limited")}</p>
          )}
          <Progress device={device} />
          <BackupSettings device={device} />
          <Folders device={device} />
          <FreeUp device={device} />
        </div>
      )}
    </Section>
  );
}

function Access({ denied }: { denied: boolean }) {
  const { t } = useTranslation();
  const ask = useRequestPhonePermission();
  return (
    <div className="grid justify-items-start gap-3">
      <h3 className="font-medium">{t("phone.allowTitle")}</h3>
      <p className="text-sm text-muted-foreground">
        {t(denied ? "phone.deniedBody" : "phone.allowBody")}
      </p>
      {!denied && (
        <Button className="rounded-full" disabled={ask.isPending} onClick={() => ask.mutate()}>
          {t("phone.allow")}
        </Button>
      )}
    </div>
  );
}

function TurnOn() {
  const { t } = useTranslation();
  const start = useStartPhoneBackup();
  const [space, setSpace] = useState<Space>("mine");
  return (
    <div className="grid justify-items-start gap-4">
      <p className="text-sm text-muted-foreground">{t("phone.offBody")}</p>
      <SpacePicker value={space} onChange={setSpace} className="w-full max-w-sm" />
      <Button
        className="rounded-full"
        disabled={start.isPending}
        onClick={() => start.mutate({ space }, { onError: (e) => toast.error(errorMessage(e, t)) })}
      >
        {start.isPending && <Loader2 className="size-4 animate-spin" />}
        {t("phone.turnOn")}
      </Button>
    </div>
  );
}

function Progress({ device }: { device: Device }) {
  const { t, i18n } = useTranslation();
  const status = usePhoneStatus();
  const sync = usePhoneSync();
  const stop = useStopPhoneBackup();
  const run = status.data?.backup;
  const pct = run && run.total > 0 ? Math.round((run.done / run.total) * 100) : 0;
  const line = run?.running
    ? run.phase === "scanning"
      ? t("phone.scanning")
      : t("phone.progress", { done: run.done, total: run.total })
    : device.last_sync
      ? `${t("phone.upToDate")} · ${t("phone.lastRun", {
          date: formatDate(device.last_sync, i18n.language, {
            day: "numeric",
            month: "short",
            hour: "2-digit",
            minute: "2-digit",
          }),
        })}`
      : t("phone.neverRun");
  return (
    <div className="grid gap-3" aria-live="polite">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        {run?.running && <Loader2 className="size-4 animate-spin text-muted-foreground" />}
        <p className="font-medium">{line}</p>
      </div>
      {run?.running && run.phase === "uploading" && (
        <div
          role="progressbar"
          aria-label={t("phone.progress", { done: run.done, total: run.total })}
          aria-valuemin={0}
          aria-valuemax={run.total}
          aria-valuenow={run.done}
          className="h-1.5 overflow-hidden rounded-full bg-secondary"
        >
          <div
            className="h-full rounded-full bg-primary transition-[width]"
            style={{ width: `${pct}%` }}
          />
        </div>
      )}
      {(run?.failed ?? device.failed) > 0 && (
        <p className="text-sm text-destructive">
          {t("phone.failed", { count: run?.failed || device.failed })}
        </p>
      )}
      {!device.last_sync && !run?.running && (
        <p className="text-sm text-muted-foreground">{t("phone.firstRun")}</p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          variant="secondary"
          className="rounded-full"
          disabled={run?.running || sync.isPending}
          title={t("phone.backUpNowHint")}
          onClick={() => sync.mutate()}
        >
          <RefreshCw className="size-4" />
          {t("phone.backUpNow")}
        </Button>
        <Button
          variant="ghost"
          className="rounded-full"
          disabled={stop.isPending}
          onClick={() =>
            stop.mutate(undefined, { onSuccess: () => toast.success(t("phone.turnedOff")) })
          }
        >
          {t("phone.turnOff")}
        </Button>
      </div>
    </div>
  );
}

function Toggle({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <Label variant="choice" htmlFor={id}>
          {label}
        </Label>
        {hint && <p className="mt-1 text-sm text-muted-foreground">{hint}</p>}
      </div>
      <Switch id={id} checked={checked} onCheckedChange={onChange} />
    </div>
  );
}

function BackupSettings({ device }: { device: Device }) {
  const { t } = useTranslation();
  const save = useSavePhoneSettings();
  const id = useId();
  const s = device.settings;
  const set = (patch: Partial<DeviceSettings>) =>
    save.mutate(
      { id: device.id, settings: { ...s, ...patch } },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  return (
    <div className="grid gap-6 sm:grid-cols-2">
      <fieldset className="grid content-start gap-4">
        <legend className="mb-3 text-sm font-medium text-muted-foreground">
          {t("phone.when")}
        </legend>
        <Toggle
          label={t("phone.wifiOnly")}
          checked={s.wifi_only ?? true}
          onChange={(v) => set({ wifi_only: v })}
        />
        <Toggle
          label={t("phone.chargingOnly")}
          checked={s.charging_only ?? false}
          onChange={(v) => set({ charging_only: v })}
        />
      </fieldset>
      <fieldset className="grid content-start gap-4">
        <legend className="mb-3 text-sm font-medium text-muted-foreground">
          {t("phone.what")}
        </legend>
        <Toggle
          label={t("phone.videos")}
          checked={s.videos ?? true}
          onChange={(v) => set({ videos: v })}
        />
        <Toggle
          label={t("phone.smartSort")}
          hint={t("phone.smartSortHint")}
          checked={s.smart_sort ?? true}
          onChange={(v) => set({ smart_sort: v })}
        />
        {device.platform === "ios" && (
          <div className="grid gap-2">
            <Label htmlFor={`${id}-edited`}>{t("phone.edited")}</Label>
            <Select
              value={s.edited ?? "edited"}
              onValueChange={(v) => set({ edited: v as DeviceSettings["edited"] })}
            >
              <SelectTrigger id={`${id}-edited`} className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="edited">{t("phone.editedEdited")}</SelectItem>
                <SelectItem value="original">{t("phone.editedOriginal")}</SelectItem>
                <SelectItem value="both">{t("phone.editedBoth")}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        )}
      </fieldset>
    </div>
  );
}

function Folders({ device }: { device: Device }) {
  const { t } = useTranslation();
  const phone = usePhoneFolders(true);
  const rules = useDeviceFolders(device.id);
  const albums = useAlbums().data ?? [];
  const save = useSetDeviceFolders();
  const folders = useMemo(
    () => (phone.data && rules.data ? mergeFolders(phone.data, rules.data) : null),
    [phone.data, rules.data],
  );
  const change = (folderId: string, patch: Partial<DeviceFolder>) => {
    if (!folders) return;
    const next = folders.map((f) => {
      if (f.folder_id !== folderId) return f;
      const merged = { ...f, ...patch };
      return merged.album_id ? merged : { ...merged, pattern: null };
    });
    save.mutate(
      { id: device.id, folders: next },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  };
  return (
    <div className="grid gap-3">
      <div>
        <h3 className="font-medium">{t("phone.folders")}</h3>
        <p className="mt-1 text-sm text-muted-foreground">{t("phone.foldersHint")}</p>
      </div>
      {!folders ? (
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      ) : folders.length === 0 ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <ImageOff className="size-4" aria-hidden />
          {t("phone.noFolders")}
        </p>
      ) : (
        <ul className="grid gap-2" aria-label={t("phone.folders")}>
          {folders.map((f) => (
            <FolderRow
              key={f.folder_id}
              folder={f}
              albums={albums}
              onChange={(patch) => change(f.folder_id, patch)}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

function FolderRow({
  folder: f,
  albums,
  onChange,
}: {
  folder: DeviceFolder;
  albums: Album[];
  onChange: (patch: Partial<DeviceFolder>) => void;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const example = f.album_id
    ? [
        ...albumTrail(albums, f.album_id).map((a) => a.name),
        ...(f.pattern ? patternNames(f.pattern, new Date(), i18n.language) : []),
      ].join(" › ")
    : t("phone.timeline");
  return (
    <li className="grid gap-3 rounded-xl px-3 py-3 ring-1 ring-border">
      <div className="flex items-center justify-between gap-3">
        <Label variant="choice" htmlFor={`${id}-on`} className="min-w-0 flex-1 cursor-pointer">
          <span className="block truncate font-medium">{f.name}</span>
          <span className="block text-sm font-normal text-muted-foreground">
            {t("phone.items", { count: f.item_count ?? 0 })}
          </span>
        </Label>
        <Switch
          id={`${id}-on`}
          checked={f.enabled}
          onCheckedChange={(enabled) => onChange({ enabled })}
        />
      </div>
      {f.enabled && (
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="grid gap-2">
            <Label htmlFor={`${id}-album`}>{t("phone.album")}</Label>
            <AlbumSelect
              id={`${id}-album`}
              albums={albums}
              value={f.album_id ?? null}
              onChange={(album_id) => onChange({ album_id })}
              none={t("phone.timeline")}
            />
          </div>
          {f.album_id && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-pattern`}>{t("phone.sortByDate")}</Label>
              <Select
                value={f.pattern ?? NO_PATTERN}
                onValueChange={(v) => onChange({ pattern: v === NO_PATTERN ? null : v })}
              >
                <SelectTrigger id={`${id}-pattern`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={NO_PATTERN}>{t("photos.patternNone")}</SelectItem>
                  {ALBUM_PATTERNS.map((p) => (
                    <SelectItem key={p} value={p}>
                      {t(`photos.${PATTERN_KEYS[p] ?? "patternYear"}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
          <SpacePicker
            className="sm:col-span-2"
            value={f.space as Space}
            onChange={(space) => onChange({ space })}
          />
          <p className="text-sm text-muted-foreground sm:col-span-2">
            {t("photos.example", { path: example })}
          </p>
        </div>
      )}
    </li>
  );
}

const DAY = 24 * 60 * 60 * 1000;

function FreeUp({ device }: { device: Device }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [age, setAge] = useState<"any" | "month" | "year">("month");
  const [confirm, setConfirm] = useState(false);
  // Rounded to the day so the query key stays put.
  const before = useMemo(() => {
    if (age === "any") return null;
    const d = new Date(Date.now() - (age === "month" ? 30 : 365) * DAY);
    d.setHours(0, 0, 0, 0);
    return d.toISOString();
  }, [age]);
  const freeable = useFreeable(device.id, before);
  const free = useFreeUpSpace();
  const total = freeable.data?.total ?? 0;
  return (
    <div className="grid gap-3">
      <div>
        <h3 className="font-medium">{t("phone.freeTitle")}</h3>
        <p className="mt-1 text-sm text-muted-foreground">{t("phone.freeHint")}</p>
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <div className="grid gap-2">
          <Label htmlFor={`${id}-age`}>{t("phone.olderThan")}</Label>
          <Select value={age} onValueChange={(v) => setAge(v as typeof age)}>
            <SelectTrigger id={`${id}-age`} className="w-56">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="any">{t("phone.anyAge")}</SelectItem>
              <SelectItem value="month">{t("phone.olderMonth")}</SelectItem>
              <SelectItem value="year">{t("phone.olderYear")}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <Button
          variant="secondary"
          className="rounded-full"
          disabled={total === 0 || free.isPending}
          onClick={() => setConfirm(true)}
        >
          {t("phone.free")}
        </Button>
      </div>
      <p className="text-sm text-muted-foreground">
        {total === 0
          ? t("phone.nothingToFree")
          : t("phone.freeable", {
              count: total,
              size: formatBytes(freeable.data?.total_bytes ?? 0, i18n.language),
            })}
      </p>
      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("phone.freeConfirmTitle", { count: total })}</DialogTitle>
            <DialogDescription>{t("phone.freeConfirmBody")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setConfirm(false)}>
              {t("households.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={free.isPending}
              onClick={() =>
                free.mutate(
                  {
                    deviceId: device.id,
                    localIds: (freeable.data?.items ?? []).map((i) => i.local_id),
                  },
                  {
                    onSuccess: (deleted) => {
                      setConfirm(false);
                      if (deleted.length)
                        toast.success(t("phone.freed", { count: deleted.length }));
                      else toast(t("phone.freedNone"));
                    },
                    onError: (e) => toast.error(errorMessage(e, t)),
                  },
                )
              }
            >
              {t("phone.remove")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
