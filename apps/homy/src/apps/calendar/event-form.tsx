import {
  addDays,
  isoDay,
  localTimeZone,
  parseDay,
  REPEATS,
  type Repeat,
  repeatOf,
  rruleOf,
  type SharedEvent,
} from "@homy/core";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

/** What everyone who may change an event writes of it: a member, or a visitor with a link. */
export type EventFields = {
  title: string;
  allDay: boolean;
  startDate: string;
  startTime: string;
  endDate: string;
  endTime: string;
  repeat: Repeat | "custom";
  location: string;
  notes: string;
};

export function localParts(iso: string): { date: string; time: string } {
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return { date: isoDay(d), time: `${pad(d.getHours())}:${pad(d.getMinutes())}` };
}

/** An hour after a day and time (`YYYY-MM-DDTHH:MM`), on the clock. */
function anHourLater(at: string): { date: string; time: string } {
  const d = new Date(at);
  d.setHours(d.getHours() + 1);
  return localParts(d.toISOString());
}

/**
 * The fields of an event. A new one only carries its day in `starts_at`, its time when the member
 * pointed at one, and `ends_at` when they dragged over the hours.
 */
export function fieldsFrom(ev: Partial<SharedEvent>): EventFields {
  if (!ev.id) {
    const [day = isoDay(), time = "09:00"] = (ev.starts_at ?? isoDay()).split("T");
    const [endDay, endTime] = ev.ends_at?.split("T") ?? [];
    const end =
      endDay && endTime
        ? { date: endDay, time: endTime }
        : ev.all_day
          ? { date: day, time: "10:00" }
          : anHourLater(`${day}T${time}`);
    return {
      title: "",
      allDay: !!ev.all_day,
      startDate: day,
      startTime: time,
      endDate: end.date,
      endTime: end.time,
      repeat: "none",
      location: "",
      notes: "",
    };
  }
  const s = localParts(ev.starts_at ?? "");
  const endIso = ev.all_day
    ? new Date(new Date(ev.ends_at ?? "").getTime() - 1).toISOString()
    : (ev.ends_at ?? "");
  const e = localParts(endIso);
  return {
    title: ev.title ?? "",
    allDay: !!ev.all_day,
    startDate: s.date,
    startTime: ev.all_day ? "09:00" : s.time,
    endDate: e.date,
    endTime: ev.all_day ? "10:00" : e.time,
    repeat: repeatOf(ev.rrule),
    location: ev.location ?? "",
    notes: ev.notes ?? "",
  };
}

type Body = {
  title: string;
  starts_at: string;
  ends_at: string;
  all_day: boolean;
  tz: string;
  location: string;
  notes: string;
};

/**
 * The fields as the server takes them, or what is wrong with them. `rrule` is undefined for a rule
 * that isn't one of the presets: it stays as it is.
 */
export function eventBody(f: EventFields):
  | { body: Body; rrule: string | null | undefined; problem?: undefined }
  | {
      body?: undefined;
      rrule?: undefined;
      problem: "validation.required" | "calendar.endBeforeStart";
    } {
  if (!f.title.trim()) return { problem: "validation.required" };
  const starts = f.allDay
    ? new Date(`${f.startDate}T00:00`)
    : new Date(`${f.startDate}T${f.startTime || "00:00"}`);
  const ends = f.allDay
    ? new Date(`${addDays(f.endDate || f.startDate, 1)}T00:00`)
    : new Date(`${f.endDate || f.startDate}T${f.endTime || f.startTime}`);
  if (Number.isNaN(starts.getTime()) || Number.isNaN(ends.getTime()))
    return { problem: "validation.required" };
  if (ends < starts) return { problem: "calendar.endBeforeStart" };
  return {
    body: {
      title: f.title,
      starts_at: starts.toISOString(),
      ends_at: ends.toISOString(),
      all_day: f.allDay,
      tz: localTimeZone(),
      location: f.location,
      notes: f.notes,
    },
    rrule: f.repeat === "custom" ? undefined : rruleOf(f.repeat),
  };
}

