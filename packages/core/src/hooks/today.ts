import { useInvoiceSummary } from "../apps/invoices";
import { useSubscriptionSummary } from "../apps/subscriptions";
import { daysUntil } from "../format";
import { useInboxWaiting } from "./inbox";

/**
 * What Today's headline counts: what waits in the Inbox, and, for the apps that are on,
 * overdue and soon-due bills and cancellation deadlines within a week.
 */
export function useTodayCounts() {
  const waiting = useInboxWaiting().length;
  const bills = useInvoiceSummary().data;
  const subs = useSubscriptionSummary().data;
  const deadlines = (subs?.deadlines ?? []).filter(
    (s) => s.cancel_by && daysUntil(s.cancel_by) <= 7,
  ).length;
  const urgent = (bills?.overdue ?? 0) + (bills?.due_soon ?? 0) + deadlines;
  return { waiting, urgent };
}
