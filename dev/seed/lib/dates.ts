// Dates relative to the day the data was seeded, in Europe/Zurich, so Today, the calendar,
// budgets and due invoices look current whenever `pnpm dev:seed` runs.

export const TZ = "Europe/Zurich";

let base = { y: 0, m: 0, d: 0 };

/** Sets "today" for every helper below (the seed day, from `data-dev/seed.json`). */
export function setAnchor(when: Date) {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: TZ,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).formatToParts(when);
  const get = (t: string) => Number(parts.find((p) => p.type === t)?.value);
  base = { y: get("year"), m: get("month") - 1, d: get("day") };
}
setAnchor(new Date());

const utcDay = (offset: number) => new Date(Date.UTC(base.y, base.m, base.d + offset));

/** `YYYY-MM-DD`, `offset` days from today. */
export function day(offset = 0): string {
  return utcDay(offset).toISOString().slice(0, 10);
}

/** `DD.MM.YYYY`, as Swiss documents print dates. */
export function dmy(offset = 0): string {
  const [y, m, d] = day(offset).split("-");
  return `${d}.${m}.${y}`;
}

/** `YYYY-MM`, `offset` months from this month. */
export function month(offset = 0): string {
  return new Date(Date.UTC(base.y, base.m + offset, 1)).toISOString().slice(0, 7);
}

/** `YYYY-MM-DD` of day `dayOfMonth` in the month `offset` months from this one. */
export function inMonth(offset: number, dayOfMonth: number): string {
  return new Date(Date.UTC(base.y, base.m + offset, dayOfMonth)).toISOString().slice(0, 10);
}

/** Days from today to a `YYYY-MM-DD` date. */
export function daysUntil(date: string): number {
  return Math.round((Date.parse(`${date}T00:00:00Z`) - utcDay(0).getTime()) / 86_400_000);
}

/** Zurich's UTC offset (`+01:00`) at a moment. */
function offsetAt(when: Date): string {
  const name =
    new Intl.DateTimeFormat("en", { timeZone: TZ, timeZoneName: "longOffset" })
      .formatToParts(when)
      .find((p) => p.type === "timeZoneName")?.value ?? "GMT";
  return name === "GMT" ? "+00:00" : name.slice(3);
}

/** An RFC 3339 time at `time` (Zurich) on the day `offset` days from today. */
export function at(offset: number, time = "09:00"): string {
  const local = `${day(offset)}T${time}:00`;
  return `${local}${offsetAt(new Date(`${local}Z`))}`;
}

/** The same moment as a `Date`. */
export function atDate(offset: number, time = "09:00"): Date {
  return new Date(at(offset, time));
}

/** The weekday of a day from today: 0 Sunday … 6 Saturday. */
export function weekday(offset = 0): number {
  return utcDay(offset).getUTCDay();
}

/** Days from today to the next `wd` (0 Sunday … 6 Saturday), 1 to 7 days ahead. */
export function next(wd: number): number {
  return (wd - weekday(0) + 7) % 7 || 7;
}
