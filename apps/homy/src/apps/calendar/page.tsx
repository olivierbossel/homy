import {
  type Calendar,
  type CalendarEvent,
  formatDate,
  formatMoney,
  isoDay,
  type Occurrence,
  type Ownership,
  REPEATS,
  type Repeat,
  repeatOf,
  rruleOf,
  type Space,
  useCalendar,
  useCalendars,
  useCreateEvent,
  useDefaultSpace,
  useDeleteEvent,
  useEvent,
  useImportIcs,
  useIsMarked,
  useMe,
  useOwnership,
  useRecentItem,
  useSkipOccurrence,
  useSpaceOf,
  useUpdateEvent,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertTriangle,
  Cake,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Download,
  Expand,
  Loader2,
  Lock,
  MapPin,
  Plus,
  Receipt,
  RefreshCw,
  Repeat as RepeatIcon,
  Settings2,
  SkipForward,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare, colorStyle } from "@/components/color-picker";
import { ItemMenu } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { SourceDocumentLink } from "@/components/source-document-link";
import { SpaceIcon } from "@/components/space-look";
import { SpaceMark, useSpaceCard, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { useUserSettings } from "@/lib/user-settings";
import { cn } from "@/lib/utils";
import { CalendarList, CalendarPicker, CalendarSettingsSheet } from "./calendars";
import { RemindersField } from "./reminders";
import {
  AnswerButtons,
  type GuestRow,
  GuestsField,
  InvitationsPanel,
  MeetingField,
  myInvite,
} from "./scheduling";
import { DeviceOffer, SyncDialog } from "./sync";

// ---------------------------------------------------------------- date helpers (local days)

function parseDay(day: string): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y ?? 2000, (m ?? 1) - 1, d ?? 1);
}

function addDays(day: string, n: number): string {
  const d = parseDay(day);
  d.setDate(d.getDate() + n);
  return isoDay(d);
}

/** The 42 days (6 weeks, Monday first) shown for the month containing `day`. */
function monthGrid(day: string): string[] {
  const first = parseDay(`${day.slice(0, 7)}-01`);
  const offset = (first.getDay() + 6) % 7;
  const start = isoDay(new Date(first.getFullYear(), first.getMonth(), 1 - offset));
  return Array.from({ length: 42 }, (_, i) => addDays(start, i));
}

function shiftMonthDay(day: string, n: number): string {
  const d = parseDay(day);
  return isoDay(new Date(d.getFullYear(), d.getMonth() + n, 1));
}

function timeOf(iso: string, locale: string): string {
  return new Date(iso).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
}

function localParts(iso: string): { date: string; time: string } {
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return { date: isoDay(d), time: `${pad(d.getHours())}:${pad(d.getMinutes())}` };
}

/** Days an item covers, clamped to the visible grid. */
function coveredDays(o: Occurrence): string[] {
  const out: string[] = [];
  for (let d = o.date; d <= o.end_date && out.length < 42; d = addDays(d, 1)) out.push(d);
  return out;
}

// ---------------------------------------------------------------- page

type Open = { event: Partial<CalendarEvent> | null; occurrence?: Occurrence } | null;

