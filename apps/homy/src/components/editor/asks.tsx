import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

/** The browser asks before the tab closes with changes in it. */
export function useKeepTab(dirty: boolean) {
  useEffect(() => {
    if (!dirty) return;
    const on = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", on);
    return () => window.removeEventListener("beforeunload", on);
  }, [dirty]);
}

/** Closing an editor with changes that aren't saved. */
export function LeaveDialog({
  name,
  open,
  onStay,
  onLeave,
}: {
  name: string;
  open: boolean;
  onStay: () => void;
  onLeave: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onStay()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("editor.leaveTitle")}</DialogTitle>
          <DialogDescription>{t("editor.leaveBody", { name })}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onStay}>
            {t("editor.stay")}
          </Button>
          <Button variant="destructive" className="rounded-full" onClick={onLeave}>
            {t("editor.leave")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Someone else saved the file since it was opened. */
export function ChangedDialog({
  name,
  open,
  busy,
  onStay,
  onReload,
  onCopy,
}: {
  name: string;
  open: boolean;
  busy: boolean;
  onStay: () => void;
  onReload: () => void;
  /** Unset: it can't be saved as another file. */
  onCopy?: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onStay()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("editor.changedTitle")}</DialogTitle>
          <DialogDescription>
            {t(onCopy ? "editor.changedBody" : "editor.changedBodyOnly", { name })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" disabled={busy} onClick={onReload}>
            {t("editor.reload")}
          </Button>
          {onCopy && (
            <Button className="rounded-full" disabled={busy} onClick={onCopy}>
              {t("editor.saveCopy")}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
