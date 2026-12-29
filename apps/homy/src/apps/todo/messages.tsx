import { useSetTodoMessages, useTodoMessages } from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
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
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";

/** Whether the member's chats hear of their tasks. */
export function MessagesDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { data } = useTodoMessages(open);
  const set = useSetTodoMessages();
  const problem = data
    ? !data.channels_allowed
      ? t("todo.messages.notAllowed")
      : data.linked_chats === 0
        ? t("todo.messages.noChat")
        : null
    : null;
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("todo.messages.title")}</DialogTitle>
          <DialogDescription>{t("todo.messages.hint")}</DialogDescription>
        </DialogHeader>
        {data ? (
          <Label variant="choice">
            <Switch
              checked={set.isPending ? set.variables : data.on}
              disabled={set.isPending}
              onCheckedChange={(on) =>
                set.mutate(on, { onError: (e) => toast.error(errorMessage(e, t)) })
              }
            />
            {t("todo.messages.on")}
          </Label>
        ) : (
          <Skeleton className="h-12 rounded-2xl" />
        )}
        {problem && <p className="text-sm text-muted-foreground">{problem}</p>}
        <DialogFooter>
          {data?.channels_allowed && data.linked_chats === 0 && (
            <Button
              variant="ghost"
              onClick={() =>
                void navigate({ to: "/settings/$section", params: { section: "messaging" } })
              }
            >
              {t("todo.messages.link")}
            </Button>
          )}
          <Button onClick={onClose}>{t("todo.close")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