export function CalendarPage() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const today = isoDay();
  const [selected, setSelected] = useState(today);
  const [open, setOpen] = useState<Open>(null);
  // A link asks for an event: go to its day and open it.
  const linked = useOpenParam("/calendar", "calendar", {
    new: () => setOpen({ event: { starts_at: selected } }),
  });
  useEffect(() => {
    if (!linked || linked.id === "settings") return;
    if (linked.date) setSelected(linked.date);
    setOpen({ event: { id: linked.id } });
  }, [linked]);
  const userSettings = useUserSettings();
  const [feedOpen, setFeedOpen] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const importIcs = useImportIcs();
  // The calendar the next .ics import goes to (when none, the default one of the space new items go to).
  const importInto = useRef<string | undefined>(undefined);
  const [settingsOf, setSettingsOf] = useState<Calendar | null>(null);
  const calendars = useCalendars();
  // Keep the open settings in step with the list after each change.
  const settings = settingsOf
    ? (calendars.data?.find((c) => c.id === settingsOf.id) ?? null)
    : null;

  const grid = useMemo(() => monthGrid(selected), [selected]);
  const from = grid[0] ?? today;
  const to = grid[41] ?? today;
  const range = useCalendar(from, to);
  const month = selected.slice(0, 7);

  const byDay = useMemo(() => {
    const map = new Map<string, Occurrence[]>();
    for (const o of range.data ?? []) {
      for (const d of coveredDays(o)) {
        const list = map.get(d) ?? [];
        list.push(o);
        map.set(d, list);
      }
    }
    return map;
  }, [range.data]);

  const openItem = (o: Occurrence) => {
    if (o.kind === "invoice") navigate({ to: "/money/bills" });
    else if (o.kind === "birthday")
      navigate({ to: "/contacts", search: { open: o.ref_id } as never });
    else if (o.kind !== "event") navigate({ to: "/money/recurring" });
    else setOpen({ event: { id: o.ref_id }, occurrence: o });
  };

  const onImport = (file: File) =>
    importIcs.mutate(
      { file, filename: file.name, calendarId: importInto.current },
      {
        onSuccess: (r) => toast.success(t("calendar.importDone", r)),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  const monthLabel = parseDay(selected).toLocaleDateString(i18n.language, {
    month: "long",
    year: "numeric",
  });
  const weekdays = grid
    .slice(0, 7)
    .map((d) => parseDay(d).toLocaleDateString(i18n.language, { weekday: "short" }));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.calendar")}
        place={monthLabel}
        main={{
          label: t("calendar.new"),
          shortLabel: t("calendar.newShort"),
          icon: Plus,
          onSelect: () => setOpen({ event: { starts_at: selected } }),
        }}
        actions={[
          {
            label: t("calendar.import"),
            icon: Download,
            disabled: importIcs.isPending,
            onSelect: () => {
              importInto.current = undefined;
              fileRef.current?.click();
            },
          },
          {
            label: t("calendar.sync.button"),
            icon: RefreshCw,
            onSelect: () => setFeedOpen(true),
          },
          {
            label: t("calendar.settings.title"),
            icon: Settings2,
            separated: true,
            onSelect: () => userSettings.open("calendar"),
          },
        ]}
      >
        <input
          ref={fileRef}
          type="file"
          accept=".ics,text/calendar"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) onImport(f);
            e.target.value = "";
          }}
        />
      </PageHeader>

      <div className="grid gap-(--gutter) lg:grid-cols-[1.7fr_1fr]">
        <section className="panel p-3 sm:p-5">
          <div className="mb-3 flex items-center gap-2 px-2">
            <span className="tile size-10 [&_svg]:size-4" style={tileStyle("calendar")}>
              <CalendarDays strokeWidth={1.75} />
            </span>
            <h2 className="flex-1 text-lg font-medium first-letter:uppercase">{monthLabel}</h2>
            {month !== today.slice(0, 7) && (
              <Button
                variant="ghost"
                className="h-(--control-sm) rounded-full px-4"
                onClick={() => setSelected(today)}
              >
                {t("calendar.today")}
              </Button>
            )}
            <Button
              variant="ghost"
              size="icon"
              className="size-(--control-sm) rounded-full"
              onClick={() => setSelected(shiftMonthDay(selected, -1))}
              aria-label={t("calendar.prev")}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="size-(--control-sm) rounded-full"
              onClick={() => setSelected(shiftMonthDay(selected, 1))}
              aria-label={t("calendar.next")}
            >
              <ChevronRight />
            </Button>
          </div>
          <div className="grid grid-cols-7 text-center text-xs text-muted-foreground">
            {weekdays.map((w) => (
              <div key={w} className="pb-2 first-letter:uppercase">
                {w}
              </div>
            ))}
          </div>
          <div className="grid grid-cols-7 gap-px overflow-hidden rounded-2xl bg-border ring-1 ring-border">
            {grid.map((d) => (
              <DayCell
                key={d}
                day={d}
                inMonth={d.startsWith(month)}
                isToday={d === today}
                isSelected={d === selected}
                items={byDay.get(d) ?? []}
                onSelect={() => setSelected(d)}
              />
            ))}
          </div>
        </section>

        <div className="grid content-start gap-4">
          <DeviceOffer />
          <InvitationsPanel
            onOpen={(ev) => {
              setSelected(localParts(ev.starts_at).date);
              setOpen({ event: { id: ev.id } });
            }}
          />
          <DayAgenda
            day={selected}
            items={byDay.get(selected) ?? []}
            loading={range.isLoading}
            onOpen={openItem}
            onAdd={() => setOpen({ event: { starts_at: selected } })}
          />
          <CalendarList
            onSettings={setSettingsOf}
            onImport={(c) => {
              importInto.current = c.id;
              fileRef.current?.click();
            }}
          />
        </div>
      </div>

      <EventSheet open={open} onClose={() => setOpen(null)} />
      <CalendarSettingsSheet c={settings} onClose={() => setSettingsOf(null)} />
      <SyncDialog open={feedOpen} onClose={() => setFeedOpen(false)} />
    </div>
  );
}

