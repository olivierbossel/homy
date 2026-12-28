import { isAllDay, isoDay, type Occurrence, parseDay } from "@homy/core";
import { CalendarDays, Plus } from "lucide-react";
import { type SyntheticEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { ColorSquare, colorStyle } from "@/components/color-picker";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { SpaceIcon } from "@/components/space-look";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { DayNumber, kindIcon, timeOf, useOccurrenceActions, useWhere } from "./occurrence";

type DayActions = {
  onOpen: (o: Occurrence) => void;
  /** Show the day alone. */
  onDay: (day: string) => void;
  onAdd: (day: string) => void;
};

/** Six weeks on one quiet surface: hairlines between the weeks, and the days carry the rest. */
export function MonthView({
  days,
  byDay,
  selected,
  onSelect,
  ...on
}: {
  days: string[];
  byDay: Map<string, Occurrence[]>;
  selected: string;
  onSelect: (day: string) => void;
} & DayActions) {
  const { i18n } = useTranslation();
  const today = isoDay();
  return (
    <div>
      <div aria-hidden className="grid grid-cols-7 text-xs text-muted-foreground">
        {days.slice(0, 7).map((d) => (
          <div
            key={d}
            className="truncate pb-2 text-center first-letter:uppercase sm:px-3 sm:text-left"
          >
            {parseDay(d).toLocaleDateString(i18n.language, { weekday: "short" })}
          </div>
        ))}
      </div>
      <div className="grid grid-cols-7" data-arrow-nav>
        {days.map((d) => (
          <div key={d} className="min-w-0 border-t border-border/60 py-0.5">
            <DayCell
              day={d}
              inMonth={d.slice(0, 7) === selected.slice(0, 7)}
              isToday={d === today}
              isSelected={d === selected}
              items={byDay.get(d) ?? []}
              onSelect={() => onSelect(d)}
              {...on}
            />
          </div>
        ))}
      </div>
    </div>
  );
}

function DayCell({
  day,
  inMonth,
  isToday,
  isSelected,
  items,
  onSelect,
  onOpen,
  onDay,
  onAdd,
}: {
  day: string;
  inMonth: boolean;
  isToday: boolean;
  isSelected: boolean;
  items: Occurrence[];
  onSelect: () => void;
} & DayActions) {
  const { t, i18n } = useTranslation();
  const where = useWhere();
  const menu = useOccurrenceActions();
  // The day is one button, with one menu: the item's where the pointer is on one, else the day's.
  const [pointed, setPointed] = useState<Occurrence | null>(null);
  const label = parseDay(day).toLocaleDateString(i18n.language, { dateStyle: "full" });
  const point = (e: SyntheticEvent) => {
    const id = (e.target as Element).closest<HTMLElement>("[data-occurrence]")?.dataset.occurrence;
    setPointed(items.find((o) => o.id === id) ?? null);
  };
  const actions: ItemActions = pointed
    ? menu.actions(pointed, () => onOpen(pointed))
    : [
        { label: t("calendar.new"), icon: Plus, onSelect: () => onAdd(day) },
        {
          label: t("calendar.openDay", { day: label }),
          icon: CalendarDays,
          onSelect: () => onDay(day),
        },
      ];
  const cell = (
    <button
      type="button"
      data-arrow-item
      onClick={onSelect}
      onPointerDownCapture={point}
      onContextMenuCapture={point}
      aria-label={label}
      aria-pressed={isSelected}
      className={cn(
        "focus-inset flex size-full min-h-16 flex-col items-stretch gap-1 rounded-row p-1 text-left transition-colors hover:bg-accent/60 sm:min-h-29 sm:p-1.5",
        isSelected && "bg-accent/70 hover:bg-accent",
      )}
    >
      <DayNumber
        day={day}
        isToday={isToday}
        className={cn("max-sm:self-center", !inMonth && !isToday && "text-muted-foreground")}
      />
      {/* Phones: one dot per item. */}
      {items.length > 0 && (
        <span className="flex flex-wrap justify-center gap-0.5 px-1 sm:hidden" aria-hidden>
          {items.slice(0, 4).map((o) => (
            <span
              key={o.id}
              style={colorStyle(o.color)}
              className={cn(
                "size-1.5",
                o.kind === "event" ? "rounded-[2px] bg-(--cal-edge)" : "rounded-full",
                o.kind === "cancel_by" && "bg-warning",
                o.kind !== "event" && o.kind !== "cancel_by" && "bg-muted-foreground",
              )}
            />
          ))}
        </span>
      )}
      <span className={cn("hidden min-w-0 flex-col gap-0.5 sm:flex", !inMonth && "opacity-60")}>
        {items.slice(0, 3).map((o) => {
          const at = where(o);
          const event = o.kind === "event";
          const filled = event && isAllDay(o);
          return (
            <Tooltip key={o.id}>
              <TooltipTrigger asChild>
                <span
                  data-occurrence={o.id}
                  style={colorStyle(o.color)}
                  className={cn(
                    "@container flex min-w-0 items-center gap-1.5 rounded-[0.25rem] px-1.5 py-0.5 text-[0.8125rem] leading-snug",
                    // Only what fills the day fills its line; the rest is a word with its color.
                    filled && "bg-(--cal-bg)",
                    !event && "text-muted-foreground",
                  )}
                >
                  {kindIcon(o.kind)}
                  {event && !filled && (
                    <ColorSquare color={o.color ?? ""} className="size-1.5 rounded-[2px]" />
                  )}
                  {event && !filled && (
                    // A narrow day keeps the title: the time is in the day's own list.
                    <span className="hidden shrink-0 text-muted-foreground tabular-nums @[8rem]:inline">
                      {timeOf(o.starts_at, i18n.language)}
                    </span>
                  )}
                  <span className="min-w-0 flex-1 truncate">{o.title}</span>
                  <SpaceIcon space={at.space} className="size-3" />
                </span>
              </TooltipTrigger>
              <TooltipContent>{at.words}</TooltipContent>
            </Tooltip>
          );
        })}
        {items.length > 3 && (
          <span className="px-1.5 text-[0.8125rem] text-muted-foreground">
            {t("calendar.more", { count: items.length - 3 })}
          </span>
        )}
      </span>
    </button>
  );
  return (
    <>
      <ItemMenu actions={actions}>{cell}</ItemMenu>
      {menu.dialog}
    </>
  );
}
