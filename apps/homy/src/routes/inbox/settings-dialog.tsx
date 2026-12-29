import { useInboxSettings, useSetInboxSettings } from "@homy/core";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Toggle } from "@/components/settings-fields";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Legend } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Slider } from "@/components/ui/slider";
import { errorMessage } from "@/lib/errors";

/** What the threshold starts at when it is turned on. */
const FIRST = 90;

/** From which confidence my documents are accepted without me. */
export function InboxSettingsDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useTranslation();
  const saved = useInboxSettings().data;
  const save = useSetInboxSettings();
  const [from, setFrom] = useState<number | null>(null);
  useEffect(() => {
    if (saved) setFrom(saved.accept_from ?? null);
  }, [saved]);
  const keep = (accept_from: number | null) => {
    setFrom(accept_from);
    save.mutate(
      { accept_from },
      {
        onError: (e) => {
          toast.error(errorMessage(e, t));
          setFrom(saved?.accept_from ?? null);
        },
      },
    );
  };
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>{t("inbox.settingsTitle")}</DialogTitle>
          <DialogDescription>{t("inbox.settingsHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {saved ? (
            <Toggle
              label={t("inbox.auto")}
              hint={t("inbox.autoHint")}
              checked={from !== null}
              disabled={save.isPending}
              onChange={(v) => keep(v ? FIRST : null)}
            />
          ) : (
            <Skeleton className="h-12 rounded-2xl" />
          )}
          {from !== null && (
            <fieldset className="grid gap-1">
              <Legend>{t("inbox.threshold")}</Legend>
              <div className="flex items-center gap-4">
                <Slider
                  label={t("inbox.threshold")}
                  valueText={t("inbox.score", { value: from })}
                  min={5}
                  max={100}
                  step={5}
                  value={[from]}
                  onValueChange={([v]) => v && setFrom(v)}
                  onValueCommit={([v]) => v && keep(v)}
                />
                <span className="w-12 shrink-0 text-right tabular-nums" aria-hidden>
                  {t("inbox.score", { value: from })}
                </span>
              </div>
              <p className="text-xs text-muted-foreground">
                {t("inbox.thresholdHint", { value: from })}
              </p>
            </fieldset>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