function kindIcon(kind: string) {
  if (kind === "invoice") return <Receipt className="size-3.5 shrink-0" />;
  if (kind === "renewal") return <RepeatIcon className="size-3.5 shrink-0" />;
  if (kind === "birthday") return <Cake className="size-3.5 shrink-0" />;
  if (kind === "cancel_by")
    return <AlertTriangle className="size-3.5 shrink-0 text-warning-foreground" />;
  return null;
}

/** An item's calendar and its space, when that is marked. */
function useWhere() {
  const calendars = useCalendars().data;
  const of = useSpaceOf();
  const isMarked = useIsMarked();
  const nameOf = useSpaceName();
  return (o: Occurrence) => {
    const marked = isMarked(o.space_id) ? of(o.space_id).space : undefined;
    return {
      calendar: calendars?.find((c) => c.id === o.calendar_id)?.name,
      space: marked,
      spaceName: marked && nameOf(marked),
    };
  };
}

function DayCell({
  day,
  inMonth,
  isToday,
  isSelected,
  items,
  onSelect,
}: {
  day: string;
  inMonth: boolean;
  isToday: boolean;
  isSelected: boolean;
  items: Occurrence[];
  onSelect: () => void;
}) {
  const { t, i18n } = useTranslation();
  const shown = items.slice(0, 3);
  const where = useWhere();
  const label = parseDay(day).toLocaleDateString(i18n.language, { dateStyle: "full" });
  return (
    <button
      type="button"
      onClick={onSelect}
      aria-label={label}
      aria-pressed={isSelected}
      className={cn(
        "flex min-h-16 flex-col items-stretch gap-1 bg-card p-1.5 text-left transition hover:bg-accent sm:min-h-28",
        !inMonth && "bg-muted/40 text-muted-foreground",
        isSelected && "ring-2 ring-foreground/60 ring-inset",
      )}
    >
      <span
        className={cn(
          "grid size-7 place-items-center self-start rounded-full text-sm tabular-nums",
          isToday && "bg-primary font-medium text-primary-foreground",
        )}
      >
        {Number(day.slice(8))}
      </span>
      {/* Phones: one dot per item. */}
      {items.length > 0 && (
        <span className="flex flex-wrap gap-0.5 px-1 sm:hidden" aria-hidden>
          {items.slice(0, 4).map((o) => (
            <span
              key={o.id}
              style={colorStyle(o.color)}
              className={cn(
                "size-1.5",
                o.kind === "event" ? "rounded-[2px]" : "rounded-full",
                o.kind === "event"
                  ? "bg-(--cal-ink)"
                  : o.kind === "cancel_by"
                    ? "bg-warning"
                    : "bg-muted-foreground",
              )}
            />
          ))}
        </span>
      )}
      <span className="hidden min-w-0 flex-col gap-0.5 sm:flex">
        {shown.map((o) => {
          const at = where(o);
          // A calendar often has its space's name: say it once.
          const names = new Set([at.calendar, at.spaceName].filter(Boolean));
          return (
            <Tooltip key={o.id}>
              <TooltipTrigger asChild>
                <span
                  style={colorStyle(o.color)}
                  className={cn(
                    "@container flex min-w-0 items-center gap-1 truncate rounded-md px-1.5 py-0.5 text-xs",
                    o.kind === "event" ? "bg-(--cal-bg) text-foreground" : "text-muted-foreground",
                  )}
                >
                  {kindIcon(o.kind)}
                  {o.kind === "event" && !o.all_day && (
                    // A narrow day keeps the title: the time is in the day's own list.
                    <span className="hidden shrink-0 tabular-nums text-muted-foreground @[7rem]:inline">
                      {timeOf(o.starts_at, i18n.language)}
                    </span>
                  )}
                  <span className="min-w-0 flex-1 truncate">{o.title}</span>
                  <SpaceIcon space={at.space} className="size-3" />
                </span>
              </TooltipTrigger>
              <TooltipContent>{[o.title, ...names].join(" · ")}</TooltipContent>
            </Tooltip>
          );
        })}
        {items.length > 3 && (
          <span className="px-1.5 text-xs text-muted-foreground">
            {t("calendar.more", { count: items.length - 3 })}
          </span>
        )}
      </span>
    </button>
  );
}

