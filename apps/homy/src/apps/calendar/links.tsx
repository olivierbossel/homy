import { calendarShareUrl, useCalendarShareOps, useCalendarShares, useCalendars } from "@homy/core";
import { useTranslation } from "react-i18next";
import { EmailPanel } from "@/components/share/email";
import { LinksSection, type ListKind, ListPeople, ListsPanel } from "@/components/share/lists";
import { useShareCalendar } from "@/components/share/ways";

function useKind(): ListKind {
  const { revoke, decide } = useCalendarShareOps();
  return {
    id: "calendar",
    words: "calendar.links",
    testId: "calendar-links",
    urlOf: calendarShareUrl,
    revoke,
    decide,
  };
}

/** In the Share window: who sees one of them, in Homy. */
export function ShareCalendarsPeople({ first, onClose }: { first?: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <ListPeople
      label={t("calendar.calendars.calendar")}
      first={first}
      items={useCalendars().data ?? []}
      shareable={useShareCalendar()}
      onClose={onClose}
    />
  );
}

/** In the Share window: calendars by one link. */
export function ShareCalendarsPanel({
  initial,
  onEmail,
}: {
  /** Those picked first. */
  initial: string[];
  onEmail?: (id: string) => void;
}) {
  const ops = useCalendarShareOps();
  return (
    <ListsPanel
      kind={useKind()}
      initial={initial}
      items={useCalendars().data ?? []}
      links={useCalendarShares().data ?? []}
      create={(calendar_ids, options) => ops.create({ calendar_ids, ...options })}
      onEmail={onEmail}
    />
  );
}

/** In the Share window: a link to calendars by email. */
export function ShareCalendarsEmail({
  ids,
  first,
  onSent,
}: {
  /** What a new link shows; without any, only the links there are can be sent. */
  ids: string[];
  first?: string;
  onSent: () => void;
}) {
  const ops = useCalendarShareOps();
  const links = useCalendarShares();
  if (!links.data) return null;
  return (
    <EmailPanel
      kind="calendar"
      links={links.data.filter(
        (l) => l.id === first || ids.length === 0 || ids.some((id) => l.calendar_ids.includes(id)),
      )}
      first={first}
      create={ids.length > 0 ? () => ops.create({ calendar_ids: ids }) : undefined}
      onSent={onSent}
    />
  );
}

/** In Settings → Shared links: the links to calendars, when there are any. */
export function CalendarLinksSettings({ everyone }: { everyone: boolean }) {
  const { t } = useTranslation();
  const links = useCalendarShares(everyone).data ?? [];
  return <LinksSection kind={useKind()} title={t("calendar.calendars.title")} links={links} />;
}
