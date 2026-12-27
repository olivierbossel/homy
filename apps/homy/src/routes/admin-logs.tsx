import {
  formatBytes,
  formatDate,
  type Schemas,
  useInstanceAbout,
  useInstanceHouseholds,
  useInstanceSettings,
  useUpdateInstanceSettings,
} from "@homy/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { IssuesPanel } from "@/components/issues-panel";
import { LogsPanel } from "@/components/logs-panel";
import { ReportsPanel } from "@/components/reports-panel";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";

const ALL = "all";
/** How long full detail may last, in hours. */
const HOURS = [1, 4, 24];

/** Installation → Logs: what happened on the server, and how long it is kept. */
export function AdminLogsPanel() {
  const { t } = useTranslation();
  return (
    <>
      <ReportsPanel scope="instance" />
      <IssuesPanel scope="instance" />
      <section className="panel grid max-w-5xl grid-cols-[minmax(0,1fr)] gap-6 p-(--panel-pad)">
        <div>
          <h2 className="text-lg font-medium">{t("logs.title")}</h2>
          <p className="mt-1 max-w-prose text-sm text-muted-foreground">{t("logs.instanceHint")}</p>
        </div>
        <LogsPanel scope="instance" />
      </section>
      <LogSettings />
    </>
  );
}

function LogSettings() {
  const { t, i18n } = useTranslation();
  const settings = useInstanceSettings().data;
  const about = useInstanceAbout().data;
  const update = useUpdateInstanceSettings();
  if (!settings) return null;
  const save = (body: Schemas["UpdateInstanceSettings"]) =>
    update.mutate(body, {
      onSuccess: () => toast.success(t("admin.saved")),
      onError: (err) => toast.error(errorMessage(err, t)),
    });
  return (
    <section className="panel grid max-w-5xl gap-6 p-(--panel-pad) sm:grid-cols-2">
      <div className="sm:col-span-2">
        <h2 className="text-lg font-medium">{t("logs.keeping")}</h2>
        {about && (
          <p className="mt-1 text-sm text-muted-foreground" data-testid="log-usage">
            {about.logs_since
              ? t("logs.usage", {
                  size: formatBytes(about.log_bytes, i18n.language),
                  since: formatDate(about.logs_since, i18n.language),
                })
              : t("logs.noneYet")}
          </p>
        )}
      </div>
      <NumberSetting
        id="log-days"
        label={t("logs.days")}
        hint={t("logs.daysHint")}
        value={settings.log_retention_days}
        min={1}
        max={365}
        onSave={(log_retention_days) => save({ log_retention_days })}
      />
      <NumberSetting
        id="log-size"
        label={t("logs.size")}
        hint={t("logs.sizeHint")}
        value={settings.log_max_mb}
        min={50}
        max={102_400}
        onSave={(log_max_mb) => save({ log_max_mb })}
      />
      <Detail settings={settings} save={save} />
    </section>
  );
}

function NumberSetting({
  id,
  label,
  hint,
  value,
  min,
  max,
  onSave,
}: {
  id: string;
  label: string;
  hint: string;
  value: number;
  min: number;
  max: number;
  onSave: (value: number) => void;
}) {
  const { t } = useTranslation();
  const [typed, setTyped] = useState<string | null>(null);
  const next = Number(typed ?? value);
  const valid = Number.isInteger(next) && next >= min && next <= max;
  return (
    <form
      className="grid content-start gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!valid) return;
        onSave(next);
        setTyped(null);
      }}
    >
      <Label htmlFor={id}>{label}</Label>
      <div className="flex gap-2">
        <Input
          id={id}
          type="number"
          inputMode="numeric"
          min={min}
          max={max}
          required
          aria-describedby={`${id}-hint`}
          value={typed ?? value}
          onChange={(e) => setTyped(e.target.value)}
          className="h-11 rounded-xl"
        />
        {typed !== null && next !== value && (
          <Button type="submit" className="h-11 rounded-full px-5" disabled={!valid}>
            {t("logs.save")}
          </Button>
        )}
      </div>
      <p id={`${id}-hint`} className="text-sm text-muted-foreground">
        {hint}
      </p>
    </form>
  );
}

function Detail({
  settings,
  save,
}: {
  settings: Schemas["InstanceSettings"];
  save: (body: Schemas["UpdateInstanceSettings"]) => void;
}) {
  const { t, i18n } = useTranslation();
  const households = useInstanceHouseholds().data ?? [];
  const [hours, setHours] = useState(String(HOURS[0]));
  const [household, setHousehold] = useState(ALL);
  const until = settings.log_detail_until;
  return (
    <div className="grid gap-3 sm:col-span-2">
      <div className="grid gap-1">
        <h3 className="text-sm font-medium">{t("logs.detail")}</h3>
        <p className="max-w-prose text-sm text-muted-foreground">{t("logs.detailHint")}</p>
      </div>
      {until ? (
        <div className="flex flex-wrap items-center gap-3">
          <p className="text-sm" role="status">
            {t("logs.detailUntil", {
              time: new Intl.DateTimeFormat(i18n.language, {
                dateStyle: "medium",
                timeStyle: "short",
              }).format(new Date(until)),
              household:
                households.find((h) => h.id === settings.log_detail_household)?.name ??
                t("logs.allHouseholds"),
            })}
          </p>
          <Button
            variant="outline"
            className="rounded-full"
            onClick={() => save({ log_detail_hours: 0 })}
          >
            {t("logs.detailStop")}
          </Button>
        </div>
      ) : (
        <div className="flex flex-wrap gap-2">
          <Select value={household} onValueChange={setHousehold}>
            <SelectTrigger aria-label={t("logs.detailHousehold")} className="rounded-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={ALL}>{t("logs.allHouseholds")}</SelectItem>
              {households.map((h) => (
                <SelectItem key={h.id} value={h.id}>
                  {h.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Select value={hours} onValueChange={setHours}>
            <SelectTrigger aria-label={t("logs.detailTime")} className="rounded-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {HOURS.map((h) => (
                <SelectItem key={h} value={String(h)}>
                  {t("logs.hours", { count: h })}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button
            variant="outline"
            className="rounded-full"
            onClick={() =>
              save({
                log_detail_hours: Number(hours),
                log_detail_household: household === ALL ? undefined : household,
              })
            }
          >
            {t("logs.detailStart")}
          </Button>
        </div>
      )}
    </div>
  );
}
