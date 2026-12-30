import {
  type EachResult,
  NOTHING_PICKED,
  type Picked,
  type SelectHow,
  selectItems,
} from "@homy/core";
import { ListChecks, MoreHorizontal, X } from "lucide-react";
import { type ReactNode, type RefObject, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  DropdownItems,
  type ItemAction,
  type ItemActions,
  shownActions,
} from "@/components/item-menu";
import { SelectionBar } from "@/components/selection-bar";
import type { Picking } from "@/components/share/picking";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { errorMessage } from "@/lib/errors";
import { useMedia } from "@/lib/media";

/** Whether rows are being picked, which the header, the filters and the list all show. */
export interface Selecting {
  on: boolean;
  set: (on: boolean) => void;
  /** The button that starts and stops it: the focus goes back there. */
  button: RefObject<HTMLButtonElement | null>;
}

/**
 * The rows picked in a list. `order`: the keys of those that can be, as shown. `scope` tells one
 * list from another: with other filters the selection starts again.
 */
export function usePicked(selecting: Selecting, order: string[], scope: string) {
  const { on, set, button } = selecting;
  const [state, setState] = useState<Picked>(NOTHING_PICKED);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another list, another selection
  useEffect(() => setState(NOTHING_PICKED), [scope]);
  useEffect(() => {
    if (!on) setState(NOTHING_PICKED);
  }, [on]);
  // A row that left the list isn't picked any more.
  const keys = useMemo(() => {
    const picked = new Set(state.selected);
    return new Set(order.filter((k) => picked.has(k)));
  }, [order, state]);

  const pick = (key: string, how: SelectHow) => {
    set(true);
    setState((s) => selectItems(order, s, key, how));
  };
  const pickAll = (all: string[]) => setState({ selected: all, anchor: null, ranged: [] });
  return {
    keys,
    pickAll,
    of: (key: string): Picking => ({
      selecting: on,
      checked: on && keys.has(key),
      disabled: !order.includes(key),
      pick: (how) => pick(key, how),
    }),
    /** Something was done with them: those it failed for stay picked. */
    settle: (failed: string[]) => {
      if (failed.length) return pickAll(failed);
      set(false);
      button.current?.focus({ preventScroll: true });
    },
  };
}

/** Say what became of several rows, in one message. */
export function useReport() {
  const { t } = useTranslation();
  return (
    { done, failed }: Pick<EachResult<unknown, unknown>, "done" | "failed">,
    said: string,
    more: { note?: string; undo?: () => void } = {},
  ) => {
    const action = more.undo && { label: t("shared.undo"), onClick: more.undo };
    const [first] = failed;
    if (!first) return void toast.success(said, { description: more.note, action });
    toast.error(t("shared.manyFailed", { count: failed.length }), {
      description: [errorMessage(first.error, t), done.length > 0 && said, more.note]
        .filter(Boolean)
        .join(" "),
      action,
    });
  };
}

export function SelectButton({ selecting, disabled }: { selecting: Selecting; disabled: boolean }) {
  const { t } = useTranslation();
  const { on, set, button } = selecting;
  return (
    <Button
      ref={button}
      variant={on ? "secondary" : "ghost"}
      aria-pressed={on}
      className="ml-auto"
      disabled={disabled && !on}
      onClick={() => set(!on)}
    >
      {on ? <X /> : <ListChecks />}
      {t(on ? "shared.cancel" : "shared.select")}
    </Button>
  );
}

/** `short`: its name on a phone, where the full one stays its accessible name. */
export type PickedAction = ItemAction & { short?: string };

/** How many are picked and what to do with them. A phone has room for one action, then "…". */
export function PickedBar({
  selecting,
  count,
  busy,
  actions,
}: {
  selecting: Selecting;
  count: number;
  busy: boolean;
  actions: ItemActions;
}) {
  const { t } = useTranslation();
  const wide = useMedia("(min-width: 64rem)");
  const all: PickedAction[] = shownActions(actions);
  // "Select all" is the first one: the only one while nothing is picked.
  const first = all[1] ?? all[0];
  const shown = wide ? all : all.filter((a) => a === first);
  const rest = all.filter((a) => !shown.includes(a));
  return (
    <SelectionBar label={selecting.on ? t("shared.selected", { count }) : null}>
      {shown.map((a) => (
        <Button
          key={a.label}
          variant={a.destructive ? "destructive-ghost" : "ghost"}
          className="h-(--control-sm) min-w-0 shrink rounded-full px-2 lg:px-4"
          aria-label={a.label}
          disabled={busy}
          onClick={a.onSelect}
        >
          {a.icon && <a.icon />}
          <span className="truncate">{(!wide && a.short) || a.label}</span>
        </Button>
      ))}
      {rest.length > 0 && (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="ghost"
              size="icon-sm"
              className="size-(--control-sm) shrink-0"
              aria-label={t("shared.moreActions")}
              disabled={busy}
            >
              <MoreHorizontal />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownItems actions={rest} />
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </SelectionBar>
  );
}

/** Ask before what can't be undone. */
export function ConfirmMany({
  title,
  body,
  action,
  onConfirm,
  onClose,
}: {
  title: string;
  body: string;
  action: ReactNode;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>{body}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("shared.cancel")}
          </Button>
          <Button
            variant="destructive"
            onClick={() => {
              onClose();
              onConfirm();
            }}
          >
            {action}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
