import {
  type AiCapability,
  type AiOption,
  type AiSettings,
  aiChoices,
  formatBytes,
  LANGUAGE_USES,
  modelGroups,
  modelUsable,
  readingSeconds,
  useSetAiCapability,
} from "@homy/core";
import { Loader2 } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { HardwareNote, ModelCompare, ModelRatings, useModelAdvice } from "@/components/model-guide";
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
import { Label } from "@/components/ui/label";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { errorMessage } from "@/lib/errors";

/** Choose the model of this server for one use, with what suits its hardware and what Homy's tests
 * found. */
export function ModelPicker({
  capability,
  data,
  isAdmin,
  onAddProvider,
  onClose,
}: {
  capability: AiCapability;
  data: AiSettings;
  isAdmin: boolean;
  /** Use Ollama or another server at home instead. */
  onAddProvider: () => void;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const byLanguage = LANGUAGE_USES.includes(capability);
  const set = useSetAiCapability();
  const [saving, setSaving] = useState(false);
  const state = data.capabilities.find((c) => c.capability === capability);
  const { local, current } = state ? aiChoices(data, state) : { local: [], current: null };
  const usable = (o: AiOption) => modelUsable(o, current, isAdmin);
  const [key, setKey] = useState(
    () => local.find((o) => o.key === current)?.key ?? local.find(usable)?.key ?? "",
  );
  const [comparing, setComparing] = useState(false);
  const [others, setOthers] = useState(false);
  const chosen = local.find((o) => o.key === key);
  // The other uses this model could do too, so that a single one is in memory.
  const more =
    byLanguage && chosen?.model
      ? LANGUAGE_USES.filter((c) => {
          const s = data.capabilities.find((x) => x.capability === c);
          return c !== capability && s && aiChoices(data, s).current !== chosen.key;
        })
      : [];
  const fits = local.some((o) => o.model?.language && o.model.language.fit !== "too_big");
  const group = modelGroups(local.flatMap((o) => (o.model ? [o.model] : [])))[0];
  const gb = (bytes: number) => formatBytes(bytes, i18n.language);

  const save = async () => {
    if (!chosen) return;
    setSaving(true);
    try {
      for (const c of [capability, ...(others ? more : [])])
        await set.mutateAsync({ capability: c, ...chosen.choice });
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
      <DialogContent
        className="sm:max-w-xl"
        // Just after the comparison opens, Radix still sends Escape here: it closes that one first.
        onEscapeKeyDown={(e) => {
          if (!comparing) return;
          e.preventDefault();
          setComparing(false);
        }}
      >
        <DialogHeader>
          <DialogTitle id={id}>
            {t("ai.language.title", { use: t(`ai.capabilities.${capability}`) })}
          </DialogTitle>
          <DialogDescription>
            {t(byLanguage ? "ai.language.hint" : "ai.language.hintOther")}
          </DialogDescription>
        </DialogHeader>
        <div className="-mx-2 grid max-h-[50dvh] grid-cols-[minmax(0,1fr)] gap-4 overflow-y-auto px-2 py-1">
          {byLanguage && (
            <HardwareNote hardware={data.hardware}>
              {data.hardware.unsupported ? (
                <p className="text-muted-foreground">
                  {t("ai.language.unsupported", { why: data.hardware.unsupported })}
                </p>
              ) : (
                !fits && <p className="text-muted-foreground">{t("ai.language.nothingFits")}</p>
              )}
            </HardwareNote>
          )}
          {group && (
            <div className="justify-self-end empty:hidden">
              <ModelCompare
                group={group.id}
                models={group.models}
                open={comparing}
                onOpenChange={setComparing}
              />
            </div>
          )}
          <ToggleGroup
            type="single"
            variant="outline"
            orientation="vertical"
            value={key}
            onValueChange={(v) => v && setKey(v)}
            aria-labelledby={id}
            className="grid w-full grid-cols-[minmax(0,1fr)] gap-2"
          >
            {local.map((o) => (
              <ToggleGroupItem
                key={o.key}
                value={o.key}
                disabled={!usable(o)}
                aria-label={o.model?.name ?? o.service?.name ?? o.service?.model}
                aria-describedby={`${id}-${o.key}`}
                className="grid h-auto w-full grid-cols-[minmax(0,1fr)] justify-items-start gap-1.5 rounded-xl p-4 text-left font-normal whitespace-normal"
              >
                <ModelCard option={o} capability={capability} id={`${id}-${o.key}`} bytes={gb} />
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          {!isAdmin && local.some((o) => o.model && !usable(o)) && (
            <p className="text-sm text-muted-foreground">{t("ai.noLocalModelMember")}</p>
          )}
          {byLanguage && (
            <Button
              variant="link"
              className="h-auto justify-self-start p-0 whitespace-normal"
              onClick={onAddProvider}
            >
              {t("ai.language.addOwn")}
            </Button>
          )}
        </div>
        {more.length > 0 && (
          <div className="flex items-start gap-3">
            <Checkbox
              id={`${id}-others`}
              className="mt-0.5"
              checked={others}
              onCheckedChange={(on) => setOthers(on === true)}
              aria-describedby={`${id}-others-hint`}
            />
            <div className="min-w-0">
              <Label variant="choice" htmlFor={`${id}-others`}>
                {t("ai.language.others")}
              </Label>
              <p id={`${id}-others-hint`} className="mt-1 text-sm text-muted-foreground">
                {t("ai.language.othersHint", {
                  uses: new Intl.ListFormat(i18n.language).format(
                    more.map((c) => t(`ai.capabilities.${c}`)),
                  ),
                })}
              </p>
            </div>
          </div>
        )}
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("ai.cancel")}
          </Button>
          <Button className="rounded-full px-6" disabled={saving || !chosen} onClick={save}>
            {saving && <Loader2 className="animate-spin" />}
            {chosen?.model && !["ready", "downloading"].includes(chosen.model.status)
              ? t("ai.language.download", { size: gb(chosen.model.size) })
              : t("ai.language.use")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Spans only: it sits in a button. */
function ModelCard({
  option: { model, service },
  capability,
  id,
  bytes,
}: {
  option: AiOption;
  capability: AiCapability;
  id: string;
  bytes: (n: number) => string;
}) {
  const { t } = useTranslation();
  const advice = useModelAdvice();
  if (!model)
    return (
      <>
        <span className="font-medium">{service?.name ?? service?.model}</span>
        <span id={id} className="text-muted-foreground">
          {service?.model} · {t("ai.language.ownService")}
        </span>
      </>
    );
  const l = model.language;
  const about = advice(model.id);
  const seconds = l && readingSeconds(l);
  const facts = [
    model.status === "ready"
      ? t("ai.language.here")
      : model.status === "downloading"
        ? t("ai.language.onItsWay")
        : t("models.size", { size: bytes(model.size) }),
    l && t("ai.language.uses", { size: bytes(l.memory) }),
    l && (l.pictures ? t("ai.language.pictures") : t("ai.language.noPictures")),
    seconds && t("ai.language.speed", { count: seconds }),
  ].filter(Boolean);
  return (
    <>
      <span className="flex w-full flex-wrap items-center gap-2">
        <span className="font-medium">{model.name}</span>
        {l && (
          <Badge
            variant={l.fit === "recommended" ? "default" : "secondary"}
            className="rounded-full"
          >
            {t(`ai.language.fit.${l.fit}`, { size: bytes(l.needs) })}
          </Badge>
        )}
        {model.default_for.length > 0 && (
          <Badge className="rounded-full">{t("models.byDefault")}</Badge>
        )}
        {!model.commercial_use && (
          <Badge variant="outline" className="rounded-full">
            {t("models.nonCommercial")}
          </Badge>
        )}
      </span>
      <span id={id} className="grid gap-1.5">
        {about && <span>{about}</span>}
        <ModelRatings model={model} capability={capability} />
        <span className="text-muted-foreground tabular-nums">{facts.join(" · ")}</span>
      </span>
    </>
  );
}
