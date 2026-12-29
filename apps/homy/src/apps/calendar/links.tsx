import { calendarShareUrl, useCalendarShareOps, useCalendarShares, useCalendars } from "@homy/core";
import { useTranslation } from "react-i18next";
import { type LinkKind, LinksSection, ShareListsDialog } from "@/components/list-links";

function useKind(): LinkKind {
  const { revoke, decide } = useCalendarShareOps();
  return {
    words: "calendar.links",
    testId: "calendar-links",
    urlOf: calendarShareUrl,
    revoke,
    decide,
  };
}

/** Share calendars by one link. */
export function ShareCalendarsDialog({
  initial,
  onClose,
}: {
  /** The calendars picked first; closed when null. */
  initial: string[] | null;
  onClose: () => void;
}) {
  const ops = useCalendarShareOps();
  return (
    <ShareListsDialog
      kind={useKind()}
      initial={initial}
      onClose={onClose}
      items={useCalendars().data ?? []}
      links={useCalendarShares(false, !!initial).data ?? []}
      create={(calendar_ids, options) => ops.create({ calendar_ids, ...options })}
    />
  );
}

/** In Settings → Shared links: the links to calendars, when there are any. */
export function CalendarLinksSettings({ everyone }: { everyone: boolean }) {
  const { t } = useTranslation();
  const links = useCalendarShares(everyone).data ?? [];
  return <LinksSection kind={useKind()} title={t("calendar.calendars.title")} links={links} />;
}
