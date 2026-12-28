import { isoDay } from "../format";
import type { Occurrence } from "./calendar";

/** How the calendar shows time. */
export const CALENDAR_VIEWS = ["day", "week", "month"] as const;
export type CalendarView = (typeof CALENDAR_VIEWS)[number];

const DAY_MINUTES = 24 * 60;
/** A shorter event still takes this much room, enough to read and click it. */
export const MIN_EVENT_MINUTES = 30;

// Days are `YYYY-MM-DD` in the device's time zone.

export function parseDay(day: string): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y ?? 2000, (m ?? 1) - 1, d ?? 1);
}

export function addDays(day: string, n: number): string {
  const d = parseDay(day);
  d.setDate(d.getDate() + n);
  return isoDay(d);
}

/** The Monday of the week `day` is in. */
function monday(day: string): string {
  return addDays(day, -((parseDay(day).getDay() + 6) % 7));
}

/** The days a view shows around `day`: the day, its week (Monday first), or 6 weeks for its month. */
export function viewDays(view: CalendarView, day: string): string[] {
  if (view === "day") return [day];
  const start = monday(view === "week" ? day : `${day.slice(0, 7)}-01`);
  return Array.from({ length: view === "week" ? 7 : 42 }, (_, i) => addDays(start, i));
}

/** The day to go to, `n` days, weeks or months away. A month starts on its first day. */
export function shiftView(view: CalendarView, day: string, n: number): string {
  if (view === "day") return addDays(day, n);
  if (view === "week") return addDays(day, 7 * n);
  const d = parseDay(day);
  return isoDay(new Date(d.getFullYear(), d.getMonth() + n, 1));
}

/** Whether an item stands above the hours: it has none, or it lasts a day or more. */
export function isAllDay(o: Occurrence): boolean {
  return (
    o.all_day ||
    o.kind !== "event" ||
    new Date(o.ends_at).getTime() - new Date(o.starts_at).getTime() >= DAY_MINUTES * 60_000
  );
}

/** The step a drag over the hours moves by, in minutes. */
const DRAG_STEP = 15;

/**
 * The time a drag over a day covers, in minutes from midnight: from the half hour where it began
 * (what a click there takes) to where the pointer is, before or after it.
 */
export function dragRange(from: number, to: number): { start: number; end: number } {
  const first = Math.floor(from / MIN_EVENT_MINUTES) * MIN_EVENT_MINUTES;
  const anchor = Math.min(Math.max(first, 0), DAY_MINUTES - MIN_EVENT_MINUTES);
  const at = Math.min(Math.max(to, 0), DAY_MINUTES);
  return {
    start: Math.min(anchor, Math.floor(at / DRAG_STEP) * DRAG_STEP),
    end: Math.max(anchor + MIN_EVENT_MINUTES, Math.ceil(at / DRAG_STEP) * DRAG_STEP),
  };
}

/** A timed item on one day. Overlapping items share the width: `lane` out of `lanes`. */
export type TimedItem = {
  item: Occurrence;
  /** Minutes from midnight, on the clock. */
  start: number;
  end: number;
  lane: number;
  lanes: number;
};

/** Where the timed items of a day go. An event past midnight has a part on each day. */
export function layoutDay(items: Occurrence[], day: string): TimedItem[] {
  const minutes = (iso: string) => {
    const d = new Date(iso);
    const on = isoDay(d);
    if (on < day) return 0;
    if (on > day) return DAY_MINUTES;
    return d.getHours() * 60 + d.getMinutes();
  };
  const placed: TimedItem[] = items
    .filter((o) => !isAllDay(o) && o.date <= day && o.end_date >= day)
    .map((item) => {
      const start = Math.min(minutes(item.starts_at), DAY_MINUTES - MIN_EVENT_MINUTES);
      const end = Math.max(minutes(item.ends_at), start + MIN_EVENT_MINUTES);
      return { item, start, end, lane: 0, lanes: 1 };
    })
    .sort((a, b) => a.start - b.start || b.end - a.end);

  // Items that touch each other, directly or through another one, have the same number of lanes.
  let group: TimedItem[] = [];
  let laneEnds: number[] = [];
  const close = () => {
    for (const p of group) p.lanes = laneEnds.length;
    group = [];
    laneEnds = [];
  };
  for (const p of placed) {
    if (laneEnds.every((end) => end <= p.start)) close();
    const free = laneEnds.findIndex((end) => end <= p.start);
    p.lane = free < 0 ? laneEnds.length : free;
    laneEnds[p.lane] = p.end;
    group.push(p);
  }
  close();
  return placed;
}

/** An all-day item over the days shown: from column `from`, over `span` days, in row `row`. */
export type DaySpan = { item: Occurrence; from: number; span: number; row: number };

/** Where the all-day items of the days shown go, each in one piece, in as few rows as it takes. */
export function layoutAllDay(items: Occurrence[], days: string[]): DaySpan[] {
  const first = days[0];
  const last = days[days.length - 1];
  if (!first || !last) return [];
  const rows: number[] = [];
  return items
    .filter((o) => isAllDay(o) && o.date <= last && o.end_date >= first)
    .map((item) => {
      const from = Math.max(0, days.indexOf(item.date));
      const to = item.end_date > last ? days.length - 1 : days.indexOf(item.end_date);
      return { item, from, span: to - from + 1, row: 0 };
    })
    .sort((a, b) => a.from - b.from || b.span - a.span)
    .map((s) => {
      const free = rows.findIndex((end) => end <= s.from);
      const row = free < 0 ? rows.length : free;
      rows[row] = s.from + s.span;
      return { ...s, row };
    });
}
