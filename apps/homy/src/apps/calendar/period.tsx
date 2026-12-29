import {
  CALENDAR_VIEWS,
  type CalendarView,
  isoDay,
  type Occurrence,
  parseDay,
  shiftView,
  viewDays,
} from "@homy/core";
import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ItemActions } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useMedia } from "@/lib/media";
import { deviceStorage } from "@/platform/storage";
import { MonthView } from "./month";
import { OccurrenceRow } from "./occurrence";
import { TimeGrid, WeekList } from "./time-grid";

const VIEW_KEY = "homy.calendar.view";

/** The view this device last used; the month at first. */
export function useView(): [CalendarView, (v: CalendarView) => void] {
  const [view, setView] = useState(() => {
    const kept = deviceStorage.getItem(VIEW_KEY);
    return CALENDAR_VIEWS.find((v) => v === kept) ?? "month";
  });
  return [
    view,
    (v) => {
      deviceStorage.setItem(VIEW_KEY, v);
      setView(v);
    },
  ];
}

const TASKS_KEY = "homy.calendar.tasks";

/** Whether this device shows tasks among the events; it does at first. */
export function useShowTasks(): [boolean, (on: boolean) => void] {
  const [on, setOn] = useState(() => deviceStorage.getItem(TASKS_KEY) !== "off");
  return [
    on,
    (next) => {
      deviceStorage.setItem(TASKS_KEY, next ? "on" : "off");
      setOn(next);
    },
  ];
}

/** What the view shows, in words: a month, a week from its first to its last day, or a day. */
export function periodLabel(
  view: CalendarView,
  days: string[],
  day: string,
  locale: string,
): string {
  if (view === "month")
    return parseDay(day).toLocaleDateString(locale, { month: "long", year: "numeric" });
  const first = days[0] ?? day;
  const last = days[days.length - 1] ?? day;
  // The year only when it isn't this one.
  const thisYear = isoDay().slice(0, 4);
  const year = [first, last].every((d) => d.startsWith(thisYear)) ? undefined : "numeric";
  if (view === "week")
    return new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year }).formatRange(
      parseDay(first),
      parseDay(last),
    );
  return parseDay(day).toLocaleDateString(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year,
  });
}

/** What is on a day. */
export const onDay = (items: Occurrence[], day: string) =>
  items.filter((o) => o.date <= day && o.end_date >= day);

/** A month, a week or a day of events, with the way to the next ones. */
export function PeriodPanel({
  view,
  selected,
  onSelect,
  onView: setView,
  items,
  loading,
  onOpen,
  onAdd,
  freeActions,
}: {
  view: CalendarView;
  /** The day the view is about. */
  selected: string;
  onSelect: (day: string) => void;
  onView: (view: CalendarView) => void;
  items: Occurrence[];
  loading: boolean;
  onOpen: (o: Occurrence) => void;
  /** A new event on a day or at a time, until another; none where events can't be added. */
  onAdd?: (from: string, to?: string) => void;
  freeActions: (at: string) => ItemActions;
}) {
  const { t, i18n } = useTranslation();
  const today = isoDay();
  const days = useMemo(() => viewDays(view, selected), [view, selected]);
  // Seven columns of hours need room: a phone, or a small window beside the panel, has a list.
  const wide = useMedia("(min-width: 48rem) and (max-width: 63.99rem), (min-width: 80rem)");
  const byDay = useMemo(() => {
    const map = new Map<string, Occurrence[]>();
    for (const d of days) {
      const list = onDay(items, d);
      if (list.length > 0) map.set(d, list);
    }
    return map;
  }, [items, days]);
  const label = periodLabel(view, days, selected, i18n.language);
  const showsToday =
    view === "month" ? selected.slice(0, 7) === today.slice(0, 7) : days.includes(today);
  const showDay = (day: string) => {
    onSelect(day);
    setView("day");
  };
  return (
    <section className="panel self-start p-2 pt-3 sm:p-5" aria-labelledby="cal-period">
      <div className="mb-4 flex items-center gap-1 pl-2 sm:pl-3">
        <h2
          id="cal-period"
          aria-live="polite"
          className="min-w-0 flex-1 text-lg font-medium sm:text-xl text-balance first-letter:uppercase"
        >
          {label}
        </h2>
        {!showsToday && (
          <Button
            variant="ghost"
            className="h-(--control-sm) rounded-full px-4"
            onClick={() => onSelect(today)}
          >
            {t("calendar.today")}
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon"
          className="size-(--control-sm) rounded-full"
          onClick={() => onSelect(shiftView(view, selected, -1))}
          aria-label={t(`calendar.prev.${view}`)}
        >
          <ChevronLeft />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="size-(--control-sm) rounded-full"
          onClick={() => onSelect(shiftView(view, selected, 1))}
          aria-label={t(`calendar.next.${view}`)}
        >
          <ChevronRight />
        </Button>
      </div>
      {view === "month" ? (
        <MonthView
          days={days}
          byDay={byDay}
          selected={selected}
          onSelect={onSelect}
          onOpen={onOpen}
          onAdd={onAdd}
          dayActions={freeActions}
        />
      ) : view === "week" && !wide ? (
        <WeekList
          days={days}
          items={items}
          loading={loading}
          onOpen={onOpen}
          onDay={showDay}
          freeActions={freeActions}
        />
      ) : (
        <TimeGrid
          key={view}
          days={days}
          items={items}
          onOpen={onOpen}
          onDay={showDay}
          freeActions={freeActions}
          onAdd={onAdd}
        />
      )}
    </section>
  );
}

/** The day selected in the month, with its events in full. */
export function DayAgenda({
  day,
  items,
  loading,
  onOpen,
  onAdd,
}: {
  day: string;
  items: Occurrence[];
  loading: boolean;
  onOpen: (o: Occurrence) => void;
  /** None where events can't be added. */
  onAdd?: () => void;
}) {
  const { t, i18n } = useTranslation();
  return (
    <section className="panel flex flex-col p-(--panel-pad) lg:self-start">
      <h2 className="mb-3 px-3 text-lg font-medium first-letter:uppercase">
        {parseDay(day).toLocaleDateString(i18n.language, {
          weekday: "long",
          day: "numeric",
          month: "long",
        })}
      </h2>
      {loading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : items.length === 0 ? (
        <div className="grid gap-4 px-3 pb-2">
          <p className="text-sm text-muted-foreground">{t("calendar.empty")}</p>
          {onAdd && (
            <Button
              variant="outline"
              className="h-(--control-sm) w-fit rounded-full px-4"
              onClick={onAdd}
            >
              <Plus />
              {t("calendar.new")}
            </Button>
          )}
        </div>
      ) : (
        <ul className="grid gap-1">
          {items.map((o) => (
            <li key={o.id} className="@container">
              <OccurrenceRow o={o} onOpen={() => onOpen(o)} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
