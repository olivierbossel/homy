import {
  type CalendarView,
  formatDate,
  isoDay,
  type Occurrence,
  parseDay,
  REPEATS,
  repeatOf,
  type SharedCalendarsInfo,
  type SharedEvent,
  sharedCalendarsUrl,
  useShareBase,
  useSharedCalendarsInfo,
  useSharedCalendarsUnlock,
  useSharedEvent,
  useSharedEventOps,
  useSharedRange,
  viewDays,
} from "@homy/core";
import { useParams } from "@tanstack/react-router";
import {
  CalendarDays,
  CalendarRange,
  Download,
  Expand,
  ExternalLink,
  Loader2,
  MapPin,
  Pencil,
  Plus,
  Repeat as RepeatIcon,
  SkipForward,
  Trash2,
  Video,
} from "lucide-react";
import { useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare, colorStyle } from "@/components/color-picker";
import type { ItemActions } from "@/components/item-menu";
import { LinkGate, useGrant } from "@/components/link-gate";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";
import { DeleteEventDialog } from "./delete-event";
import { EventFieldRows, eventBody, fieldsFrom } from "./event-form";
import { placeUrl, timeOf, type VisitorCalendar, VisitorContext } from "./occurrence";
import { DayAgenda, onDay, PeriodPanel, useView } from "./period";

type Calendars = SharedCalendarsInfo["calendars"];
type Ops = ReturnType<typeof useSharedEventOps>;

/**
 * What a link to calendars shows to anyone holding it, without an account: their events by month,
 * week or day, to read and (when the link allows it) save, add, change and delete. A link with a
 * password asks for it first.
 */
export function SharedCalendarsPage() {
  const { t } = useTranslation();
  const { token } = useParams({ strict: false }) as { token: string };
  const [grant, setGrant] = useGrant(`homy.calendars.${token}`);
  return (
    <LinkGate
      module="calendar"
      title={t("calendar.links.protected")}
      info={useSharedCalendarsInfo(token, grant)}
      onPassword={useSharedCalendarsUnlock(token)}
      onGrant={setGrant}
    >
      {(info) => <SharedCalendars token={token} grant={grant} info={info} />}
    </LinkGate>
  );
}

/** A new event (its day or time, until when), or one to change. */
type Editing = { id?: string; starts_at?: string; ends_at?: string; all_day?: boolean } | null;