/** From the title to the place, in a grid of two columns. */
export function EventFieldRows({
  ids,
  value: f,
  onChange,
  autoFocus,
  recurring,
}: {
  /** What the ids of the fields start with. */
  ids: string;
  value: EventFields;
  onChange: (change: Partial<EventFields>) => void;
  autoFocus: boolean;
  /** It repeats already: a change is for every occurrence. */
  recurring: boolean;
}) {
  const { t } = useTranslation();
  const setStart = (v: string) => {
    if (!v || !f.startDate) return onChange({ startDate: v });
    // The end moves along: another day doesn't make the event longer.
    const days = Math.round((+parseDay(v) - +parseDay(f.startDate)) / 86_400_000);
    onChange({ startDate: v, endDate: addDays(f.endDate || f.startDate, days) });
  };
  const input = (
    key: "title" | "startDate" | "endDate" | "location",
    label: string,
    props: React.ComponentProps<"input"> = {},
  ) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={f[key]}
        onChange={(e) => onChange({ [key]: e.target.value })}
        className="h-11 rounded-xl"
        {...props}
      />
    </div>
  );
  return (
    <>
      <div className="col-span-2">{input("title", t("calendar.title"), { autoFocus })}</div>
      <div className="col-span-2 flex items-center gap-2">
        <Checkbox
          id={`${ids}-allday`}
          checked={f.allDay}
          onCheckedChange={(c) => onChange({ allDay: c === true })}
        />
        <Label variant="choice" htmlFor={`${ids}-allday`}>
          {t("calendar.allDay")}
        </Label>
      </div>
      {f.allDay ? (
        <>
          {input("startDate", t("calendar.date"), {
            type: "date",
            onChange: (e) => setStart(e.target.value),
          })}
          {input("endDate", t("calendar.endDate"), { type: "date", min: f.startDate })}
        </>
      ) : (
        <>
          <DateTime
            id={`${ids}-start`}
            label={t("calendar.starts")}
            date={f.startDate}
            time={f.startTime}
            onDate={setStart}
            onTime={(v) => onChange({ startTime: v })}
          />
          <DateTime
            id={`${ids}-end`}
            label={t("calendar.ends")}
            date={f.endDate}
            min={f.startDate}
            time={f.endTime}
            onDate={(v) => onChange({ endDate: v })}
            onTime={(v) => onChange({ endTime: v })}
          />
        </>
      )}
      <div className="col-span-2 grid content-start gap-2">
        <Label htmlFor={`${ids}-repeat`}>{t("calendar.repeat")}</Label>
        <Select
          value={f.repeat}
          onValueChange={(v) => onChange({ repeat: v as EventFields["repeat"] })}
        >
          <SelectTrigger id={`${ids}-repeat`} className="w-full min-w-0">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {REPEATS.map((r) => (
              <SelectItem key={r} value={r}>
                {t(`calendar.repeats.${r}`)}
              </SelectItem>
            ))}
            {f.repeat === "custom" && (
              <SelectItem value="custom">{t("calendar.repeats.custom")}</SelectItem>
            )}
          </SelectContent>
        </Select>
        {recurring && <p className="text-xs text-muted-foreground">{t("calendar.seriesHint")}</p>}
      </div>
      <div className="col-span-2">{input("location", t("calendar.location"))}</div>
    </>
  );
}

function DateTime({
  id,
  label,
  date,
  time,
  min,
  onDate,
  onTime,
}: {
  id: string;
  label: string;
  date: string;
  time: string;
  min?: string;
  onDate: (v: string) => void;
  onTime: (v: string) => void;
}) {
  return (
    <div className="col-span-2 grid gap-2">
      <Label htmlFor={id}>{label}</Label>
      <div className="grid grid-cols-[1fr_8rem] gap-2">
        <Input
          id={id}
          type="date"
          value={date}
          min={min}
          onChange={(e) => onDate(e.target.value)}
          className="h-11 rounded-xl"
        />
        <Input
          type="time"
          value={time}
          aria-label={label}
          onChange={(e) => onTime(e.target.value)}
          className="h-11 rounded-xl"
        />
      </div>
    </div>
  );
}
