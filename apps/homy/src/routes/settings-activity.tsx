import {
  type ActivityKind,
  type JobItem,
  useActivity,
  useActivityHistory,
  useActivityJobs,
  useDismissJobs,
  usePauseJobs,
  useRetryJob,
} from "@homy/core";
import { AlertCircle, Check, Copy, Loader2, Pause, RotateCw, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

/** A short date and time: the time alone today. */
function useWhen() {
  const { i18n } = useTranslation();
  return (iso: string) => {
    const d = new Date(iso);
    const today = d.toDateString() === new Date().toDateString();
    return new Intl.DateTimeFormat(i18n.language, {
      ...(today ? {} : { day: "numeric", month: "short" }),
      hour: "2-digit",
      minute: "2-digit",
    }).format(d);
  };
}

/** Settings → Activity: the household's background jobs, for the owner and admins. */
export function ActivitySettings() {
  const { t } = useTranslation();
  const activity = useActivity().data;
  const kinds = t("activity.kinds", { returnObjects: true }) as Record<string, string>;
  if (!activity) return null;
  const busy = activity.kinds.some((k) => k.queued + k.running > 0);
  return (
    <div className="grid gap-4">
      <Section title={t("activity.title")} hint={t("activity.hint")}>
        <PauseSwitch pausedAt={activity.paused_at ?? null} />
        {activity.kinds.length === 0 ? (
          <p className="mt-6 text-sm text-muted-foreground">{t("activity.nothing")}</p>
        ) : (
          <ul className="mt-6 grid gap-4">
            {activity.kinds.map((k) => (
              <KindRow key={k.kind} k={k} label={kinds[k.kind] ?? k.kind} />
            ))}
          </ul>
        )}
      </Section>
      <NowSection kinds={kinds} poll={busy} />
      <FailuresSection kinds={kinds} />
      <HistorySection kinds={kinds} />
    </div>
  );
}

function PauseSwitch({ pausedAt }: { pausedAt: string | null }) {
  const { t } = useTranslation();
  const when = useWhen();
  const pause = usePauseJobs();
  return (
    <div className="grid gap-3">
      <div className="flex items-start justify-between gap-4">
        <div>
          <p id="pause-label" className="text-sm font-medium">
            {t("activity.pauseLabel")}
          </p>
          <p className="text-sm text-muted-foreground">{t("activity.pauseHint")}</p>
        </div>
        <Switch
          aria-labelledby="pause-label"
          checked={!!pausedAt}
          disabled={pause.isPending}
          onCheckedChange={(paused) =>
            pause.mutate(paused, {
              onSuccess: () =>
                toast.success(t(paused ? "activity.pausedToast" : "activity.resumedToast")),
              onError: (e) => toast.error(errorMessage(e, t)),
            })
          }
        />
      </div>
      {pausedAt && (
        <p
          role="status"
          className="flex items-center gap-2 rounded-2xl bg-secondary px-4 py-3 text-sm"
        >
          <Pause className="size-4 shrink-0" />
          {t("activity.pausedNotice", { when: when(pausedAt) })}
        </p>
      )}
    </div>
  );
}

function KindRow({ k, label }: { k: ActivityKind; label: string }) {
  const { t, i18n } = useTranslation();
  const n = (x: number) => x.toLocaleString(i18n.language);
  const parts = [
    k.running > 0 && t("activity.runningCount", { count: n(k.running) }),
    k.queued > 0 && t("activity.queuedCount", { count: n(k.queued) }),
    k.failed > 0 && t("activity.failedCount", { count: k.failed }),
    k.done_today > 0 && t("activity.doneToday", { count: n(k.done_today) }),
  ].filter(Boolean);
  const p = k.progress;
  const pct = p?.total ? Math.round((p.done / p.total) * 100) : 0;
  return (
    <li className="grid gap-1.5">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <span className="text-sm font-medium">{label}</span>
        <span className="text-sm text-muted-foreground tabular-nums">
          {p && t("activity.progress", { done: n(p.done), total: n(p.total) })}
          {p && parts.length > 0 && " · "}
          {parts.join(" · ")}
        </span>
      </div>
      {p && (
        <div
          className="h-1.5 overflow-hidden rounded-full bg-secondary"
          role="progressbar"
          aria-label={label}
          aria-valuenow={pct}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div
            className="h-full rounded-full bg-primary transition-all"
            style={{ width: `${pct}%` }}
          />
        </div>
      )}
    </li>
  );
}

function JobRow({
  job,
  kinds,
  children,
  ...li
}: {
  job: JobItem;
  kinds: Record<string, string>;
  children?: React.ReactNode;
} & React.ComponentProps<"li">) {
  const { t } = useTranslation();
  const when = useWhen();
  const status = job.status;
  const Icon =
    status === "running"
      ? Loader2
      : status === "failed"
        ? AlertCircle
        : status === "done"
          ? Check
          : null;
  const due = new Date(job.run_at).getTime() > Date.now();
  const detail =
    status === "queued"
      ? due
        ? t("activity.nextTry", { time: when(job.run_at) })
        : t("activity.waitingSince", { time: when(job.created_at) })
      : when(job.updated_at);
  return (
    <li {...li} className="flex items-start gap-3 py-3">
      <span
        className={`mt-0.5 grid size-5 shrink-0 place-items-center ${status === "failed" ? "text-destructive" : "text-muted-foreground"}`}
        role="img"
        aria-label={t(
          status === "queued"
            ? "activity.waiting"
            : `activity.${status as "running" | "done" | "failed"}`,
        )}
      >
        {Icon ? (
          <Icon className={`size-4 ${status === "running" ? "animate-spin" : ""}`} />
        ) : (
          <span className="size-2 rounded-full bg-muted-foreground/50" />
        )}
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-sm">
          {kinds[job.kind] ?? job.kind}
          <span className="text-muted-foreground"> · {job.label ?? t("activity.privateItem")}</span>
        </p>
        <p className="text-xs text-muted-foreground tabular-nums">
          {detail}
          {job.attempts > 0 &&
            (status !== "done" || job.attempts > 1) &&
            ` · ${t("activity.attempts", { n: job.attempts, max: job.max_attempts })}`}
        </p>
        {job.last_error && status !== "done" && (
          <p className="mt-1 text-xs break-words text-destructive">{job.last_error}</p>
        )}
      </div>
      {children}
    </li>
  );
}

function NowSection({ kinds, poll }: { kinds: Record<string, string>; poll: boolean }) {
  const { t } = useTranslation();
  const jobs = useActivityJobs("now", poll).data ?? [];
  return (
    <Section title={t("activity.now")}>
      {jobs.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("activity.nowEmpty")}</p>
      ) : (
        <ul className="-my-3 divide-y divide-border" aria-label={t("activity.now")}>
          {jobs.map((j) => (
            <JobRow key={j.id} job={j} kinds={kinds} />
          ))}
        </ul>
      )}
    </Section>
  );
}

