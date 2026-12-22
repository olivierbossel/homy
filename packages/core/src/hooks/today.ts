import { useInvoiceSummary } from "../apps/invoices";
import { useSubscriptionSummary } from "../apps/subscriptions";
import { daysUntil } from "../format";
import { useInbox } from "./inbox";

/**
 * What Today's headline counts: inbox items waiting for review, and, for the apps that are on,
 * overdue and soon-due bills and cancellation deadlines within a week.
 */
export function useTodayCounts() {
  const counts = useInbox("open").data?.counts;
  const bills = useInvoiceSummary().data;
  const subs = useSubscriptionSummary().data;
  const waiting = (counts?.review ?? 0) + (counts?.failed ?? 0);
  const deadlines = (subs?.deadlines ?? []).filter(
    (s) => s.cancel_by && daysUntil(s.cancel_by) <= 7,
  ).length;
  const urgent = (bills?.overdue ?? 0) + (bills?.due_soon ?? 0) + deadlines;
  return { waiting, urgent };
}
