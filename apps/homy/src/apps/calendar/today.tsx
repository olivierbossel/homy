import { isoDay, useCalendar } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";
import { OccurrenceRow } from "./occurrence";

/** Today: what is on the calendar today. */
export function CalendarToday() {
  const { t } = useTranslation();
  const today = isoDay();
  const cal = useCalendar(today, today);
  if (cal.isLoading) return <Skeleton className="h-20 rounded-2xl" />;
  const items = cal.data ?? [];
  if (items.length === 0) return <TodayEmpty text={t("today.agendaEmpty")} />;
  return (
    <Link
      to="/calendar"
      className="-mx-3 grid grid-cols-[minmax(0,1fr)] gap-0.5 rounded-2xl transition hover:bg-accent/50"
    >
      {items.slice(0, 5).map((o) => (
        <div key={o.id} className="@container">
          <OccurrenceRow o={o} />
        </div>
      ))}
      {items.length > 5 && (
        <span className="px-3 pb-2 text-sm text-muted-foreground">
          {t("calendar.more", { count: items.length - 5 })}
        </span>
      )}
    </Link>
  );
}