function FailuresSection({ kinds }: { kinds: Record<string, string> }) {
  const { t } = useTranslation();
  const jobs = useActivityJobs("failed", false).data ?? [];
  const retry = useRetryJob();
  const dismiss = useDismissJobs();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  return (
    <Section title={t("activity.failures")}>
      {jobs.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("activity.failuresEmpty")}</p>
      ) : (
        <>
          <ul className="-my-3 divide-y divide-border" aria-label={t("activity.failures")}>
            {jobs.map((j) => (
              <ItemMenu
                key={j.id}
                actions={[
                  {
                    label: t("activity.retry"),
                    icon: RotateCw,
                    onSelect: () =>
                      retry.mutate(j.id, {
                        onSuccess: () => toast.success(t("activity.retried")),
                        onError,
                      }),
                  },
                  !!j.last_error && {
                    label: t("activity.copyError"),
                    icon: Copy,
                    onSelect: () =>
                      void navigator.clipboard
                        .writeText(j.last_error ?? "")
                        .then(() => toast.success(t("activity.copied"))),
                  },
                  {
                    label: t("activity.dismiss"),
                    icon: X,
                    separated: true,
                    onSelect: () => dismiss.mutate(j.id, { onError }),
                  },
                ]}
              >
                <JobRow job={j} kinds={kinds}>
                  <div className="flex shrink-0 gap-1">
                    <Button
                      variant="outline"
                      size="sm"
                      className="rounded-full"
                      disabled={retry.isPending}
                      aria-label={`${t("activity.retry")}: ${kinds[j.kind] ?? j.kind}`}
                      onClick={() =>
                        retry.mutate(j.id, {
                          onSuccess: () => toast.success(t("activity.retried")),
                          onError,
                        })
                      }
                    >
                      <RotateCw /> <span className="max-sm:sr-only">{t("activity.retry")}</span>
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      className="rounded-full"
                      disabled={dismiss.isPending}
                      aria-label={`${t("activity.dismiss")}: ${kinds[j.kind] ?? j.kind}`}
                      onClick={() => dismiss.mutate(j.id, { onError })}
                    >
                      <X />
                    </Button>
                  </div>
                </JobRow>
              </ItemMenu>
            ))}
          </ul>
          {jobs.length > 1 && (
            <Button
              variant="ghost"
              className="mt-4 rounded-full"
              disabled={dismiss.isPending}
              onClick={() =>
                dismiss.mutate(undefined, {
                  onSuccess: (r) =>
                    toast.success(t("activity.dismissed", { count: r?.dismissed ?? 0 })),
                  onError,
                })
              }
            >
              {t("activity.dismissAll")}
            </Button>
          )}
        </>
      )}
    </Section>
  );
}

function HistorySection({ kinds }: { kinds: Record<string, string> }) {
  const { t } = useTranslation();
  const history = useActivityHistory();
  const jobs = history.data?.pages.flat() ?? [];
  return (
    <Section title={t("activity.history")}>
      {jobs.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("activity.historyEmpty")}</p>
      ) : (
        <ul className="-my-3 divide-y divide-border" aria-label={t("activity.history")}>
          {jobs.map((j) => (
            <JobRow key={j.id} job={j} kinds={kinds} />
          ))}
        </ul>
      )}
      {history.hasNextPage && (
        <Button
          variant="ghost"
          className="mt-4 rounded-full"
          disabled={history.isFetchingNextPage}
          onClick={() => history.fetchNextPage()}
        >
          {t("activity.more")}
        </Button>
      )}
    </Section>
  );
}