export function OccurrenceRow({ o, onOpen }: { o: Occurrence; onOpen?: () => void }) {
  const { t, i18n } = useTranslation();
  const card = useSpaceCard();
  const where = useWhere()(o);
  const when = o.all_day
    ? t("calendar.allDay")
    : `${timeOf(o.starts_at, i18n.language)} – ${timeOf(o.ends_at, i18n.language)}`;
  const body = (
    <>
      <span className="w-28 shrink-0 pt-0.5 text-sm tabular-nums text-muted-foreground">
        {o.kind === "event" ? (
          when
        ) : (
          <span className="inline-flex items-center gap-1.5">
            {kindIcon(o.kind)}
            <span className="sr-only">{t(`calendar.kinds.${o.kind}`)}</span>
          </span>
        )}
      </span>
      <span className="grid min-w-0 flex-1 gap-0.5">
        <span className="flex items-center gap-1.5 truncate font-medium">
          {o.kind === "event" && <ColorSquare color={o.color ?? ""} />}
          <span className="truncate">{o.title}</span>
          <SpaceMark still spaceId={o.space_id} />
          {o.recurring && o.kind === "event" && (
            <RepeatIcon
              className="size-3.5 shrink-0 text-muted-foreground"
              aria-label={t("calendar.repeat")}
            />
          )}
        </span>
        {o.kind !== "event" ? (
          <span
            className={cn(
              "text-sm text-muted-foreground",
              o.kind === "cancel_by" && "text-warning-foreground",
            )}
          >
            {o.kind === "birthday" && o.age != null
              ? t("contacts.turns", { age: o.age })
              : t(`calendar.kinds.${o.kind}`)}
          </span>
        ) : (
          (where.calendar || o.location) && (
            <span className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-0.5 text-sm text-muted-foreground">
              {where.calendar && <span className="max-w-full truncate">{where.calendar}</span>}
              {o.location && (
                <span className="flex min-w-0 items-center gap-1">
                  <MapPin className="size-3.5 shrink-0" />
                  <span className="truncate">{o.location}</span>
                </span>
              )}
            </span>
          )
        )}
      </span>
      {o.amount_minor != null && o.currency && (
        <span className="numeral shrink-0 tabular-nums">
          {formatMoney(o.amount_minor, o.currency, i18n.language)}
        </span>
      )}
    </>
  );
  const cls = "flex w-full items-start gap-3 rounded-2xl px-3 py-3 text-left";
  return (
    <>
      <ItemMenu
        actions={[
          !!onOpen && { label: t("itemMenu.open"), icon: Expand, onSelect: onOpen },
          card.action(o.space_id),
        ]}
      >
        {onOpen ? (
          <button type="button" onClick={onOpen} className={cn(cls, "transition hover:bg-accent")}>
            {body}
          </button>
        ) : (
          <div className={cls}>{body}</div>
        )}
      </ItemMenu>
      {card.dialog}
    </>
  );
}

