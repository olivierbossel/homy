import {
  type EditableFile,
  type FileVersion,
  formatBytes,
  useFileEdit,
  useFileVersion,
  useFileVersions,
} from "@homy/core";
import { Loader2, RotateCcw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FilePreview } from "@/components/file-preview";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { useEditor } from "./store";

/** The earlier versions of a file: see what each held, and bring one back. */
export function Versions({ file, onClose }: { file: EditableFile; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const versions = useFileVersions(file);
  const { restore } = useFileEdit();
  const [picked, setPicked] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const content = useFileVersion(file, picked);
  const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });

  const back = async () => {
    if (!picked) return;
    setBusy(true);
    try {
      await restore(file, picked);
      useEditor.setState((s) => ({ restored: s.restored + 1 }));
      toast.success(t("editor.restored"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };

  const line = (v: FileVersion, now: boolean) => {
    const what = (
      <>
        <span className="flex flex-wrap items-center gap-x-2 gap-y-1 font-medium">
          <span>{date.format(new Date(v.saved_at))}</span>
          {now && <Badge variant="secondary">{t("editor.current")}</Badge>}
          {v.is_original && <Badge variant="secondary">{t("editor.original")}</Badge>}
        </span>
        <span className="text-muted-foreground">
          {[v.saved_by, formatBytes(v.size, i18n.language)].filter(Boolean).join(" · ")}
        </span>
      </>
    );
    const look = "grid w-full gap-0.5 rounded-(--row-radius) px-3 py-2.5 text-left text-sm";
    return (
      <li key={v.id}>
        {now ? (
          <div className={look}>{what}</div>
        ) : (
          <button
            type="button"
            aria-pressed={picked === v.id}
            onClick={() => setPicked(v.id)}
            className={cn(
              look,
              "focus-inset transition-colors hover:bg-accent",
              picked === v.id && "bg-accent",
            )}
          >
            {what}
          </button>
        )}
      </li>
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="3xl" data-testid="file-versions">
        <DialogHeader>
          <DialogTitle className="truncate pr-6 leading-normal">
            {t("editor.versionsTitle", { name: file.name })}
          </DialogTitle>
          <DialogDescription>{t("editor.versionsHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {versions.isError ? (
            <p role="alert">{errorMessage(versions.error, t)}</p>
          ) : !versions.data ? (
            <Skeleton className="h-40 rounded-2xl" />
          ) : (
            <div className="grid items-start gap-4 sm:grid-cols-[15rem_minmax(0,1fr)]">
              <ul className="grid gap-1" data-arrow-nav="rows">
                {line(versions.data.current, true)}
                {versions.data.earlier.map((v) => line(v, false))}
              </ul>
              {!versions.data.earlier.length || !picked ? (
                <p className="rounded-2xl bg-secondary p-6 text-center text-muted-foreground">
                  {versions.data.earlier.length ? t("editor.pick") : t("editor.noVersions")}
                </p>
              ) : content.isError ? (
                <p role="alert" className="rounded-2xl bg-secondary p-6 text-center">
                  {errorMessage(content.error, t)}
                </p>
              ) : (
                <FilePreview
                  blob={content.data}
                  mime={content.data?.type || file.mime}
                  name={file.name}
                  className="max-h-[50dvh]"
                />
              )}
            </div>
          )}
        </DialogBody>
        <DialogActions>
          <Button className="rounded-full" disabled={!picked || busy} onClick={() => void back()}>
            {busy ? <Loader2 className="animate-spin" /> : <RotateCcw />}
            {t("editor.restore")}
          </Button>
        </DialogActions>
      </DialogContent>
    </Dialog>
  );
}
