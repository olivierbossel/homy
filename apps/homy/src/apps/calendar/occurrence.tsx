import {
  formatMoney,
  type Occurrence,
  useCalendars,
  useIsMarked,
  useSkipOccurrence,
  useSpaceOf,
} from "@homy/core";
import {
  AlertTriangle,
  Cake,
  Expand,
  MapPin,
  Receipt,
  Repeat as RepeatIcon,
  SkipForward,
  Trash2,
} from "lucide-react";
import { type ReactElement, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { SpaceMark, useSpaceCard, useSpaceName } from "@/components/spaces";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { DeleteEventDialog } from "./delete-event";

export function timeOf(iso: string, locale: string): string {
  return new Date(iso).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
}

export function kindIcon(kind: string) {
  if (kind === "invoice") return <Receipt className="size-3.5 shrink-0" />;
  if (kind === "renewal") return <RepeatIcon className="size-3.5 shrink-0" />;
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

/** An item's calendar and its space, when that is marked, and both after its title (`words`). */
export function useWhere() {
  const calendars = useCalendars().data;
  const of = useSpaceOf();
  const isMarked = useIsMarked();
  const nameOf = useSpaceName();
  return (o: Occurrence) => {
    const space = isMarked(o.space_id) ? of(o.space_id).space : undefined;
    const calendar = calendars?.find((c) => c.id === o.calendar_id)?.name;
    // A calendar often has its space's name: say it once.
    const names = new Set([calendar, space && nameOf(space)].filter(Boolean));
    return { calendar, space, words: [o.title, ...names].join(" · ") };
  };
}

/**
 * What a member can do to an item from its context menu: open it, skip it when it repeats, see who
 * sees it, and delete it. Changes are only offered on events of a calendar they can write to.
 */
export function useOccurrenceActions(): {
  actions: (o: Occurrence, onOpen?: () => void) => ItemActions;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const card = useSpaceCard();
  const calendars = useCalendars().data;
  const skip = useSkipOccurrence();
  const [deleting, setDeleting] = useState<Occurrence | null>(null);
  return {
    actions: (o, onOpen) => {
      const calendar = calendars?.find((c) => c.id === o.calendar_id);
      const mayChange =
        !!onOpen && o.kind === "event" && !o.invited && !!calendar && !calendar.read_only;
      return [
        !!onOpen && { label: t("itemMenu.open"), icon: Expand, onSelect: onOpen },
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
        card.action(o.space_id),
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