function DayAgenda({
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
  onAdd: () => void;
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
          <Button
            variant="outline"
            className="h-(--control-sm) w-fit rounded-full px-4"
            onClick={onAdd}
          >
            <Plus />
            {t("calendar.new")}
          </Button>
        </div>
      ) : (
        <ul className="grid gap-1">
          {items.map((o) => (
            <li key={o.id}>
              <OccurrenceRow o={o} onOpen={() => onOpen(o)} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

// ---------------------------------------------------------------- event sheet

type Form = {
  title: string;
  allDay: boolean;
  startDate: string;
  startTime: string;
  endDate: string;
  endTime: string;
  repeat: Repeat | "custom";
  location: string;
  notes: string;
  calendarId: string;
  /** null on a new event until the member changes them: the calendar's defaults apply. */
  reminders: number[] | null;
  guests: GuestRow[];
  meetingUrl: string | null;
};

/** The default calendar of a space, from the list. */
function defaultCalendar(
  cals: Calendar[] | undefined,
  space: Space,
  own: (spaceId: string) => Ownership,
): string {
  const list = cals ?? [];
  const wanted = (c: Calendar) =>
    space === "mine" || space === "family" ? own(c.space_id) === space : c.space_id === space;
  return (
    list.find((c) => c.is_default && wanted(c))?.id ?? list.find((c) => c.is_default)?.id ?? ""
  );
}

function formFrom(ev: Partial<CalendarEvent>, defaultCal: string): Form {
  // A new event only carries the selected day in `starts_at`.
  if (!ev.id) {
    const day = ev.starts_at ?? isoDay();
    return {
      title: "",
      allDay: false,
      startDate: day,
      startTime: "09:00",
      endDate: day,
      endTime: "10:00",
      repeat: "none",
      location: "",
      notes: "",
      calendarId: defaultCal,
      reminders: null,
      guests: [],
      meetingUrl: null,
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
    calendarId: ev.calendar_id ?? defaultCal,
    reminders: ev.reminders ?? [],
    guests: (ev.guests ?? []).map((g) => ({
      email: g.email,
      name: g.name,
      partstat: g.partstat as GuestRow["partstat"],
      user_id: g.user_id,
    })),
    meetingUrl: ev.meeting_url ?? null,
  };
}

function EventSheet({ open, onClose }: { open: Open; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const id = open?.event?.id ?? null;
  const loaded = useEvent(id);
  const existing = id ? loaded.data : undefined;
  const create = useCreateEvent();
  const update = useUpdateEvent();
  const del = useDeleteEvent();
  const skip = useSkipOccurrence();
  const [confirm, setConfirm] = useState(false);
  const defaultSpace = useDefaultSpace();
  const cals = useCalendars().data;
  const own = useOwnership();
  const defaultCal = defaultCalendar(cals, defaultSpace, own);
  const [f, setF] = useState<Form>(() => formFrom({}, defaultCal));
  const meData = useMe().data;
  const me = meData?.user.id;
  const myEmail = meData?.user.email;

  // Reset the form when another event opens; not when the calendars load, which would drop
  // what the member already typed.
  // biome-ignore lint/correctness/useExhaustiveDependencies: defaultCal is read, not watched
  useEffect(() => {
    if (!open) return;
    if (!id) setF(formFrom(open.event ?? {}, defaultCal));
    else if (existing) setF(formFrom(existing, defaultCal));
  }, [open, id, existing]);
  // A new event opened before the calendars loaded gets the default once they do.
  useEffect(() => {
    if (defaultCal) setF((prev) => (prev.calendarId ? prev : { ...prev, calendarId: defaultCal }));
  }, [defaultCal]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const busy = create.isPending || update.isPending;

  const submit = () => {
    if (!f.title.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    const starts = f.allDay
      ? new Date(`${f.startDate}T00:00`)
      : new Date(`${f.startDate}T${f.startTime || "00:00"}`);
    const ends = f.allDay
      ? new Date(`${addDays(f.endDate || f.startDate, 1)}T00:00`)
      : new Date(`${f.endDate || f.startDate}T${f.endTime || f.startTime}`);
    if (Number.isNaN(starts.getTime()) || Number.isNaN(ends.getTime())) {
      toast.error(t("validation.required"));
      return;
    }
    if (ends < starts) {
      toast.error(t("calendar.endBeforeStart"));
      return;
    }
    const body = {
      title: f.title,
      starts_at: starts.toISOString(),
      ends_at: ends.toISOString(),
      all_day: f.allDay,
      tz: Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
      location: f.location,
      notes: f.notes,
    };
    const guests = f.guests.map(({ email, name }) => ({ email, name }));
    const sameGuests =
      !!existing &&
      guests.map((g) => g.email).join() === (existing.guests ?? []).map((g) => g.email).join();
    // Keep an imported rule untouched unless the user picks a preset.
    const rrule = f.repeat === "custom" ? undefined : rruleOf(f.repeat);
    if (existing)
      update.mutate(
        {
          id: existing.id,
          ...body,
          ...(rrule === undefined ? {} : { rrule }),
          ...(f.calendarId &&
            f.calendarId !== existing.calendar_id && { calendar_id: f.calendarId }),
          ...(f.reminders &&
            f.reminders.join() !== (existing.reminders ?? []).join() && {
              reminders: f.reminders,
            }),
          ...(!sameGuests && { guests }),
          ...(f.meetingUrl !== (existing.meeting_url ?? null) && { meeting_url: f.meetingUrl }),
        },
        { onSuccess: onClose, onError },
      );
    else
      create.mutate(
        {
          ...body,
          rrule: rrule ?? null,
          ...(f.calendarId ? { calendar_id: f.calendarId } : { space: defaultSpace }),
          ...(f.reminders && { reminders: f.reminders }),
          guests,
          meeting_url: f.meetingUrl,
        },
        { onSuccess: onClose, onError },
      );
  };

  const setStart = (e: { target: { value: string } }) => {
    const v = e.target.value;
    // biome-ignore lint/complexity/useMathMinMax: comparing ISO date strings
    setF({ ...f, startDate: v, endDate: f.endDate < v ? v : f.endDate });
  };

  const input = (key: keyof Form, label: string, props: React.ComponentProps<"input"> = {}) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={String(f[key])}
        onChange={(e) => setF({ ...f, [key]: e.target.value })}
        className="h-11 rounded-xl"
        {...props}
      />
    </div>
  );

  const occ = open?.occurrence;
  const recurring = !!existing?.rrule;
  useRecentItem(
    existing && {
      kind: "event",
      id: existing.id,
      title: existing.title,
      spaceId: existing.space_id,
    },
  );
  // Events of subscriptions and read-only remote calendars are shown, not edited; so are
  // events of other people's calendars I'm invited to.
  const mine = !!existing && !!cals?.some((c) => c.id === existing.calendar_id);
  const invite = myInvite(existing, me);
  const invited = !!existing && !mine && !!invite;
  const readOnly = !!existing && !!cals?.find((c) => c.id === existing.calendar_id)?.read_only;
  const locked = readOnly || invited;

  return (
    <Sheet open={!!open} onOpenChange={(o) => !o && onClose()}>
      <SheetContent size="xl" className="gap-0 overflow-y-auto">
        <SheetHeader className="pb-4">
          <SheetTitle className="pr-10 text-xl font-medium">
            {id ? (existing?.title ?? "…") : t("calendar.new")}
          </SheetTitle>
          {occ && (
            <SheetDescription>
              {formatDate(occ.date, i18n.language)}
              {!occ.all_day && ` · ${timeOf(occ.starts_at, i18n.language)}`}
            </SheetDescription>
          )}
        </SheetHeader>

        {id && !existing ? (
          <div className="px-6 pb-8">
            <Skeleton className="h-64 rounded-2xl" />
          </div>
        ) : (
          <div className="grid gap-6 px-6 pb-8">
            {readOnly && (
              <p className="flex items-center gap-2 text-sm text-muted-foreground">
                <Lock className="size-4 shrink-0" aria-hidden />
                {t("calendar.external.readOnlyEvent")}
              </p>
            )}
            {existing && invite && (
              <div className="grid gap-2">
                <p className="text-sm text-muted-foreground">
                  {existing.organizer_name || existing.organizer_email
                    ? t("calendar.invitations.invitedBy", {
                        name: existing.organizer_name || existing.organizer_email,
                      })
                    : t("calendar.guests.going")}
                </p>
                <AnswerButtons id={existing.id} current={invite.partstat as GuestRow["partstat"]} />
              </div>
            )}
            {recurring && occ && !locked && (
              <Button
                variant="outline"
                className="h-11 w-fit rounded-full px-5"
                disabled={skip.isPending}
                onClick={() =>
                  existing &&
                  skip.mutate(
                    { id: existing.id, startsAt: occ.starts_at },
                    {
                      onSuccess: () => {
                        toast.success(t("calendar.skipped"));
                        onClose();
                      },
                      onError,
                    },
                  )
                }
              >
                <SkipForward />
                {t("calendar.skip")}
              </Button>
            )}

            <form
              className="grid grid-cols-2 gap-4"
              onSubmit={(e) => {
                e.preventDefault();
                submit();
              }}
            >
              <fieldset disabled={locked} className="contents">
                <div className="col-span-2">
                  {input("title", t("calendar.title"), { autoFocus: !id })}
                </div>
                <div className="col-span-2 flex items-center gap-2">
                  <Checkbox
                    id={`${ids}-allday`}
                    checked={f.allDay}
                    onCheckedChange={(c) => setF({ ...f, allDay: c === true })}
                  />
                  <Label htmlFor={`${ids}-allday`}>{t("calendar.allDay")}</Label>
                </div>
                {f.allDay ? (
                  <>
                    {input("startDate", t("calendar.date"), { type: "date", onChange: setStart })}
                    {input("endDate", t("calendar.endDate"), { type: "date", min: f.startDate })}
                  </>
                ) : (
                  <>
                    <DateTime
                      id={`${ids}-start`}
                      label={t("calendar.starts")}
                      date={f.startDate}
                      time={f.startTime}
                      onDate={(v) => setStart({ target: { value: v } })}
                      onTime={(v) => setF({ ...f, startTime: v })}
                    />
                    <DateTime
                      id={`${ids}-end`}
                      label={t("calendar.ends")}
                      date={f.endDate}
                      min={f.startDate}
                      time={f.endTime}
                      onDate={(v) => setF({ ...f, endDate: v })}
                      onTime={(v) => setF({ ...f, endTime: v })}
                    />
                  </>
                )}
                <div className="col-span-2 grid content-start gap-2">
                  <Label htmlFor={`${ids}-repeat`}>{t("calendar.repeat")}</Label>
                  <Select
                    value={f.repeat}
                    onValueChange={(v) => setF({ ...f, repeat: v as Form["repeat"] })}
                  >
                    <SelectTrigger id={`${ids}-repeat`} className="w-full">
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
                  {recurring && (
                    <p className="text-xs text-muted-foreground">{t("calendar.seriesHint")}</p>
                  )}
                </div>
                <div className="col-span-2">{input("location", t("calendar.location"))}</div>
                {(!locked || f.meetingUrl) && (
                  <MeetingField
                    className="col-span-2"
                    value={f.meetingUrl}
                    onChange={(meetingUrl) => setF((prev) => ({ ...prev, meetingUrl }))}
                    title={f.title}
                    startsAt={existing?.starts_at}
                    endsAt={existing?.ends_at}
                  />
                )}
                {!invited && (
                  <CalendarPicker
                    className="col-span-2"
                    value={f.calendarId}
                    onChange={(calendarId) => setF({ ...f, calendarId })}
                  />
                )}
                {(!locked || f.guests.length > 0) && (
                  <GuestsField
                    className="col-span-2"
                    value={f.guests}
                    organizer={existing?.organizer_email ?? myEmail}
                    readOnly={locked}
                    onChange={(guests) => setF((prev) => ({ ...prev, guests }))}
                  />
                )}
                {!invited && (
                  <RemindersField
                    className="col-span-2"
                    value={
                      f.reminders ??
                      cals?.find((c) => c.id === f.calendarId)?.default_reminders ??
                      []
                    }
                    onChange={(reminders) => setF({ ...f, reminders })}
                  />
                )}
                <div className="col-span-2 grid gap-2">
                  <Label htmlFor={`${ids}-notes`}>{t("calendar.notes")}</Label>
                  <Textarea
                    id={`${ids}-notes`}
                    value={f.notes}
                    onChange={(e) => setF({ ...f, notes: e.target.value })}
                    className="min-h-16 rounded-xl"
                  />
                </div>
              </fieldset>
              {id && <SourceDocumentLink target="event" id={id} />}
              {!locked && (
                <div className="col-span-2 flex flex-wrap gap-2">
                  <Button type="submit" className="h-11 rounded-full px-6" disabled={busy}>
                    {busy && <Loader2 className="animate-spin" />}
                    {id ? t("calendar.save") : t("calendar.create")}
                  </Button>
                  {existing && (
                    <Button
                      type="button"
                      variant="ghost"
                      className="h-11 rounded-full px-5 text-destructive hover:text-destructive"
                      onClick={() => setConfirm(true)}
                    >
                      <Trash2 />
                      {recurring ? t("calendar.deleteSeries") : t("calendar.delete")}
                    </Button>
                  )}
                </div>
              )}
            </form>
          </div>
        )}

        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>
                {t("calendar.deleteConfirm", { title: existing?.title ?? "" })}
              </DialogTitle>
              {recurring && <DialogDescription>{t("calendar.deleteSeriesHint")}</DialogDescription>}
            </DialogHeader>
            <DialogFooter>
              <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
                {t("calendar.cancel")}
              </Button>
              <Button
                variant="destructive"
                className="rounded-full"
                disabled={del.isPending}
                onClick={() =>
                  existing &&
                  del.mutate(existing.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      onClose();
                    },
                    onError,
                  })
                }
              >
                {t("calendar.delete")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </SheetContent>
    </Sheet>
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
