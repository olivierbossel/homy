/** Money is stored as integer minor units (e.g. centimes) plus an ISO currency code. */
export function formatMoney(amountMinor: number, currency = "CHF", locale = "de-CH"): string {
  const digits = currencyDigits(currency);
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(amountMinor / 10 ** digits);
}

export function currencyDigits(currency: string): number {
  return (
    new Intl.NumberFormat("en", { style: "currency", currency }).resolvedOptions()
      .maximumFractionDigits ?? 2
  );
}

/** Parse user input like "1'184.40", "1 184,40" or "89.9" into minor units. */
export function parseMoney(input: string, currency = "CHF"): number | null {
  const cleaned = input.replace(/[\s'’]/g, "").replace(/[^\d.,-]/g, "");
  if (!cleaned) return null;
  const lastSep = Math.max(cleaned.lastIndexOf("."), cleaned.lastIndexOf(","));
  const normalized =
    lastSep === -1
      ? cleaned
      : `${cleaned.slice(0, lastSep).replace(/[.,]/g, "")}.${cleaned.slice(lastSep + 1)}`;
  const value = Number(normalized);
  if (!Number.isFinite(value)) return null;
  return Math.round(value * 10 ** currencyDigits(currency));
}

const DAY = 86_400_000;

/** Parse `YYYY-MM-DD` as a local calendar day (not UTC midnight); other strings as usual. */
export function toDate(date: Date | string): Date {
  if (typeof date !== "string") return date;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : new Date(date);
}

/** Today (or `d`) as a local `YYYY-MM-DD`. */
export function isoDay(d: Date = new Date()): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** Whole days from `from` (default now) to `date`, comparing calendar days. */
export function daysUntil(date: Date | string, from: Date = new Date()): number {
  const d = toDate(date);
  const a = Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  const b = Date.UTC(from.getFullYear(), from.getMonth(), from.getDate());
  return Math.round((a - b) / DAY);
}

export function formatDate(
  date: Date | string,
  locale = "en-CH",
  opts: Intl.DateTimeFormatOptions = { day: "numeric", month: "short", year: "numeric" },
): string {
  return new Intl.DateTimeFormat(locale, opts).format(toDate(date));
}

/** "today", "tomorrow", "in 3 days", "2 days ago" in the given locale. */
export function formatRelativeDays(days: number, locale = "en"): string {
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(days, "day");
}

/** The device's IANA time zone. */
export function localTimeZone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
  } catch {
    return "UTC";
  }
}

export const GB = 1024 ** 3;

/** Bytes as a short size: 512 KB, 1.2 GB (Ko, Go in French). */
export function formatBytes(bytes: number, locale = "en-CH"): string {
  const units = locale.startsWith("fr")
    ? ["o", "Ko", "Mo", "Go", "To"]
    : ["B", "KB", "MB", "GB", "TB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  const digits = i === 0 || v >= 10 ? 0 : 1;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(v)} ${units[i]}`;
}

/**
 * A length of time in its one or two largest units: "45 sec", "12 min", "1 hr 20 min", "2 days"
 * ("45 s", "12 min", "1 h 20 min", "2 j" in French).
 */
export function formatTimeSpan(seconds: number, locale = "en-CH"): string {
  const unit = (n: number, unit: "second" | "minute" | "hour" | "day") =>
    new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "short" }).format(n);
  const s = Math.max(0, Math.round(seconds));
  if (s < 60) return unit(s, "second");
  const min = Math.round(s / 60);
  if (min < 60) return unit(min, "minute");
  const [hours, rest] = [Math.floor(min / 60), min % 60];
  if (hours < 24)
    return rest ? `${unit(hours, "hour")} ${unit(rest, "minute")}` : unit(hours, "hour");
  const [days, left] = [Math.floor(hours / 24), hours % 24];
  return left ? `${unit(days, "day")} ${unit(left, "hour")}` : unit(days, "day");
}
