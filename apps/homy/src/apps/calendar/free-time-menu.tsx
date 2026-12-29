import {
  type Calendar,
  type CalendarView,
  parseDay,
  pastedEvent,
  useCalendars,
  useCopiedEvent,
  useCreateEvent,
  useDefaultSpace,
  useDeleteEvent,
  useMe,
  useOwnership,
  useSelectedSpaceIds,
  useSpaceOf,
  useSpaces,
  useUpdateCalendar,
} from "@homy/core";
import {
  CalendarDays,
  CalendarRange,
  ClipboardPaste,
  Ellipsis,
  Eye,
  Plus,
  SunMedium,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ItemAction, ItemActions } from "@/components/item-menu";
import { useBySpace, useSpaceName } from "@/components/spaces";
import { errorMessage } from "@/lib/errors";

/** Beyond this many, only the first space's calendars are in the menu itself. */
const MANY = 6;

/** One action per calendar, under the name of its space when there are several. */
export function useCalendarActions() {
  const bySpace = useBySpace();
  const spaceName = useSpaceName();
  return (list: Calendar[], action: (c: Calendar) => ItemAction): ItemAction[] => {
    const groups = bySpace(list);
    return groups.flatMap((g) =>
      g.list.map((c) => ({
        ...action(c),
        id: c.id,
        group: groups.length > 1 ? spaceName(g.space) : undefined,
      })),
    );
  };
}

/** The calendars the member can put events in. */
export function useWritableCalendars(): Calendar[] {
  const of = useSpaceOf();
  return (useCalendars().data ?? []).filter(
    (c) => !c.read_only && of(c.space_id).space?.role === "edit",
  );
}

/** The calendar new events start in: the default one of the space new items go to. */
export function useDefaultCalendar(): string {
  const list = useCalendars().data ?? [];
  const space = useDefaultSpace();
  const own = useOwnership();
  // Until the spaces are here every calendar looks like the Family's, and a private event would go there.
  const known = [useSpaces().data, useMe().data].every(Boolean);
  const wanted = (c: Calendar) =>
    space === "mine" || space === "family" ? own(c.space_id) === space : c.space_id === space;
  if (!known) return "";
  return (
    list.find((c) => c.is_default && wanted(c))?.id ?? list.find((c) => c.is_default)?.id ?? ""
  );
}

/** Paste the copied event on a day or at a time: at once, with a way back. */
export function usePasteAction(): (at: string) => ItemAction | false {
  const { t } = useTranslation();
  const copy = useCopiedEvent();
  const writable = useWritableCalendars();
  const fallback = useDefaultCalendar();
  const create = useCreateEvent();
  const remove = useDeleteEvent();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  return (at) => {
    if (!copy) return false;
    const { title, calendar_id } = copy.event;
    const calendar = writable.some((c) => c.id === calendar_id) ? calendar_id : fallback;
    return {
      label: t("calendar.menu.paste", { title }),
      icon: ClipboardPaste,
      disabled: create.isPending,
      onSelect: () =>
        create.mutate(pastedEvent(copy, at, calendar || undefined), {
          onSuccess: (e) =>
            toast.success(t("calendar.menu.pasted", { title }), {
              action: {
                label: t("calendar.menu.undo"),
                onClick: () => remove.mutate(e.id, { onError }),
              },
            }),
          onError,
        }),
    };
  };
}

/** What the member can start from a day, or from a time of it. */
export interface NewAt {
  /** `YYYY-MM-DD`, or `YYYY-MM-DDTHH:MM` when they pointed at a time. */
  at: string;
  calendarId?: string;
  allDay?: boolean;
}

/** The menu of free time: a time of a day (`YYYY-MM-DDTHH:MM`) or a day (`YYYY-MM-DD`). */
export function useFreeTimeActions({
  view,
  onNew,
  onView,
}: {
  view: CalendarView;
  onNew: (e: NewAt) => void;
  onView: (view: CalendarView, day: string) => void;
}): (at: string) => ItemActions {
  const { t, i18n } = useTranslation();
  const all = useCalendars().data ?? [];
  const writable = useWritableCalendars();
  const selected = useSelectedSpaceIds();
  const actionsOf = useCalendarActions();
  const paste = usePasteAction();
  const update = useUpdateCalendar();
  const inView = all.filter((c) => selected.has(c.space_id));
  // An event in a calendar that isn't shown would vanish once added.
  const visible = writable.filter((c) => selected.has(c.space_id) && !c.hidden);
  const targets = visible.length > 0 ? visible : writable;

  return (at) => {
    const day = at.slice(0, 10);
    const add = actionsOf(targets, (c) => ({
      label: t("calendar.menu.newIn", { calendar: c.name }),
      color: c.color,
      onSelect: () => onNew({ at, calendarId: c.id }),
    }));
    const first = add.length > MANY ? add.filter((a) => a.group === add[0]?.group) : add;
    const rest = add.slice(first.length);
    return [
      ...first,
      rest.length > 0 && {
        label: t("calendar.menu.moreCalendars"),
        icon: Ellipsis,
        items: rest,
      },
      {
        label: t("calendar.menu.newAllDay"),
        icon: add.length > 0 ? SunMedium : Plus,
        separated: add.length > 0,
        onSelect: () => onNew({ at: day, allDay: true }),
      },
      paste(at),
      view !== "day" && {
        label: t("calendar.openDay", {
          day: parseDay(day).toLocaleDateString(i18n.language, { dateStyle: "full" }),
        }),
        icon: CalendarDays,
        separated: true,
        onSelect: () => onView("day", day),
      },
      view !== "week" && {
        label: t("calendar.menu.showWeek"),
        icon: CalendarRange,
        separated: view === "day",
        onSelect: () => onView("week", day),
      },
      inView.length > 0 && {
        label: t("calendar.menu.showCalendars"),
        icon: Eye,
        items: actionsOf(inView, (c) => ({
          label: c.name,
          color: c.color,
          checked: !c.hidden,
          keepOpen: true,
          onSelect: () =>
            update.mutate(
              { id: c.id, hidden: !c.hidden },
              { onError: (e) => toast.error(errorMessage(e, t)) },
            ),
        })),
      },
    ];
  };
}
