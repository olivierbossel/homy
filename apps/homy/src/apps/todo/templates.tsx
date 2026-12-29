import { type TodoList, useTodoTemplates } from "@homy/core";
import { LayoutTemplate } from "lucide-react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";

/** The templates: a click shows one on the page, its button starts a list from it. */
export function TemplatesDialog({
  open,
  onClose,
  actionsOf,
  onOpen,
  onStart,
}: {
  open: boolean;
  onClose: () => void;
  actionsOf: (l: TodoList) => ItemActions;
  onOpen: (id: string) => void;
  onStart: (l: TodoList) => void;
}) {
  const { t } = useTranslation();
  const { data } = useTodoTemplates(open);
  // Each leads somewhere else, which shows once this window is out of the way.
  const then = (go: () => void) => () => {
    onClose();
    go();
  };
  const leaving = (actions: ItemActions): ItemActions =>
    actions.map((a) => a && { ...a, onSelect: a.onSelect && then(a.onSelect) });
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("todo.templates")}</DialogTitle>
          <DialogDescription>{t("todo.templatesHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {!data ? (
            <Skeleton className="h-32 rounded-2xl" />
          ) : data.length === 0 ? (
            <p className="py-6 text-center text-muted-foreground">{t("todo.noTemplates")}</p>
          ) : (
            <ul data-arrow-nav="rows" className="-mx-2">
              {data.map((l) => {
                const actions = leaving(actionsOf(l));
                return (
                  <li key={l.id}>
                    <ItemMenu actions={actions}>
                      <div className="flex items-center gap-1 rounded-row pr-2 transition hover:bg-accent/60">
                        <button
                          type="button"
                          data-arrow-item
                          onClick={then(() => onOpen(l.id))}
                          className="flex min-h-14 min-w-0 flex-1 items-center gap-3 pl-4 text-left"
                        >
                          <LayoutTemplate
                            className="size-4 shrink-0 text-muted-foreground"
                            aria-hidden
                          />
                          <span className="truncate">{l.name}</span>
                          <SpaceMark still spaceId={l.space_id} />
                        </button>
                        <Button
                          variant="outline"
                          size="sm"
                          className="max-sm:hidden"
                          aria-label={`${t("todo.useTemplate")}: ${l.name}`}
                          onClick={then(() => onStart(l))}
                        >
                          {t("todo.useTemplate")}
                        </Button>
                        <ItemMenuButton
                          actions={actions}
                          label={t("itemMenu.actions", { name: l.name })}
                          className="size-(--control-sm) text-muted-foreground"
                        />
                      </div>
                    </ItemMenu>
                  </li>
                );
              })}
            </ul>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
