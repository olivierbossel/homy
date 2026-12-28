import { formatMoney, useCurrentHousehold, useInvoiceSummary } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { SpaceMark } from "@/components/spaces";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { dueLabel } from "./page";

/** Today: what is left to pay, and the next bills. */
export function InvoicesToday() {
  const { t, i18n } = useTranslation();
  const summary = useInvoiceSummary();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const s = summary.data;
  if (summary.isLoading) return <Skeleton className="h-32 rounded-2xl" />;
  if (!s || s.open_count === 0)
    return (
      <TodayEmpty
        text={t("today.payEmpty")}
        action={{ label: t("today.scanBill"), to: "/inbox" }}
      />
    );
  const [main, ...others] = Object.entries(s.open_total).sort(([a], [b]) =>
    a === currency ? -1 : b === currency ? 1 : a.localeCompare(b),
  );
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-6">
      <div>
        <p className="numeral text-5xl tabular-nums">
          {main && formatMoney(main[1], main[0], i18n.language)}
        </p>
        {others.map(([c, v]) => (
          <p key={c} className="numeral text-lg tabular-nums text-muted-foreground">
            + {formatMoney(v, c, i18n.language)}
          </p>
        ))}
        <p className="mt-2 flex flex-wrap gap-x-3 text-sm text-muted-foreground">
          {s.overdue > 0 && (
            <span className="text-destructive">{t("invoices.overdue", { count: s.overdue })}</span>
          )}
          {s.due_soon > 0 && <span>{t("invoices.dueSoon", { count: s.due_soon })}</span>}
        </p>
      </div>
      <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
        {s.next.map((inv) => {
          const due = dueLabel(inv, t, i18n.language);
          return (
            <li key={inv.id}>
              <Link
                to="/money/bills"
                className="flex items-center gap-3 rounded-row px-2 py-2.5 transition-colors hover:bg-accent/60"
              >
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-1.5 font-medium">
                    <span className="truncate">{inv.payee}</span>
                    <SpaceMark still spaceId={inv.space_id} />
                  </span>
                  <span
                    className={cn(
                      "block text-sm",
                      due.tone === "overdue" ? "text-destructive" : "text-muted-foreground",
                    )}
                  >
                    {due.text}
                  </span>
                </span>
                <span className="numeral shrink-0 text-lg tabular-nums">
                  {formatMoney(inv.amount_minor, inv.currency, i18n.language)}
                </span>
              </Link>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
