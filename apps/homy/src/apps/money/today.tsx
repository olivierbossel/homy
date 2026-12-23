import { useMoneyAlerts } from "@homy/core";
import { useTranslation } from "react-i18next";
import { BudgetToday } from "./budget/today";
import { AlertsList } from "./insights";
import { InvoicesToday } from "./invoices/today";

/** Today: what is left to pay, then this month's spending against the plan. */
export function MoneyToday() {
  const { t } = useTranslation();
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-6">
      <InvoicesToday />
      <section className="grid gap-2 border-t border-border/60 pt-5">
        <h3 className="text-sm font-medium text-muted-foreground">{t("budget.thisMonth")}</h3>
        <BudgetToday />
      </section>
      <TodayAlerts />
    </div>
  );
}

/** The newest alerts, when there are any. */
function TodayAlerts() {
  const { t } = useTranslation();
  const alerts = useMoneyAlerts().data ?? [];
  if (!alerts.length) return null;
  return (
    <section className="grid gap-2 border-t border-border/60 pt-5">
      <h3 className="text-sm font-medium text-muted-foreground">{t("insights.alerts")}</h3>
      <AlertsList limit={3} />
    </section>
  );
}
