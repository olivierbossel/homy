import {
  isAllDay,
  isoDay,
  layoutAllDay,
  layoutDay,
  type Occurrence,
  parseDay,
  type TimedItem,
} from "@homy/core";
import { Plus } from "lucide-react";
import { type CSSProperties, type MouseEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { colorStyle } from "@/components/color-picker";
import { SpaceIcon } from "@/components/space-look";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { DayNumber, kindIcon, OccurrenceMenu, OccurrenceRow, timeOf, useWhere } from "./occurrence";

const HOURS = Array.from({ length: 24 }, (_, i) => i);
/** The hour at the top when the hours open: earlier ones are a scroll away. */
const MORNING = 7;

type ViewProps = {
  days: string[];
  items: Occurrence[];
  onOpen: (o: Occurrence) => void;
  /** Show one day of the week alone. */
  onDay: (day: string) => void;
};

const longDay = (day: string, locale: string) =>
  parseDay(day).toLocaleDateString(locale, { dateStyle: "full" });

const clock = (minutes: number) =>
  `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;

function minutesNow(): number {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
}

/** Minutes since midnight, kept up to date. */
function useMinutes(): number {
  const [minutes, setMinutes] = useState(minutesNow);
  useEffect(() => {
    const id = setInterval(() => setMinutes(minutesNow()), 30_000);
    return () => clearInterval(id);
  }, []);
  return minutes;
}

/** One day or a week over the hours: all-day items on top, the rest where it happens. */
export function TimeGrid({
  days,
  items,
  onOpen,
  onDay,
  onAdd,
}: ViewProps & {
  /** Add an event on a day, at a time (`HH:MM`) when the member pointed at one. */
  onAdd: (day: string, time?: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const now = useMinutes();
  const today = isoDay();
  const pane = useRef<HTMLDivElement>(null);
  const hours = useRef<HTMLDivElement>(null);
  // Open on the morning, or on the hours around now once the day is well under way.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when it opens; then it stays put
  useEffect(() => {
    if (!pane.current || !hours.current) return;
    const first = days.includes(today) ? Math.max(MORNING, Math.floor(now / 60) - 4) : MORNING;
    pane.current.scrollTop = (hours.current.offsetHeight / 24) * (first - 0.25);
  }, []);

  const columns: CSSProperties = {
    gridTemplateColumns: `3.25rem repeat(${days.length}, minmax(0, 1fr))`,
  };
  const spans = layoutAllDay(items, days);
  const week = days.length > 1;
  return (
    <div
      // As tall as the window leaves it, down to the Ask bar; the hours take what the top leaves.
      className="flex h-[max(30rem,calc(100dvh-20.5rem))] flex-col [--hour:4rem] pointer-coarse:[--hour:5rem]"
      data-testid="time-grid"
    >
      {/* The same gutter as the hours below, so the columns line up. */}
      <div className="shrink-0 overflow-hidden border-b border-border/60 pb-2 [scrollbar-gutter:stable]">
        {week && (
          <div className="grid" style={columns}>
            <span />
            {days.map((d) => (
              <DayHeading key={d} day={d} onDay={onDay} className="mx-auto" />
            ))}
          </div>
        )}
        {spans.length > 0 && (
          <div className="grid gap-y-1 pt-1" style={columns}>
            <span className="row-start-1 self-center pr-2 text-right text-[0.75rem] leading-tight text-muted-foreground">
              {t("calendar.allDay")}
            </span>
            {spans.map((s) => (
              <div
                key={s.item.id}
                className="min-w-0 px-0.5"
                style={{ gridColumn: `${s.from + 2} / span ${s.span}`, gridRow: s.row + 1 }}
              >
                <Block o={s.item} onOpen={() => onOpen(s.item)} className="h-(--control-xs) w-full">
                  {kindIcon(s.item.kind)}
                  <span className="truncate">{s.item.title}</span>
                  <Space o={s.item} />
                </Block>
              </div>
            ))}
          </div>
        )}
      </div>

      <div ref={pane} className="min-h-64 flex-1 overflow-y-auto [scrollbar-gutter:stable]">
        <div ref={hours} className="relative grid h-[calc(var(--hour)*24)]" style={columns}>
          <div
            aria-hidden
            className="pointer-events-none absolute inset-y-0 right-0 left-13 bg-[repeating-linear-gradient(to_bottom,var(--border)_0_1px,transparent_1px_var(--hour))] opacity-60"
          />
          <div aria-hidden className="relative">
            {HOURS.slice(1).map((h) => (
              <span
                key={h}
                className="absolute right-2 -translate-y-1/2 text-[0.75rem] whitespace-nowrap text-muted-foreground tabular-nums"
                style={{ top: `calc(var(--hour) * ${h})` }}
              >
                {new Date(2000, 0, 1, h).toLocaleTimeString(i18n.language, { hour: "numeric" })}
              </span>
            ))}
          </div>
          {days.map((d) => (
            <DayColumn
              key={d}
              day={d}
              items={items}
              now={d === today ? now : null}
              tinted={week && d === today}
              onOpen={onOpen}
              onAdd={onAdd}
            />
          ))}
        </div>
      </div>
    </div>
  );
}

/** A day of the week, which opens that day alone. */
function DayHeading({
  day,
  onDay,
  className,
}: {
  day: string;
  onDay: (day: string) => void;
  className?: string;
}) {
  const { t, i18n } = useTranslation();
  return (
    <button
      type="button"
      onClick={() => onDay(day)}
      aria-label={t("calendar.openDay", { day: longDay(day, i18n.language) })}
      className={cn(
        "focus-inset grid min-w-(--control-sm) justify-items-center gap-0.5 rounded-xl p-1.5 transition-colors hover:bg-accent/60",
        className,
      )}
    >
      <span className="text-xs text-muted-foreground first-letter:uppercase">
        {parseDay(day).toLocaleDateString(i18n.language, { weekday: "short" })}
      </span>
      <DayNumber day={day} isToday={day === isoDay()} />
    </button>
  );
}

function DayColumn({
  day,
  items,
  now,
  tinted,
  onOpen,
  onAdd,
}: {
  day: string;
  items: Occurrence[];
  now: number | null;
  tinted: boolean;
  onOpen: (o: Occurrence) => void;
  onAdd: (day: string, time?: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const [slot, setSlot] = useState(9 * 60);
  /** The half hour under the pointer. */
  const slotAt = (e: MouseEvent<HTMLElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const half = Math.floor(((e.clientY - box.top) / box.height) * 48);
    return Math.min(Math.max(half, 0), 47) * 30;
  };
  return (
    <div className={cn("relative min-w-0", tinted && "bg-accent/40")}>
      {/* The free time of the day is one button: a click says when, the keyboard starts at 9. */}
      <button
        type="button"
        aria-label={t("calendar.newOn", { day: longDay(day, i18n.language) })}
        onPointerMove={(e) => setSlot(slotAt(e))}
        onClick={(e) => onAdd(day, e.detail === 0 ? undefined : clock(slotAt(e)))}
        className="group focus-inset absolute inset-0"
      >
        <span
          aria-hidden
          className="absolute inset-x-0.5 hidden h-[calc(var(--hour)/2)] items-center gap-1 rounded-[0.4375rem] bg-accent px-1.5 text-[0.75rem] text-muted-foreground tabular-nums pointer-fine:group-hover:flex"
          style={{ top: `calc(var(--hour) * ${slot / 60})` }}
        >
          <Plus className="size-3.5 shrink-0" />
          <span className="truncate">
            {new Date(2000, 0, 1, 0, slot).toLocaleTimeString(i18n.language, {
              hour: "2-digit",
              minute: "2-digit",
            })}
          </span>
        </span>
      </button>
      {layoutDay(items, day).map((p) => (
        <TimedBlock key={p.item.id} p={p} onOpen={() => onOpen(p.item)} />
      ))}
      {now != null && (
        <span
          aria-hidden
          data-testid="now"
          className="pointer-events-none absolute inset-x-0 z-10 h-px bg-foreground/70 before:absolute before:-top-[3px] before:-left-[3px] before:size-[7px] before:rounded-full before:bg-foreground"
          style={{ top: `calc(var(--hour) * ${now / 60})` }}
        />
      )}
    </div>
  );
}

function TimedBlock({ p, onOpen }: { p: TimedItem; onOpen: () => void }) {
  const { i18n } = useTranslation();
  const o = p.item;
  const short = p.end - p.start < 60;
  const from = timeOf(o.starts_at, i18n.language);
  const to = timeOf(o.ends_at, i18n.language);
  return (
    <div
      className="absolute p-0.5"
      style={{
        top: `calc(var(--hour) * ${p.start / 60})`,
        height: `calc(var(--hour) * ${(p.end - p.start) / 60})`,
        left: `${(p.lane / p.lanes) * 100}%`,
        width: `${100 / p.lanes}%`,
      }}
    >
      <Block
        o={o}
        onOpen={onOpen}
        // The hit area reaches the whole half hour, margins included.
        className={cn(
          "size-full after:absolute after:-inset-0.5 after:content-['']",
          !short && "flex-col items-stretch justify-start gap-0 py-1.5",
        )}
      >
        <span className="flex min-w-0 items-center gap-1.5">
          <span
            className={cn("min-w-0 font-medium", short ? "truncate" : "line-clamp-2 break-normal")}
          >
            {o.title}
          </span>
          {short && <Space o={o} />}
        </span>
        {/* A narrow block keeps its title: its place says the time. */}
        <span className="hidden truncate text-foreground/70 tabular-nums @[6rem]:block">
          {from}
          {!short && <span className="hidden @[10rem]:inline"> – {to}</span>}
        </span>
        {p.end - p.start >= 90 && o.location && (
          <span className="hidden truncate text-foreground/70 @[6rem]:block">{o.location}</span>
        )}
        {!short && (
          <span className="absolute right-1.5 bottom-1.5">
            <Space o={o} />
          </span>
        )}
      </Block>
    </div>
  );
}

/** The space of an item that isn't the member's own, in its block's ink. */
function Space({ o }: { o: Occurrence }) {
  const { space } = useWhere()(o);
  if (!space) return null;
  return <SpaceIcon space={space} className="size-3 shrink-0 text-foreground/70" />;
}

/** An item as a block in its calendar's color, or in grey when it comes from another app. */
function Block({
  o,
  onOpen,
  className,
  children,
}: {
  o: Occurrence;
  onOpen: () => void;
  className?: string;
  children: React.ReactNode;
}) {
  const { i18n } = useTranslation();
  const { words } = useWhere()(o);
  const time =
    !isAllDay(o) && `${timeOf(o.starts_at, i18n.language)} – ${timeOf(o.ends_at, i18n.language)}`;
  const label = [words, time].filter(Boolean).join(" · ");
  return (
    <Tooltip>
      <OccurrenceMenu o={o} onOpen={onOpen}>
        <TooltipTrigger asChild>
          <button
            type="button"
            data-compact
            aria-label={label}
            onClick={onOpen}
            style={colorStyle(o.color)}
            className={cn(
              "focus-inset @container relative flex min-w-0 items-center gap-1.5 rounded-[0.4375rem] px-1.5 text-left text-[0.8125rem] leading-snug transition-colors",
              o.kind === "event"
                ? "bg-(--cal-bg) hover:bg-[color-mix(in_oklch,var(--cal-bg),var(--cal-ink)_14%)]"
                : "bg-secondary hover:bg-[color-mix(in_oklch,var(--secondary),var(--foreground)_6%)]",
              className,
            )}
          >
            {children}
          </button>
        </TooltipTrigger>
      </OccurrenceMenu>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** The week where seven columns don't fit (a phone): its days one under the other. */
export function WeekList({
  days,
  items,
  onOpen,
  onDay,
  loading,
}: ViewProps & { loading: boolean }) {
  const { t } = useTranslation();
  if (loading) return <Skeleton className="h-96 rounded-2xl" />;
  return (
    <ul data-testid="week-list">
      {days.map((d) => {
        const list = items
          .filter((o) => o.date <= d && o.end_date >= d)
          .sort((a, b) => Number(isAllDay(b)) - Number(isAllDay(a)));
        return (
          <li
            key={d}
            className="grid grid-cols-[auto_minmax(0,1fr)] items-start gap-2 border-t border-border/60 py-2 first:border-t-0"
          >
            <DayHeading day={d} onDay={onDay} />
            {list.length === 0 ? (
              <p className="self-center px-3 text-sm text-muted-foreground">
                {t("calendar.nothing")}
              </p>
            ) : (
              <ul className="grid min-w-0">
                {list.map((o) => (
                  <li key={o.id} className="@container min-w-0">
                    <OccurrenceRow o={o} onOpen={() => onOpen(o)} />
                  </li>
                ))}
              </ul>
            )}
          </li>
        );
      })}
    </ul>
  );
}
