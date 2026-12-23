import { formatMoney, monthKey, useBudget } from "@homy/core";
import { useTranslation } from "react-i18next";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";
import { Meter } from "./page";

/** Today: this month's spending against the plan. */
export function BudgetToday() {
  const { t, i18n } = useTranslation();
  const b = useBudget(monthKey()).data;
  if (!b) return <Skeleton className="h-10 rounded-2xl" />;
  const money = (v: number) => formatMoney(v, b.currency, i18n.language);
  if (b.spent_minor === 0 && b.planned_minor === 0) return <TodayEmpty text={t("budget.empty")} />;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
      <p className="text-sm">
        {b.planned_minor > 0
          ? t("budget.todayLine", {
              spent: money(b.spent_minor),
              planned: money(b.planned_minor),
            })
          : t("budget.todayNoPlan", { spent: money(b.spent_minor) })}
      </p>
      {b.planned_minor > 0 && (
        <Meter
          value={b.spent_minor}
          max={b.planned_minor}
          pace={b.days_elapsed / b.days_in_month}
        />
      )}
    </div>
  );
}
