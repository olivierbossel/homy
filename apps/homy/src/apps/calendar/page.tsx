import {
  CALENDAR_VIEWS,
  type Calendar,
  type CalendarEvent,
  type CalendarView,
  type CopiedEvent,
  eventAt,
  isoDay,
  type Occurrence,
  useAppEnabled,
  useCalendar,
  useCalendars,
  useCreateEvent,
  useDefaultSpace,
  useEvent,
  useImportIcs,
  useIsGuest,
  useMe,
  useRecentItem,
  useSkipOccurrence,
  useUpdateEvent,
  viewDays,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import {
  Download,
  Loader2,
  Lock,
  Pencil,
  Plus,
  RefreshCw,
  Settings2,
  SkipForward,
  SquareCheckBig,
  Trash2,
} from "lucide-react";
import { Fragment, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenuButton } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { shareEntry } from "@/components/share/ways";
import { SourceDocumentLink } from "@/components/source-document-link";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";
import { useOpenParam } from "@/lib/open-param";
import { useUserSettings } from "@/lib/user-settings";
import { CalendarList, CalendarPicker, CalendarSettingsDialog } from "./calendars";
import { DeleteEventDialog } from "./delete-event";
import { EventDetails, whenOf } from "./event-details";
import { EventFieldRows, type EventFields, eventBody, fieldsFrom, localParts } from "./event-form";
import {
  type NewAt,
  useDefaultCalendar,
  useFreeTimeActions,
  usePasteAction,
  useWritableCalendars,
} from "./free-time-menu";
import { DuplicateContext, sharedEvent, useEventActions } from "./occurrence";
import { DayAgenda, onDay, PeriodPanel, periodLabel, useShowTasks, useView } from "./period";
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

// ---------------------------------------------------------------- page

type Open = {
  event: Partial<CalendarEvent> | null;
  occurrence?: Occurrence;
  /** The day of the occurrence a link asks for. */
  date?: string;
  /** A new event filled like this one. */
  copy?: CalendarEvent;
} | null;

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
    setOpen({ event: { id: linked.id }, date: linked.date });
  }, [linked]);
  const userSettings = useUserSettings();
  const [feedOpen, setFeedOpen] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const importIcs = useImportIcs();
  // The calendar the next .ics import goes to (when none, the default one of the space new items go to).
  const importInto = useRef<string | undefined>(undefined);
  /** The calendars picked first in the dialog that shares them by link; closed when null. */
  const guest = useIsGuest();
  const [settingsOf, setSettingsOf] = useState<Calendar | null>(null);
  const calendars = useCalendars();
  // Keep the open settings in step with the list after each change.
  const settings = settingsOf
    ? (calendars.data?.find((c) => c.id === settingsOf.id) ?? null)
    : null;

  const [view, setView] = useView();
  const days = useMemo(() => viewDays(view, selected), [view, selected]);
  const todoOn = useAppEnabled("todo");
  const [showTasks, setShowTasks] = useShowTasks();
  const range = useCalendar(
    days[0] ?? today,
    days[days.length - 1] ?? today,
    "all",
    todoOn && showTasks,
  );
  const items = range.data ?? [];
  const openItem = (o: Occurrence) => {
    if (o.kind === "invoice") navigate({ to: "/money/bills" });
    else if (o.kind === "birthday")
      navigate({ to: "/contacts", search: { open: o.ref_id } as never });
    else if (o.kind === "todo") navigate({ to: "/todo", search: { open: o.ref_id } as never });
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
  const freeActions = useFreeTimeActions({
    view,
    onNew: ({ at, calendarId, allDay }: NewAt) =>
      setOpen({ event: { starts_at: at, calendar_id: calendarId, all_day: allDay } }),
    onView: (v, day) => {
      setSelected(day);
      setView(v);
    },
  });
  const paste = usePasteAction();
  const duplicate = useCallback(
    (copy: CopiedEvent) => setOpen({ event: {}, copy: eventAt(copy) }),
    [],
  );

  return (
    <DuplicateContext value={duplicate}>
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
            paste(selected),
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
            todoOn && {
              label: t("calendar.showTasks"),
              icon: SquareCheckBig,
              checked: showTasks,
              onSelect: () => setShowTasks(!showTasks),
            },
            !guest &&
              shareEntry(t, {
                name: t("calendar.links.title"),
                title: t("calendar.links.title"),
                lists: { app: "calendar", ids: [] },
              }),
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
          <PeriodPanel
            view={view}
            selected={selected}
            onSelect={setSelected}
            onView={setView}
            items={items}
            loading={range.isLoading}
            onOpen={openItem}
            onAdd={(starts_at, ends_at) => setOpen({ event: { starts_at, ends_at } })}
            freeActions={freeActions}
          />

          {/* Stays beside the calendar, clear of the page bar; taller than the window, it scrolls. */}
          <div
            data-testid="calendar-side"
            className="side-panel moves-with-bar grid grid-cols-[minmax(0,1fr)] content-start gap-4 lg:rounded-[1rem]"
          >
            <DeviceOffer />
            <InvitationsPanel
              onOpen={(ev) => {
                const { date } = localParts(ev.starts_at);
                setSelected(date);
                setOpen({ event: { id: ev.id }, date });
              }}
            />
            {/* The other views show the days in full already. */}
            {view === "month" && (
              <DayAgenda
                day={selected}
                items={onDay(items, selected)}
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

        <EventDialog open={open} items={items} onClose={() => setOpen(null)} />
        <CalendarSettingsDialog c={settings} onClose={() => setSettingsOf(null)} />
        <SyncDialog open={feedOpen} onClose={() => setFeedOpen(false)} />
      </div>
    </DuplicateContext>
  );
}

// ---------------------------------------------------------------- event sheet

type Form = EventFields & {
  calendarId: string;
  /** null on a new event until the member changes them: the calendar's defaults apply. */
  reminders: number[] | null;
  guests: GuestRow[];
  meetingUrl: string | null;
};

const formFrom = (ev: Partial<CalendarEvent>, defaultCal: string): Form => ({
  ...fieldsFrom(ev),
  calendarId: ev.calendar_id ?? defaultCal,
  reminders: ev.id ? (ev.reminders ?? []) : null,
  guests: (ev.guests ?? []).map((g) => ({
    email: g.email,
    name: g.name,
    partstat: g.partstat as GuestRow["partstat"],
    user_id: g.user_id,
  })),
  meetingUrl: ev.meeting_url ?? null,
});

/** An event opened by a link rather than from the calendar, as its first occurrence. */
function occurrenceOf(ev: CalendarEvent): Occurrence {
  const last = ev.all_day ? new Date(+new Date(ev.ends_at) - 1).toISOString() : ev.ends_at;
  return {
    id: ev.id,
    ref_id: ev.id,
    kind: "event",
    title: ev.title,
    starts_at: ev.starts_at,
    ends_at: ev.ends_at,
    all_day: ev.all_day,
    date: localParts(ev.starts_at).date,
    end_date: localParts(last).date,
    location: ev.location,
    meeting_url: ev.meeting_url,
    recurring: !!ev.rrule,
    calendar_id: ev.calendar_id,
    space_id: ev.space_id,
  };
}

/** The view and the form take each other's place gently. */
const SHOWS = "animate-in fade-in-0 duration-150 motion-reduce:animate-none";

/** An event to read, then to change with Edit; a new one opens on its form. */
function EventDialog({
  open: asked,
  items,
  onClose,
}: {
  open: Open;
  /** What the calendar shows: a link's occurrence is found there. */
  items: Occurrence[];
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  // Closed, it keeps what it shows until it has faded away.
  const open = useLeaving(asked).value;
  const id = open?.event?.id ?? null;
  const loaded = useEvent(id);
  const existing = id ? loaded.data : undefined;
  const create = useCreateEvent();
  const update = useUpdateEvent();
  const skip = useSkipOccurrence();
  const [confirm, setConfirm] = useState(false);
  const [editing, setEditing] = useState(false);
  // Whatever opens is read first.
  // biome-ignore lint/correctness/useExhaustiveDependencies: open is watched, not read
  useEffect(() => setEditing(false), [open]);
  const defaultSpace = useDefaultSpace();
  const cals = useCalendars().data;
  const defaultCal = useDefaultCalendar();
  const writable = useWritableCalendars();
  const eventActions = useEventActions();
  const [f, setF] = useState<Form>(() => formFrom({}, defaultCal));
  const meData = useMe().data;
  const me = meData?.user.id;
  const myEmail = meData?.user.email;

  /** The form of a new event like `ev`: my own, and nobody has answered it. */
  const copyFrom = (ev: CalendarEvent): Form => {
    const form = formFrom(ev, defaultCal);
    return {
      ...form,
      calendarId: writable.some((c) => c.id === ev.calendar_id) ? ev.calendar_id : defaultCal,
      guests: form.guests
        .filter((g) => g.email !== myEmail)
        .map(({ email, name }) => ({ email, name })),
    };
  };

  // Reset the form when another event opens; not when the calendars load, which would drop
  // what the member already typed.
  // biome-ignore lint/correctness/useExhaustiveDependencies: defaultCal and copyFrom are read, not watched
  useEffect(() => {
    if (!open) return;
    if (open.copy) setF(copyFrom(open.copy));
    else if (!id) setF(formFrom(open.event ?? {}, defaultCal));
    else if (existing) setF(formFrom(existing, defaultCal));
  }, [open, id, existing]);
  // A new event opened before the calendars loaded gets the default once they do.
  useEffect(() => {
    if (defaultCal) setF((prev) => (prev.calendarId ? prev : { ...prev, calendarId: defaultCal }));
  }, [defaultCal]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const busy = create.isPending || update.isPending;

  const submit = () => {
    const { body, rrule, problem } = eventBody(f);
    if (problem) {
      toast.error(t(problem));
      return;
    }
    const guests = f.guests.map(({ email, name }) => ({ email, name }));
    const sameGuests =
      !!existing &&
      guests.map((g) => g.email).join() === (existing.guests ?? []).map((g) => g.email).join();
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
          rrule: rrule === undefined ? (open?.copy?.rrule ?? null) : rrule,
          ...(f.calendarId ? { calendar_id: f.calendarId } : { space: defaultSpace }),
          ...(f.reminders && { reminders: f.reminders }),
          guests,
          meeting_url: f.meetingUrl,
        },
        { onSuccess: onClose, onError },
      );
  };

  // Without its occurrence in view, the event's first one is shown, and there is none to skip.
  const occ =
    open?.occurrence ??
    (open?.date
      ? items.find((o) => o.kind === "event" && o.ref_id === id && o.date === open.date)
      : undefined);
  const shown = occ ?? (existing && occurrenceOf(existing));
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
  const calendar = cals?.find((c) => c.id === existing?.calendar_id);
  const invite = myInvite(existing, me);
  const canEdit = !!calendar && writable.some((c) => c.id === calendar.id);
  const form = !id || (editing && canEdit);

  return (
    <Dialog open={!!asked} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="xl">
        <DialogHeader>
          <div className="flex min-h-(--control-sm) items-center gap-2 pr-8">
            <DialogTitle className="min-w-0 text-xl leading-tight font-medium">
              {id ? ((form ? existing : shown)?.title ?? "…") : t("calendar.new")}
            </DialogTitle>
            {existing && (
              <ItemMenuButton
                actions={[
                  ...(shown ? eventActions(shown) : []),
                  canEdit &&
                    shareEntry(t, sharedEvent(existing.id, existing.title, existing.space_id)),
                ]}
                label={t("itemMenu.actions", { name: existing.title })}
                className="size-(--control-sm)"
              />
            )}
          </div>
          {shown && <DialogDescription>{whenOf(shown, t, i18n.language)}</DialogDescription>}
        </DialogHeader>

        {id && !existing ? (
          <div className="px-6 pb-8">
            <Skeleton className="h-64 rounded-2xl" />
          </div>
        ) : form ? (
          <Fragment key="form">
            <DialogBody className={SHOWS}>
              <form
                id={`${ids}-form`}
                className="grid grid-cols-2 gap-4"
                onSubmit={(e) => {
                  e.preventDefault();
                  submit();
                }}
              >
                <EventFieldRows
                  ids={ids}
                  value={f}
                  onChange={(v) => setF((prev) => ({ ...prev, ...v }))}
                  autoFocus={!id}
                  recurring={recurring}
                />
                <MeetingField
                  className="col-span-2"
                  value={f.meetingUrl}
                  onChange={(meetingUrl) => setF((prev) => ({ ...prev, meetingUrl }))}
                  title={f.title}
                  startsAt={existing?.starts_at}
                  endsAt={existing?.ends_at}
                />
                <CalendarPicker
                  className="col-span-2"
                  value={f.calendarId}
                  onChange={(calendarId) => setF({ ...f, calendarId })}
                />
                <GuestsField
                  className="col-span-2"
                  value={f.guests}
                  organizer={existing?.organizer_email ?? myEmail}
                  onChange={(guests) => setF((prev) => ({ ...prev, guests }))}
                />
                <RemindersField
                  className="col-span-2"
                  value={
                    f.reminders ?? cals?.find((c) => c.id === f.calendarId)?.default_reminders ?? []
                  }
                  onChange={(reminders) => setF({ ...f, reminders })}
                />
                <div className="col-span-2 grid gap-2">
                  <Label htmlFor={`${ids}-notes`}>{t("calendar.notes")}</Label>
                  <Textarea
                    id={`${ids}-notes`}
                    value={f.notes}
                    onChange={(e) => setF({ ...f, notes: e.target.value })}
                    className="min-h-16 rounded-xl"
                  />
                </div>
                {id && <SourceDocumentLink target="event" id={id} />}
              </form>
            </DialogBody>
            <DialogActions>
              {existing && (
                <Button
                  type="button"
                  variant="ghost"
                  className="mr-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
                  onClick={() => setConfirm(true)}
                >
                  <Trash2 />
                  <span className="max-sm:sr-only">
                    {recurring ? t("calendar.deleteSeries") : t("calendar.delete")}
                  </span>
                </Button>
              )}
              {existing && (
                <Button
                  type="button"
                  variant="ghost"
                  className="h-11 rounded-full px-4"
                  onClick={() => {
                    setF(formFrom(existing, defaultCal));
                    setEditing(false);
                  }}
                >
                  {t("calendar.cancel")}
                </Button>
              )}
              <Button
                type="submit"
                form={`${ids}-form`}
                className="h-11 rounded-full px-6"
                disabled={busy}
              >
                {busy && <Loader2 className="animate-spin" />}
                {id ? t("calendar.save") : t("calendar.create")}
              </Button>
            </DialogActions>
          </Fragment>
        ) : (
          existing &&
          shown && (
            <Fragment key="view">
              <DialogBody className={SHOWS}>
                {calendar?.read_only && (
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
                    <AnswerButtons
                      id={existing.id}
                      current={invite.partstat as GuestRow["partstat"]}
                    />
                  </div>
                )}
                <EventDetails
                  o={shown}
                  calendar={calendar}
                  spaceId={calendar?.space_id}
                  rrule={existing.rrule}
                  notes={existing.notes}
                  reminders={calendar ? existing.reminders : []}
                >
                  {f.guests.length > 0 && (
                    <GuestsField
                      value={f.guests}
                      organizer={existing.organizer_email ?? myEmail}
                      readOnly
                      onChange={() => {}}
                    />
                  )}
                </EventDetails>
                <SourceDocumentLink target="event" id={existing.id} />
                {recurring && occ && canEdit && (
                  <Button
                    variant="outline"
                    className="h-11 w-fit rounded-full px-5"
                    disabled={skip.isPending}
                    onClick={() =>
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
              </DialogBody>
              {canEdit && (
                <DialogActions>
                  <Button
                    type="button"
                    variant="ghost"
                    className="mr-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
                    onClick={() => setConfirm(true)}
                  >
                    <Trash2 />
                    <span className="max-sm:sr-only">
                      {recurring ? t("calendar.deleteSeries") : t("calendar.delete")}
                    </span>
                  </Button>

                  <Button
                    type="button"
                    className="h-11 rounded-full px-6"
                    onClick={() => setEditing(true)}
                  >
                    <Pencil />
                    {t("contacts.edit")}
                  </Button>
                </DialogActions>
              )}
            </Fragment>
          )
        )}

        <DeleteEventDialog
          open={confirm}
          event={existing && { id: existing.id, title: existing.title, recurring }}
          onClose={() => setConfirm(false)}
          onDeleted={onClose}
        />
      </DialogContent>
    </Dialog>
  );
}
