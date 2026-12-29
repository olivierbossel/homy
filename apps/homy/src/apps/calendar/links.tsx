import { calendarShareUrl, useCalendarShareOps, useCalendarShares, useCalendars } from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { CalendarDays } from "lucide-react";
import { useTranslation } from "react-i18next";
import { EmailPanel } from "@/components/share/email";
import {
  EditListLink,
  type ListKind,
  type ListLink,
  ListPeople,
  ListsPanel,
  useListLinks,
} from "@/components/share/lists";
import { useShareCalendar } from "@/components/share/ways";

function useKind(): ListKind {
  const { update, revoke, forget, decide } = useCalendarShareOps();
  return {
    id: "calendar",
    words: "calendar.links",
    testId: "calendar-links",
    urlOf: calendarShareUrl,
    idsOf: (l) => ("calendar_ids" in l ? (l.calendar_ids as string[]) : []),
    update: (id, calendar_ids, options) => update(id, { calendar_ids, ...options }),
    revoke,
    forget,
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

function EditCalendarLink({ link, onDone }: { link: ListLink; onDone: () => void }) {
  return (
    <EditListLink kind={useKind()} items={useCalendars().data ?? []} link={link} onDone={onDone} />
  );
}

/** The member's links to calendars, on the page of everything they share. */
export function useCalendarLinks(everyone: boolean) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  return useListLinks(
    useKind(),
    "calendar",
    useCalendarShares(everyone),
    (link, done) => <EditCalendarLink link={link} onDone={done} />,
    {
      label: t("shares.showInCalendar"),
      icon: CalendarDays,
      onSelect: () => void navigate({ to: "/calendar" }),
    },
  );
}
