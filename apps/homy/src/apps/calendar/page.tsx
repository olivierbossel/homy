import {
  addDays,
  CALENDAR_VIEWS,
  type Calendar,
  type CalendarEvent,
  type CalendarView,
  formatDate,
  isoDay,
  type Occurrence,
  type Ownership,
  parseDay,
  REPEATS,
  type Repeat,
  repeatOf,
  rruleOf,
  type Space,
  shiftView,
  useCalendar,
  useCalendars,
  useCreateEvent,
  useDefaultSpace,
  useDeleteEvent,
  useEvent,
  useImportIcs,
  useMe,
  useOwnership,
  useRecentItem,
  useSkipOccurrence,
  useUpdateEvent,
  viewDays,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  Loader2,
  Lock,
  Plus,
  RefreshCw,
  Settings2,
  SkipForward,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { PageHeader } from "@/components/page-bar";
import { SourceDocumentLink } from "@/components/source-document-link";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { useMedia } from "@/lib/media";
import { useOpenParam } from "@/lib/open-param";
import { useUserSettings } from "@/lib/user-settings";
import { deviceStorage } from "@/platform/storage";
import { CalendarList, CalendarPicker, CalendarSettingsSheet } from "./calendars";
import { MonthView } from "./month";
import { OccurrenceRow, timeOf } from "./occurrence";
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
import { TimeGrid, WeekList } from "./time-grid";

function localParts(iso: string): { date: string; time: string } {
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

const VIEW_KEY = "homy.calendar.view";

/** The view this device last used; the month at first. */
function useView(): [CalendarView, (v: CalendarView) => void] {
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

/** What the view shows, in words: a month, a week from its first to its last day, or a day. */
function periodLabel(view: CalendarView, days: string[], day: string, locale: string): string {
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

  const [view, setView] = useView();
  const days = useMemo(() => viewDays(view, selected), [view, selected]);
  const range = useCalendar(days[0] ?? today, days[days.length - 1] ?? today);
  const items = range.data ?? [];
  // Seven columns of hours need room: a phone, or a small window beside the panel, has a list.
  const wide = useMedia("(min-width: 48rem) and (max-width: 63.99rem), (min-width: 80rem)");

  const byDay = useMemo(() => {
    const map = new Map<string, Occurrence[]>();
    for (const d of days) {
      const list = (range.data ?? []).filter((o) => o.date <= d && o.end_date >= d);
      if (list.length > 0) map.set(d, list);
    }
    return map;
  }, [range.data, days]);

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

  const label = periodLabel(view, days, selected, i18n.language);
  const showsToday =
    view === "month" ? selected.slice(0, 7) === today.slice(0, 7) : days.includes(today);
  const showDay = (day: string) => {
    setSelected(day);
    setView("day");
  };

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.calendar")}
        beside={
          <Tabs value={view} onValueChange={(v) => setView(v as CalendarView)}>
            <TabsList aria-label={t("calendar.view")}>
              {CALENDAR_VIEWS.map((v) => (
                <TabsTrigger key={v} value={v}>
                  {t(`calendar.views.${v}`)}
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
        }
        place={label}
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

      <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) lg:grid-cols-[minmax(0,1fr)_17rem] xl:grid-cols-[minmax(0,1fr)_20rem] 2xl:grid-cols-[minmax(0,1fr)_23rem]">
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
                onClick={() => setSelected(today)}
              >
                {t("calendar.today")}
              </Button>
            )}
            <Button
              variant="ghost"
              size="icon"
              className="size-(--control-sm) rounded-full"
              onClick={() => setSelected(shiftView(view, selected, -1))}
              aria-label={t(`calendar.prev.${view}`)}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="size-(--control-sm) rounded-full"
              onClick={() => setSelected(shiftView(view, selected, 1))}
              aria-label={t(`calendar.next.${view}`)}
            >
              <ChevronRight />
            </Button>
          </div>
          {view === "month" ? (
            <MonthView days={days} byDay={byDay} selected={selected} onSelect={setSelected} />
          ) : view === "week" && !wide ? (
            <WeekList
              days={days}
              items={items}
              loading={range.isLoading}
              onOpen={openItem}
              onDay={showDay}
            />
          ) : (
            <TimeGrid
              key={view}
              days={days}
              items={items}
              onOpen={openItem}
              onDay={showDay}
              onAdd={(starts_at, ends_at) => setOpen({ event: { starts_at, ends_at } })}
            />
          )}
        </section>

        {/* Stays beside the calendar, clear of the page bar; taller than the window, it scrolls. */}
        <div
          data-testid="calendar-side"
          className="side-panel moves-with-bar grid grid-cols-[minmax(0,1fr)] content-start gap-4 lg:rounded-[1rem]"
        >
          <DeviceOffer />
          <InvitationsPanel
            onOpen={(ev) => {
              setSelected(localParts(ev.starts_at).date);
              setOpen({ event: { id: ev.id } });
            }}
          />
          {/* The other views show the days in full already. */}
          {view === "month" && (
            <DayAgenda
              day={selected}
              items={byDay.get(selected) ?? []}
              loading={range.isLoading}
              onOpen={openItem}
              onAdd={() => setOpen({ event: { starts_at: selected } })}
            />
          )}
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
            <li key={o.id} className="@container">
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
  // A new event only carries its day in `starts_at`, its time when the member pointed at one, and
  // `ends_at` when they dragged over the hours.
  if (!ev.id) {
    const [day = isoDay(), time = "09:00"] = (ev.starts_at ?? isoDay()).split("T");
    const [endDay, endTime] = ev.ends_at?.split("T") ?? [];
    const end = endDay && endTime ? { date: endDay, time: endTime } : anHourLater(`${day}T${time}`);
    return {
      title: "",
      allDay: false,
      startDate: day,
      startTime: time,
      endDate: end.date,
      endTime: end.time,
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
    if (!v || !f.startDate) return setF({ ...f, startDate: v });
    // The end moves along: another day doesn't make the event longer.
    const days = Math.round((+parseDay(v) - +parseDay(f.startDate)) / 86_400_000);
    setF({ ...f, startDate: v, endDate: addDays(f.endDate || f.startDate, days) });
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
