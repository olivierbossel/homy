import {
  formatDate,
  LOG_LIST_MAX,
  type LogEntry,
  type LogScope,
  type ProblemReport,
  reportForAgent,
  useHandleReport,
  useProblemReport,
  useProblemReports,
} from "@homy/core";
import { Bot, Check, ListTree, RotateCcw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Words } from "@/components/logs-panel";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

/** Handling a report is an installation admin's. */
function useReportActions(scope: LogScope) {
  const { t } = useTranslation();
  const handle = useHandleReport();
  return (r: ProblemReport): ItemActions =>
    scope !== "instance"
      ? []
      : [
          {
            label: r.handled_at ? t("logs.reports.reopen") : t("logs.reports.handle"),
            icon: r.handled_at ? RotateCcw : Check,
            disabled: handle.isPending,
            onSelect: () =>
              handle.mutate(
                { id: r.id, handled: !r.handled_at },
                { onError: (e) => toast.error(errorMessage(e, t)) },
              ),
          },
        ];
}

/** What members reported in their own words. */
export function ReportsPanel({ scope }: { scope: LogScope }) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<"open" | "handled">("open");
  const [open, setOpen] = useState<string | null>(null);
  const reports = useProblemReports(scope, status === "handled");
  const actionsOf = useReportActions(scope);
  return (
    <section className="panel grid max-w-5xl grid-cols-[minmax(0,1fr)] gap-6 p-(--panel-pad)">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 className="text-lg font-medium">{t("logs.reports.title")}</h2>
          <p className="mt-1 max-w-prose text-sm text-muted-foreground">{t("logs.reports.hint")}</p>
        </div>
        <Select value={status} onValueChange={(s) => setStatus(s as typeof status)}>
          <SelectTrigger aria-label={t("logs.reports.show")} className="rounded-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(["open", "handled"] as const).map((s) => (
              <SelectItem key={s} value={s}>
                {t(`logs.reports.statuses.${s}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {reports.error ? (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage(reports.error, t)}
        </p>
      ) : !reports.data ? (
        <Skeleton className="h-12" />
      ) : reports.data.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("logs.reports.empty")}</p>
      ) : (
        <ul className="divide-y divide-border" aria-label={t("logs.reports.title")}>
          {reports.data.map((r) => {
            const actions: ItemActions = [
              { label: t("logs.reports.open"), icon: ListTree, onSelect: () => setOpen(r.id) },
              ...actionsOf(r),
            ];
            const facts = [
              t("logs.reports.by", {
                name: r.user_name,
                date: formatDate(r.at, i18n.language),
              }),
              scope === "instance" && r.household_name,
              r.screen,
            ].filter(Boolean);
            return (
              <ItemMenu key={r.id} actions={actions}>
                <li className="flex items-start gap-2 py-2">
                  <button
                    type="button"
                    className="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)] gap-1 rounded-row px-3 py-2 text-left hover:bg-accent/50"
                    onClick={() => setOpen(r.id)}
                  >
                    <span className="line-clamp-2 wrap-anywhere">{r.text}</span>
                    <span className="text-sm wrap-anywhere text-muted-foreground">
                      {facts.join(" · ")}
                    </span>
                  </button>
                  <ItemMenuButton actions={actions} label={t("logs.reports.actions")} />
                </li>
              </ItemMenu>
            );
          })}
        </ul>
      )}
      {(reports.data?.length ?? 0) >= LOG_LIST_MAX && (
        <p className="text-sm text-muted-foreground">
          {t("logs.latestOnly", { count: LOG_LIST_MAX })}
        </p>
      )}
      <ReportDialog scope={scope} id={open} onClose={() => setOpen(null)} />
    </section>
  );
}

function ReportDialog({
  scope,
  id,
  onClose,
}: {
  scope: LogScope;
  id: string | null;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const detail = useProblemReport(scope, id);
  const actionsOf = useReportActions(scope);
  const d = detail.data;
  const copy = () => {
    if (!d) return;
    void navigator.clipboard.writeText(reportForAgent(d)).then(
      () => toast.success(t("logs.reports.copied")),
      (e: unknown) => toast.error(errorMessage(e, t)),
    );
  };
  return (
    <Dialog open={!!id} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="2xl">
        <DialogHeader>
          <DialogTitle>{t("logs.reports.title")}</DialogTitle>
          <DialogDescription className="wrap-anywhere">
            {d &&
              [
                t("logs.reports.by", {
                  name: d.report.user_name,
                  date: formatDate(d.report.at, i18n.language),
                }),
                d.report.screen,
                t("logs.reports.version", { version: d.report.version }),
                d.report.platform,
              ]
                .filter(Boolean)
                .join(" · ")}
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          {detail.error && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(detail.error, t)}
            </p>
          )}
          {!d && !detail.error && <Skeleton className="h-24" />}
          {d && (
            <div className="grid grid-cols-[minmax(0,1fr)] gap-6">
              <p className="rounded-xl bg-secondary p-3 wrap-anywhere whitespace-pre-wrap">
                {d.report.text}
              </p>
              <div className="flex flex-wrap gap-2">
                {actionsOf(d.report).map(
                  (a) =>
                    a && (
                      <Button
                        key={a.label}
                        variant="outline"
                        className="rounded-full"
                        disabled={a.disabled}
                        onClick={a.onSelect}
                      >
                        {a.icon && <a.icon />} {a.label}
                      </Button>
                    ),
                )}
                <Button variant="outline" className="rounded-full" onClick={copy}>
                  <Bot /> {t("logs.copyForAgent")}
                </Button>
              </div>
              {d.issues.length > 0 && (
                <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
                  <h3 className="font-medium">{t("logs.reports.issues")}</h3>
                  <ul className="grid gap-2" aria-label={t("logs.reports.issues")}>
                    {d.issues.map((i) => (
                      <li key={i.id} className="wrap-anywhere" lang="en">
                        <code className="font-mono text-xs text-muted-foreground">{i.event}</code>{" "}
                        {i.message ?? i.place ?? i.code}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
                <h3 className="font-medium">{t("logs.reports.before")}</h3>
                {d.entries.length === 0 ? (
                  <p className="text-sm text-muted-foreground">{t("logs.reports.beforeEmpty")}</p>
                ) : (
                  <ol className="grid gap-3" aria-label={t("logs.reports.before")}>
                    {(d.entries as LogEntry[]).map((e) => (
                      <li key={e.id}>
                        <Words entry={e} scope={scope} />
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            </div>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
