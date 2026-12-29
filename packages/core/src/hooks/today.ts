import { useInvoiceSummary } from "../apps/invoices";
import { useVisitorPhotos } from "../apps/photos";
import { useSubscriptionSummary } from "../apps/subscriptions";
import { daysUntil } from "../format";
import { useInboxWaiting } from "./inbox";
import { useApprovals } from "./members";

/**
 * What Today's headline counts: what waits in the Inbox, and, for the apps that are on,
 * overdue and soon-due bills and cancellation deadlines within a week.
 */
export function useTodayCounts() {
  const inbox = useInboxWaiting().length;
  const bills = useInvoiceSummary().data;
  const subs = useSubscriptionSummary().data;
  // Uploads a child asked to share count as waiting for this guardian.
  const approvals = useApprovals().data?.length ?? 0;
  // What visitors sent to shared albums waits to be accepted.
  const visitors = useVisitorPhotos().data?.length ?? 0;
  const waiting = inbox + approvals + visitors;
  const deadlines = (subs?.deadlines ?? []).filter(
    (s) => s.cancel_by && daysUntil(s.cancel_by) <= 7,
  ).length;
  const urgent = (bills?.overdue ?? 0) + (bills?.due_soon ?? 0) + deadlines;
  return { waiting, urgent };
}
