import {
  formatDate,
  isoDay,
  localTimeZone,
  parseQuickAdd,
  useAddShoppingItems,
  useCreateEvent,
  useDeleteEvent,
  useDeleteShoppingItem,
  useEnabledApps,
  useShoppingLists,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { CalendarPlus, ShoppingBasket } from "lucide-react";
import { type ReactNode, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { errorMessage } from "@/lib/errors";

/** What the line typed would add, said in full before Enter. */
export interface QuickAddRow {
  icon: ReactNode;
  label: string;
  hint: string;
  /** Hardly a search: it comes before what is found. */
  sure: boolean;
  run: () => void;
}

export function useQuickAdd(line: string): QuickAddRow | null {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const apps = useEnabledApps();
  const parsed = useMemo(() => parseQuickAdd(line), [line]);
  const buying = parsed?.kind === "shopping" && apps.includes("shopping");
  const list = useShoppingLists(t("shopping.defaultList"), buying).data?.[0];
  const addItems = useAddShoppingItems();
  const removeItem = useDeleteShoppingItem();
  const addEvent = useCreateEvent();
  const removeEvent = useDeleteEvent();

  const failed = (e: unknown) => toast.error(errorMessage(e, t));
  /** Say what was added, with a way to see it and one to take it back. */
  const added = (message: string, open: () => void, undo: () => Promise<unknown>) =>
    toast.success(message, {
      action: {
        label: t("palette.undo"),
        onClick: () => void undo().then(() => toast(t("palette.undone")), failed),
      },
      cancel: { label: t("itemMenu.open"), onClick: open },
    });

  if (buying && list) {
    const { text } = parsed;
    return {
      icon: <ShoppingBasket />,
      label: t("palette.addToList", { items: text }),
      hint: list.name,
      sure: true,
      run: () =>
        void addItems
          .mutateAsync({ listId: list.id, text })
          .then((r) => {
            const names = r.added.map((i) => i.name).join(", ");
            if (!names) return toast.info(t("palette.onList", { items: r.skipped.join(", ") }));
            return added(
              t("palette.added", { name: names }),
              () => void navigate({ to: "/shopping", search: { open: list.id } as never }),
              () => Promise.all(r.added.map((i) => removeItem.mutateAsync(i.id))),
            );
          })
          .catch(failed),
    };
  }
  if (parsed?.kind === "event" && apps.includes("calendar")) {
    const { title, start, end, allDay, sure } = parsed;
    const time = (d: Date) =>
      d.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" });
    const day = formatDate(start, i18n.language, {
      weekday: "short",
      day: "numeric",
      month: "short",
      year: "numeric",
    });
    return {
      icon: <CalendarPlus />,
      label: t("palette.newEvent", { title }),
      hint: allDay ? `${day} · ${t("calendar.allDay")}` : `${day} · ${time(start)} – ${time(end)}`,
      sure,
      run: () =>
        void addEvent
          .mutateAsync({
            title,
            starts_at: start.toISOString(),
            ends_at: end.toISOString(),
            all_day: allDay,
            tz: localTimeZone(),
          })
          .then((e) =>
            added(
              t("palette.added", { name: title }),
              () =>
                void navigate({
                  to: "/calendar",
                  search: { open: e.id, date: isoDay(start) } as never,
                }),
              () => removeEvent.mutateAsync(e.id),
            ),
          )
          .catch(failed),
    };
  }
  return null;
}
