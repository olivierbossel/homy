import { useDeleteEvent } from "@homy/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { errorMessage } from "@/lib/errors";

/** Asks before an event goes, with every occurrence when it repeats. */
export function DeleteEventDialog({
  open,
  event,
  onClose,
  onDeleted,
  remove,
}: {
  open: boolean;
  event: { id: string; title: string; recurring: boolean } | undefined;
  onClose: () => void;
  onDeleted?: () => void;
  /** How a visitor deletes it; a member's way without it. */
  remove?: (id: string) => Promise<unknown>;
}) {
  const { t } = useTranslation();
  const del = useDeleteEvent();
  const [busy, setBusy] = useState(false);
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("calendar.deleteConfirm", { title: event?.title ?? "" })}</DialogTitle>
          {event?.recurring && (
            <DialogDescription>{t("calendar.deleteSeriesHint")}</DialogDescription>
          )}
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("calendar.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            disabled={busy}
            onClick={async () => {
              if (!event) return;
              setBusy(true);
              try {
                await (remove ?? del.mutateAsync)(event.id);
                onClose();
                onDeleted?.();
              } catch (e) {
                toast.error(errorMessage(e, t));
              } finally {
                setBusy(false);
              }
            }}
          >
            {t("calendar.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
