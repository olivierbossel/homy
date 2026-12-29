import { formatDate, type Occurrence, REPEATS, repeatOf } from "@homy/core";
import type { TFunction } from "i18next";
import { Bell, MapPin, Repeat as RepeatIcon, Video } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ColorSquare } from "@/components/color-picker";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { openLink } from "@/platform/open-link";
import { placeUrl, timeOf } from "./occurrence";
import { reminderLabel } from "./reminders";

/** The days and hours of an occurrence, in words. */
export function whenOf(o: Occurrence, t: TFunction, locale: string): string {
  const days =
    o.end_date === o.date
      ? formatDate(o.date, locale)
      : `${formatDate(o.date, locale)} – ${formatDate(o.end_date, locale)}`;
  const time = o.all_day
    ? t("calendar.allDay")
    : `${timeOf(o.starts_at, locale)} – ${timeOf(o.ends_at, locale)}`;
  return `${days} · ${time}`;
}

/** What an event is about, to read: for a member, and for a visitor with a link. */
export function EventDetails({
  o,
  calendar,
  spaceId,
  rrule,
  notes,
  reminders = [],
  children,
}: {
  o: Occurrence;
  calendar: { name: string; color: string } | undefined;
  /** Named beside the calendar, for a member. */
  spaceId?: string;
  rrule: string | null | undefined;
  notes: string | null | undefined;
  reminders?: number[];
  /** Between the facts and the notes. */
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const place = placeUrl(o.location);
  const meeting = o.meeting_url;
  const repeat = repeatOf(rrule);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4 text-sm">
      {calendar && (
        <p className="flex items-center gap-2">
          <ColorSquare color={calendar.color} />
          <span className="min-w-0 truncate">{calendar.name}</span>
          {spaceId && <SpaceMark spaceId={spaceId} name className="ml-1" />}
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
            onClick={(e) => {
              e.preventDefault();
              void openLink(place.url);
            }}
            className="min-w-0 break-words underline-offset-4 hover:underline"
          >
            {o.location}
          </a>
        </p>
      )}
      {reminders.length > 0 && (
        <p className="flex items-center gap-2">
          <Bell className="size-4 shrink-0 text-muted-foreground" aria-hidden />
          <span className="sr-only">{t("calendar.reminders.label")}</span>
          {reminders.map((m) => reminderLabel(t, m)).join(", ")}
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
      {children}
      {notes && <p className="break-words whitespace-pre-wrap">{notes}</p>}
    </div>
  );
}
