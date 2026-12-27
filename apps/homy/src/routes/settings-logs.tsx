import { useTranslation } from "react-i18next";
import { IssuesPanel } from "@/components/issues-panel";
import { LogsPanel } from "@/components/logs-panel";
import { ReportsPanel } from "@/components/reports-panel";

/** What happened in the household, for its owner. */
export function LogsSettings() {
  const { t } = useTranslation();
  return (
    <>
      <ReportsPanel scope="household" />
      <IssuesPanel scope="household" />
      <section className="panel grid max-w-5xl grid-cols-[minmax(0,1fr)] gap-6 p-(--panel-pad)">
        <div>
          <h2 className="text-lg font-medium">{t("logs.title")}</h2>
          <p className="mt-1 max-w-prose text-sm text-muted-foreground">
            {t("logs.householdHint")}
          </p>
        </div>
        <LogsPanel scope="household" />
      </section>
    </>
  );
}
