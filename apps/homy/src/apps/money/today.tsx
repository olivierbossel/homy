import { useTranslation } from "react-i18next";
import { BudgetToday } from "./budget/today";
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
    </div>
  );
}
