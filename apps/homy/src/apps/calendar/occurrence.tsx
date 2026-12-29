import {
  type CopiedEvent,
  formatMoney,
  type Occurrence,
  useCalendars,
  useCopyEvent,
  useIsMarked,
  useReadEvent,
  useSkipOccurrence,
  useSpaceOf,
  useUpdateEvent,
} from "@homy/core";
import {
  AlertTriangle,
  Cake,
  CalendarSync,
  Copy,
  CopyPlus,
  Expand,
  ExternalLink,
  MapPin,
  Receipt,
  Repeat as RepeatIcon,
  SkipForward,
  SquareCheckBig,
  Trash2,
  Video,
} from "lucide-react";
import { createContext, type ReactElement, type ReactNode, useContext, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { openShare, type Shareable } from "@/components/share/store";
import { shareEntry } from "@/components/share/ways";
import { SpaceMark, useSpaceCard, useSpaceName } from "@/components/spaces";
import { errorMessage } from "@/lib/errors";
import { mapUrl } from "@/lib/map";
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";
import { DeleteEventDialog } from "./delete-event";
import { useCalendarActions, useWritableCalendars } from "./free-time-menu";

export function timeOf(iso: string, locale: string): string {
  return new Date(iso).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
}

export function kindIcon(kind: string) {
  if (kind === "invoice") return <Receipt className="size-3.5 shrink-0" />;
  if (kind === "renewal") return <RepeatIcon className="size-3.5 shrink-0" />;
  if (kind === "todo") return <SquareCheckBig className="size-3.5 shrink-0" />;
  if (kind === "birthday") return <Cake className="size-3.5 shrink-0" />;
  if (kind === "cancel_by")
    return <AlertTriangle className="size-3.5 shrink-0 text-warning-foreground" />;
  return null;
}

/** The number of a day, today's in ink. */
export function DayNumber({
  day,
  isToday,
  className,
}: {
  day: string;
  isToday: boolean;
  className?: string;
}) {
  return (
    <span
      className={cn(
        "grid size-7 place-items-center self-start rounded-full text-sm tabular-nums",
        className,
        isToday && "bg-primary font-medium text-primary-foreground",
      )}
    >
      {Number(day.slice(8))}
    </span>
  );
}

/** Where a visitor with a link sees the events, what they can do to them and where they are. */
export interface VisitorCalendar {
  actions: (o: Occurrence, onOpen?: () => void) => ItemActions;
  calendarName: (id: string) => string | undefined;
}
export const VisitorContext = createContext<VisitorCalendar | null>(null);

/** An item's calendar and its space, when that is marked, and both after its title (`words`). */
export function useWhere() {
  const calendars = useCalendars().data;
  const of = useSpaceOf();
  const isMarked = useIsMarked();
  const nameOf = useSpaceName();
  const visitor = useContext(VisitorContext);
  return (o: Occurrence) => {
    const space = isMarked(o.space_id) ? of(o.space_id).space : undefined;
    const calendar = visitor
      ? visitor.calendarName(o.calendar_id ?? "")
      : calendars?.find((c) => c.id === o.calendar_id)?.name;
    // A calendar often has its space's name: say it once.
    const names = new Set([calendar, space && nameOf(space)].filter(Boolean));
    return { calendar, space, words: [o.title, ...names].join(" · ") };
  };
}

/** Opens the form of a new event filled like another; only where there is such a form. */
export const DuplicateContext = createContext<((copy: CopiedEvent) => void) | null>(null);

/** Where an event's place leads: its own link, or a search on the map. */
export function placeUrl(location: string): { url: string; link: boolean } | null {
  const place = location.trim();
  if (!place) return null;
  if (/^https?:\/\/\S+$/i.test(place)) return { url: place, link: true };
  return {
    url: mapUrl(place),
    link: false,
  };
}

/** An event, for the Share window. A series goes as a whole. */
export const sharedEvent = (id: string, name: string, spaceId: string): Shareable => ({
  name,
  people: { kind: "event", id, spaceId },
});

/** Join an event, see where it is, and take it to another day: what changes nothing to it. */
export function useEventActions(): (o: Occurrence) => ItemActions {
  const { t } = useTranslation();
  const onDuplicate = useContext(DuplicateContext);
  const copy = useCopyEvent();
  const read = useReadEvent();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  return (o) => {
    if (o.kind !== "event") return [];
    const { meeting_url: meeting } = o;
    const place = placeUrl(o.location);
    return [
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
      !!onDuplicate && {
        label: t("calendar.menu.duplicate"),
        icon: CopyPlus,
        onSelect: () => read.mutate(o, { onSuccess: onDuplicate, onError }),
      },
      {
        label: t("calendar.menu.copy"),
        icon: Copy,
        onSelect: () =>
          copy.mutate(o, {
            onSuccess: () => toast.success(t("calendar.menu.copied", { title: o.title })),
            onError,
          }),
      },
    ];
  };
}

/**
 * What a member can do to an item from its context menu: open it, join it, take it elsewhere, skip it
 * when it repeats, see who sees it, and delete it. Changes are only offered on events of a calendar
 * they can write to.
 */
export function useOccurrenceActions(): {
  actions: (o: Occurrence, onOpen?: () => void) => ItemActions;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const card = useSpaceCard();
  const calendars = useCalendars().data;
  const skip = useSkipOccurrence();
  const update = useUpdateEvent();
  const writable = useWritableCalendars();
  const actionsOf = useCalendarActions();
  const eventActions = useEventActions();
  const [deleting, setDeleting] = useState<Occurrence | null>(null);
  const visitor = useContext(VisitorContext);
  if (visitor) return { actions: visitor.actions, dialog: null };
  return {
    actions: (o, onOpen) => {
      const calendar = calendars?.find((c) => c.id === o.calendar_id);
      const mayChange =
        !!onOpen && o.kind === "event" && !o.invited && !!calendar && !calendar.read_only;
      const others = writable.filter((c) => c.id !== o.calendar_id);
      const mayShare = mayChange && writable.length > others.length;
      const shared = sharedEvent(o.ref_id, o.title, o.space_id ?? calendar?.space_id ?? "");
      return [
        !!onOpen && { label: t("itemMenu.open"), icon: Expand, onSelect: onOpen },
        ...eventActions(o),
        mayChange &&
          writable.length > others.length &&
          others.length > 0 &&
          !o.detached && {
            label: t("calendar.menu.moveTo"),
            icon: CalendarSync,
            disabled: update.isPending,
            items: actionsOf(others, (c) => ({
              label: c.name,
              color: c.color,
              onSelect: () =>
                update.mutate(
                  { id: o.ref_id, calendar_id: c.id },
                  {
                    onSuccess: () => toast.success(t("calendar.menu.moved", { calendar: c.name })),
                    onError: (e) => toast.error(errorMessage(e, t)),
                  },
                ),
            })),
          },
        mayChange &&
          o.recurring && {
            label: t("calendar.skip"),
            icon: SkipForward,
            disabled: skip.isPending,
            onSelect: () =>
              skip.mutate(
                { id: o.ref_id, startsAt: o.starts_at },
                {
                  onSuccess: () => toast.success(t("calendar.skipped")),
                  onError: (e) => toast.error(errorMessage(e, t)),
                },
              ),
          },
        mayShare && shareEntry(t, shared),
        card.action(o.space_id, mayShare && (() => openShare(shared))),
        mayChange && {
          label: o.recurring ? t("calendar.deleteSeries") : t("calendar.delete"),
          icon: Trash2,
          destructive: true,
          separated: true,
          onSelect: () => setDeleting(o),
        },
      ];
    },
    dialog: (
      <>
        {card.dialog}
        {deleting && (
          <DeleteEventDialog
            open
            event={{ id: deleting.ref_id, title: deleting.title, recurring: deleting.recurring }}
            onClose={() => setDeleting(null)}
          />
        )}
      </>
    ),
  };
}

/** The context menu of an item, wherever it shows. */
export function OccurrenceMenu({
  o,
  onOpen,
  children,
}: {
  o: Occurrence;
  onOpen?: () => void;
  children: ReactElement;
}) {
  const menu = useOccurrenceActions();
  return (
    <>
      <ItemMenu actions={menu.actions(o, onOpen)}>{children}</ItemMenu>
      {menu.dialog}
    </>
  );
}

export function OccurrenceRow({ o, onOpen }: { o: Occurrence; onOpen?: () => void }) {
  const { t, i18n } = useTranslation();
  const where = useWhere()(o);
  const when = o.all_day
    ? t("calendar.allDay")
    : `${timeOf(o.starts_at, i18n.language)} – ${timeOf(o.ends_at, i18n.language)}`;
  const body = (
    <>
      <span
        className={cn(
          "shrink-0 text-sm text-muted-foreground tabular-nums @[22rem]:w-28 @[22rem]:pt-0.5",
          // Where room is short, the time stands over the title.
          o.kind === "event" ? "@max-[22rem]:w-full @max-[22rem]:text-xs" : "pt-0.5",
        )}
      >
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
  const cls =
    "flex w-full flex-wrap items-start gap-x-3 @[22rem]:flex-nowrap rounded-row px-3 py-3 text-left";
  return (
    <OccurrenceMenu o={o} onOpen={onOpen}>
      {onOpen ? (
        <button type="button" onClick={onOpen} className={cn(cls, "transition hover:bg-accent")}>
          {body}
        </button>
      ) : (
        <div className={cls}>{body}</div>
      )}
    </OccurrenceMenu>
  );
}