function SharedCalendars({
  token,
  grant,
  info,
}: {
  token: string;
  grant: string | null;
  info: SharedCalendarsInfo;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const today = isoDay();
  const [selected, setSelected] = useState(today);
  const [view, setView] = useView();
  const days = useMemo(() => viewDays(view, selected), [view, selected]);
  const range = useSharedRange(token, grant, days[0] ?? today, days[days.length - 1] ?? today);
  const ops = useSharedEventOps(token, grant);
  const [hidden, setHidden] = useState<string[]>([]);
  const [open, setOpen] = useState<Occurrence | null>(null);
  const [editing, setEditing] = useState<Editing>(null);
  const [deleting, setDeleting] = useState<Occurrence | null>(null);

  const { calendars } = info;
  const editable = calendars.filter((c) => c.can_edit);
  const items = useMemo(
    () => (range.data ?? []).filter((o) => !hidden.includes(o.calendar_id ?? "")),
    [range.data, hidden],
  );
  const canEdit = (o: Occurrence) => editable.some((c) => c.id === o.calendar_id);
  const add = (starts_at: string, ends_at?: string) => setEditing({ starts_at, ends_at });
  const skip = (o: Occurrence) =>
    void ops
      .skip(o.ref_id, o.starts_at)
      .then(() => {
        toast.success(t("calendar.skipped"));
        setOpen(null);
      })
      .catch((e) => toast.error(errorMessage(e, t)));

  const visitor: VisitorCalendar = {
    calendarName: (id) => calendars.find((c) => c.id === id)?.name,
    actions: (o, onOpen) => {
      const place = placeUrl(o.location);
      const meeting = o.meeting_url;
      return [
        !!onOpen && { label: t("itemMenu.open"), icon: Expand, onSelect: onOpen },
        !!meeting && {
          label: t("calendar.menu.join"),
          icon: Video,
          onSelect: () => void openLink(meeting),
        },
        place && {
          label: place.link ? t("calendar.menu.openPlace") : t("calendar.menu.map"),
          icon: place.link ? ExternalLink : MapPin,
          onSelect: () => void openLink(place.url),
        },
        canEdit(o) && {
          label: t("contacts.edit"),
          icon: Pencil,
          onSelect: () => setEditing({ id: o.ref_id }),
        },
        canEdit(o) &&
          o.recurring && {
            label: t("calendar.skip"),
            icon: SkipForward,
            onSelect: () => skip(o),
          },
        canEdit(o) && {
          label: o.recurring ? t("calendar.deleteSeries") : t("calendar.delete"),
          icon: Trash2,
          destructive: true,
          separated: true,
          onSelect: () => setDeleting(o),
        },
      ];
    },
  };
  const freeActions = (at: string): ItemActions => {
    const day = at.slice(0, 10);
    const show = (v: CalendarView) => () => {
      setSelected(day);
      setView(v);
    };
    return [
      editable.length > 0 && { label: t("calendar.new"), icon: Plus, onSelect: () => add(at) },
      view !== "day" && {
        label: t("calendar.openDay", {
          day: parseDay(day).toLocaleDateString(i18n.language, { dateStyle: "full" }),
        }),
        icon: CalendarDays,
        separated: editable.length > 0,
        onSelect: show("day"),
      },
      view !== "week" && {
        label: t("calendar.menu.showWeek"),
        icon: CalendarRange,
        onSelect: show("week"),
      },
    ];
  };

  return (
    <VisitorContext value={visitor}>
      <div className="mx-auto grid min-h-dvh max-w-6xl grid-cols-[minmax(0,1fr)] content-start gap-6 p-4 sm:p-8">
        <header className="flex flex-wrap items-center justify-between gap-4">
          <Logo />
          <p className="text-sm text-muted-foreground">{t("share.sharedWithYou")}</p>
        </header>
        <main className="grid grid-cols-[minmax(0,1fr)] gap-4">
          <div className="flex flex-wrap items-center justify-between gap-3 px-2">
            <h1 className="min-w-0 text-2xl font-light tracking-tight break-words">
              {calendars.map((c) => c.name).join(", ")}
            </h1>
            <div className="flex flex-wrap items-center gap-2">
              <Tabs value={view} onValueChange={(v) => setView(v as CalendarView)}>
                <TabsList aria-label={t("calendar.view")}>
                  {(["month", "week", "day"] as const).map((v) => (
                    <TabsTrigger key={v} value={v}>
                      {t(`calendar.views.${v}`)}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </Tabs>
              {info.allow_download && (
                <Button asChild variant={editable.length > 0 ? "outline" : "default"}>
                  <a
                    href={sharedCalendarsUrl(base, token, "calendar.ics", { grant })}
                    title={t("calendar.links.saveHint")}
                  >
                    <Download />
                    {t("calendar.links.saveAll")}
                  </a>
                </Button>
              )}
              {editable.length > 0 && (
                <Button onClick={() => add(selected)}>
                  <Plus />
                  {t("calendar.new")}
                </Button>
              )}
            </div>
          </div>
          {calendars.length > 1 && (
            <fieldset className="flex flex-wrap gap-2 px-2">
              <legend className="sr-only">{t("calendar.links.shown")}</legend>
              {calendars.map((c) => {
                const shown = !hidden.includes(c.id);
                return (
                  <Button
                    key={c.id}
                    variant="outline"
                    className="h-(--control-sm) rounded-full px-4"
                    aria-pressed={shown}
                    onClick={() =>
                      setHidden(shown ? [...hidden, c.id] : hidden.filter((id) => id !== c.id))
                    }
                  >
                    <span
                      aria-hidden
                      style={colorStyle(c.color)}
                      className={cn(
                        "size-3.5 rounded-[3px] ring-1 ring-inset",
                        shown ? "bg-(--cal-bg) ring-(--cal-edge)" : "ring-input",
                      )}
                    />
                    <span className={cn(!shown && "text-muted-foreground")}>{c.name}</span>
                  </Button>
                );
              })}
            </fieldset>
          )}
          {range.isError && (
            <p className="px-2 text-sm text-muted-foreground">{t("errors.generic")}</p>
          )}
          <PeriodPanel
            view={view}
            selected={selected}
            onSelect={setSelected}
            onView={setView}
            items={items}
            loading={range.isLoading}
            onOpen={setOpen}
            onAdd={editable.length > 0 ? add : undefined}
            freeActions={freeActions}
          />
          {/* The other views show the days in full already. */}
          {view === "month" && (
            <DayAgenda
              day={selected}
              items={onDay(items, selected)}
              loading={range.isLoading}
              onOpen={setOpen}
              onAdd={editable.length > 0 ? () => add(selected) : undefined}
            />
          )}
        </main>
        {info.expires_at && (
          <p className="text-center text-xs text-muted-foreground">
            {t("share.expires", {
              date: new Date(info.expires_at).toLocaleDateString(i18n.language),
            })}
          </p>
        )}
      </div>

      <Dialog open={!!open && !editing} onOpenChange={(o) => !o && setOpen(null)}>
        {open && (
          <EventCard
            token={token}
            grant={grant}
            o={open}
            calendar={calendars.find((c) => c.id === open.calendar_id)}
            canEdit={canEdit(open)}
            onEdit={() => setEditing({ id: open.ref_id })}
            onSkip={() => skip(open)}
            onDelete={() => setDeleting(open)}
          />
        )}
      </Dialog>
      <Dialog open={!!editing} onOpenChange={(o) => !o && setEditing(null)}>
        {editing && (
          <EventEditor
            key={editing.id ?? "new"}
            token={token}
            grant={grant}
            start={editing}
            calendars={editable.filter((c) => editing.id || !hidden.includes(c.id))}
            fallback={editable}
            notes={info.include_notes}
            ops={ops}
            onDone={() => {
              setEditing(null);
              setOpen(null);
            }}
          />
        )}
      </Dialog>
      <DeleteEventDialog
        open={!!deleting}
        event={
          deleting
            ? { id: deleting.ref_id, title: deleting.title, recurring: deleting.recurring }
            : undefined
        }
        remove={ops.remove}
        onClose={() => setDeleting(null)}
        onDeleted={() => {
          setOpen(null);
          toast.success(t("calendar.links.deleted"));
        }}
      />
    </VisitorContext>
  );
}

/** What an occurrence is about, for a visitor to read. */
function EventCard({
  token,
  grant,
  o,
  calendar,
  canEdit,
  onEdit,
  onSkip,
  onDelete,
}: {
  token: string;
  grant: string | null;
  o: Occurrence;
  calendar: Calendars[number] | undefined;
  canEdit: boolean;
  onEdit: () => void;
  onSkip: () => void;
  onDelete: () => void;
}) {
  const { t, i18n } = useTranslation();
  const event = useSharedEvent(token, grant, o.ref_id).data;
  const loc = i18n.language;
  const place = placeUrl(o.location);
  const meeting = o.meeting_url;
  const days =
    o.end_date === o.date
      ? formatDate(o.date, loc)
      : `${formatDate(o.date, loc)} – ${formatDate(o.end_date, loc)}`;
  const time = o.all_day
    ? t("calendar.allDay")
    : `${timeOf(o.starts_at, loc)} – ${timeOf(o.ends_at, loc)}`;
  const repeat = repeatOf(event?.rrule);
  return (
    <DialogContent size="lg">
      <DialogHeader>
        <DialogTitle className="pr-8 text-xl leading-tight font-medium">{o.title}</DialogTitle>
        <DialogDescription>
          {days} · {time}
        </DialogDescription>
      </DialogHeader>
      <DialogBody>
        <div className="grid gap-4 text-sm">
          {calendar && (
            <p className="flex items-center gap-2">
              <ColorSquare color={calendar.color} />
              {calendar.name}
            </p>
          )}
          {o.recurring && (
            <p className="flex items-center gap-2">
              <RepeatIcon className="size-4 shrink-0 text-muted-foreground" aria-hidden />
              {repeat === "custom" || !REPEATS.includes(repeat) || repeat === "none"
                ? t("calendar.repeat")
                : t(`calendar.repeats.${repeat}`)}
            </p>
          )}
          {place && (
            <p className="flex items-center gap-2">
              <MapPin className="size-4 shrink-0 text-muted-foreground" aria-hidden />
              <a
                href={place.url}
                target="_blank"
                rel="noreferrer noopener"
                className="min-w-0 break-words underline-offset-4 hover:underline"
              >
                {o.location}
              </a>
            </p>
          )}
          {meeting && (
            <Button
              variant="outline"
              className="w-fit rounded-full"
              onClick={() => void openLink(meeting)}
            >
              <Video />
              {t("calendar.meeting.join")}
            </Button>
          )}
          {event?.notes && <p className="break-words whitespace-pre-wrap">{event.notes}</p>}
        </div>
      </DialogBody>
      {canEdit && (
        <DialogFooter>
          <Button
            variant="ghost"
            className="text-destructive hover:text-destructive sm:mr-auto"
            onClick={onDelete}
          >
            <Trash2 />
            {o.recurring ? t("calendar.deleteSeries") : t("calendar.delete")}
          </Button>
          {o.recurring && (
            <Button variant="outline" onClick={onSkip}>
              <SkipForward />
              {t("calendar.skip")}
            </Button>
          )}
          <Button onClick={onEdit}>
            <Pencil />
            {t("contacts.edit")}
          </Button>
        </DialogFooter>
      )}
    </DialogContent>
  );
}

/** Add or change an event, with the fields a visitor sees. */
function EventEditor({
  token,
  grant,
  start,
  ...rest
}: {
  token: string;
  grant: string | null;
  start: NonNullable<Editing>;
} & EditorProps) {
  const { t } = useTranslation();
  const loaded = useSharedEvent(token, grant, start.id ?? null);
  return (
    <DialogContent size="xl">
      <DialogHeader>
        <DialogTitle className="pr-8 text-xl leading-tight font-medium">
          {start.id ? (loaded.data?.title ?? "…") : t("calendar.new")}
        </DialogTitle>
      </DialogHeader>
      {start.id && !loaded.data ? (
        loaded.isError ? (
          <p className="text-sm text-muted-foreground">{errorMessage(loaded.error, t)}</p>
        ) : (
          <Skeleton className="h-64 rounded-2xl" />
        )
      ) : (
        <EventForm event={loaded.data} start={start} {...rest} />
      )}
    </DialogContent>
  );
}

interface EditorProps {
  /** Where a new event can go: the calendars shown… */
  calendars: Calendars;
  /** …or any the visitor can change, when none of them is shown. */
  fallback: Calendars;
  notes: boolean;
  ops: Ops;
  onDone: () => void;
}

function EventForm({
  event,
  start,
  calendars,
  fallback,
  notes,
  ops,
  onDone,
}: { event: SharedEvent | undefined; start: NonNullable<Editing> } & EditorProps) {
  const { t } = useTranslation();
  const ids = useId();
  const targets = calendars.length > 0 ? calendars : fallback;
  const [f, setF] = useState(() => fieldsFrom(event ?? start));
  const [to, setTo] = useState(targets[0]?.id ?? "");
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    const { body, rrule, problem } = eventBody(f);
    if (problem) {
      toast.error(t(problem));
      return;
    }
    const sent = { ...body, ...(rrule !== undefined && { rrule }) };
    setBusy(true);
    try {
      if (event) await ops.change(event.id, sent);
      else await ops.add({ ...sent, calendar_id: to });
      onDone();
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <DialogBody>
        <form
          id={`${ids}-form`}
          className="grid grid-cols-2 gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <EventFieldRows
            ids={ids}
            value={f}
            onChange={(v) => setF((prev) => ({ ...prev, ...v }))}
            autoFocus={!event}
            recurring={!!event?.rrule}
          />
          {!event && targets.length > 1 && (
            <div className="col-span-2 grid content-start gap-2">
              <Label htmlFor={`${ids}-calendar`}>{t("calendar.calendars.calendar")}</Label>
              <Select value={to} onValueChange={setTo}>
                <SelectTrigger id={`${ids}-calendar`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {targets.map((c) => (
                    <SelectItem key={c.id} value={c.id}>
                      <ColorSquare color={c.color} />
                      {c.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
          {notes && (
            <div className="col-span-2 grid gap-2">
              <Label htmlFor={`${ids}-notes`}>{t("calendar.notes")}</Label>
              <Textarea
                id={`${ids}-notes`}
                value={f.notes}
                onChange={(e) => setF({ ...f, notes: e.target.value })}
                className="min-h-16 rounded-xl"
              />
            </div>
          )}
        </form>
      </DialogBody>
      <DialogActions>
        <Button
          type="submit"
          form={`${ids}-form`}
          className="h-11 rounded-full px-6"
          disabled={busy}
        >
          {busy && <Loader2 className="animate-spin" />}
          {event ? t("calendar.save") : t("calendar.create")}
        </Button>
      </DialogActions>
    </>
  );
}
