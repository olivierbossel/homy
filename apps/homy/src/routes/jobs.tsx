import {
  type Activity,
  activityBusy,
  formatBytes,
  formatTimeSpan,
  isManager,
  type JobGroup,
  type JobItem,
  type ModelDownload,
  useActivity,
  useActivityHistory,
  useActivityJobs,
  useControlJob,
  useCurrentHousehold,
  useDeleteModel,
  useDismissJobs,
  useMe,
  usePauseJobs,
  useRefreshFinishedJobs,
  useRetryJob,
  useUpdateJobGroup,
} from "@homy/core";
import {
  AlertCircle,
  Ban,
  Check,
  ChevronRight,
  Copy,
  Loader2,
  Pause,
  Play,
  RotateCw,
  Square,
  X,
} from "lucide-react";
import { type ComponentProps, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { Section } from "./settings-ui";

/** Names, times and numbers the way this page writes them. */
function useWords() {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const kinds = t("jobs.kinds", { returnObjects: true }) as Record<string, string>;
  const groups = t("jobs.groups", { returnObjects: true }) as Record<string, string>;
  return {
    t,
    kind: (id: string) => kinds[id] ?? id,
    group: (id: string) => groups[id] ?? id,
    n: (x: number) => x.toLocaleString(lang),
    bytes: (x: number) => formatBytes(x, lang),
    span: (seconds: number) => formatTimeSpan(seconds, lang),
    left: (seconds: number) => t("jobs.left", { time: formatTimeSpan(seconds, lang) }),
    /** A short date and time: the time alone today. */
    when: (iso: string) => {
      const d = new Date(iso);
      const today = d.toDateString() === new Date().toDateString();
      return new Intl.DateTimeFormat(lang, {
        ...(today ? {} : { day: "numeric", month: "short" }),
        hour: "2-digit",
        minute: "2-digit",
      }).format(d);
    },
    onError: (e: unknown) => toast.error(errorMessage(e, t)),
    /** Says how an action on a row went, even once the row has left the list. */
    tell: (action: Promise<unknown>, done?: string) =>
      void action.then(
        () => done && toast.success(done),
        (e: unknown) => toast.error(errorMessage(e, t)),
      ),
  };
}

const sentence = (parts: (string | false | null | undefined)[]) =>
  parts.filter(Boolean).join(" · ");

/** The household's background work: everyone follows it, the owner and admins control it. */
export function JobsPage() {
  const { t } = useWords();
  const manager = isManager(useCurrentHousehold()?.role);
  const activity = useActivity().data;
  useRefreshFinishedJobs(activity);
  if (!activity) return null;
  const count = (f: (g: JobGroup) => number) => activity.groups.reduce((sum, g) => sum + f(g), 0);
  const running = count((g) => g.running);
  const waiting = count((g) => g.queued);
  const poll = activityBusy(activity);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <header className="flex max-w-3xl flex-wrap items-end justify-between gap-4 px-2 pt-4 pb-2 lg:pt-10">
        <div className="min-w-0">
          <h1 className="text-4xl font-light tracking-tight">{t("jobs.title")}</h1>
          <p className="mt-1 text-sm text-muted-foreground tabular-nums" role="status">
            {running + waiting === 0
              ? t("jobs.idle")
              : sentence([
                  running > 0 && t("jobs.summary", { count: running }),
                  waiting > 0 && t("jobs.waitingCount", { count: waiting }),
                ])}
          </p>
        </div>
        {manager && <PauseAll paused={!!activity.paused_at} />}
      </header>
      {activity.paused_at && <PausedNotice at={activity.paused_at} manager={manager} />}
      <RunningSection manager={manager} poll={poll} groups={activity.groups} />
      <WaitingSection manager={manager} poll={poll} activity={activity} />
      {activity.downloads.length > 0 && <DownloadsSection downloads={activity.downloads} />}
      {manager && <FailuresSection />}
      {manager && <WorkSection groups={activity.groups} />}
      <HistorySection manager={manager} />
    </div>
  );
}

function PauseAll({ paused }: { paused: boolean }) {
  const { t, onError } = useWords();
  const pause = usePauseJobs();
  return (
    <Button
      variant={paused ? "default" : "outline"}
      className="rounded-full"
      disabled={pause.isPending}
      onClick={() =>
        pause.mutate(!paused, {
          onSuccess: () => toast.success(t(paused ? "jobs.resumedToast" : "jobs.pausedToast")),
          onError,
        })
      }
    >
      {paused ? <Play /> : <Pause />}
      {t(paused ? "jobs.resumeAll" : "jobs.pauseAll")}
    </Button>
  );
}

function PausedNotice({ at, manager }: { at: string; manager: boolean }) {
  const { t, when } = useWords();
  return (
    <p className="panel flex max-w-3xl items-center gap-3 px-6 py-4 text-sm">
      <Pause className="size-4 shrink-0" />
      {t(manager ? "jobs.pausedNotice" : "jobs.pausedNoticeMember", { when: when(at) })}
    </p>
  );
}

function Bar({ done, total, label }: { done: number; total: number; label: string }) {
  const pct = total > 0 ? Math.min(100, Math.floor((done / total) * 100)) : 0;
  return (
    <div
      className="mt-2 h-1.5 overflow-hidden rounded-full bg-foreground/10"
      role="progressbar"
      aria-label={label}
      aria-valuenow={pct}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <div
        className="h-full rounded-full bg-brand transition-[width] duration-500"
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

const ICONS = { running: Loader2, done: Check, failed: AlertCircle, cancelled: Ban } as const;

function JobRow({
  job,
  children,
  ...li
}: { job: JobItem; children?: ReactNode } & ComponentProps<"li">) {
  const { t, kind, n, span, left, when } = useWords();
  const { status, progress_total: total, progress_done: done } = job;
  const paused = !!job.paused_at;
  const live = status === "running" || status === "queued";
  const shown = (paused ? "paused" : status) as "paused" | "queued" | keyof typeof ICONS;
  const Icon = shown === "paused" ? Pause : shown === "queued" ? null : ICONS[shown];
  const name = kind(job.kind);
  const asked =
    job.stop_requested && t(job.stop_requested === "cancel" ? "jobs.stopping" : "jobs.pausing");
  const later = new Date(job.run_at).getTime() > Date.now();
  const worked = job.active_ms / 1000;
  const timing =
    status === "running"
      ? worked >= 1 && t("jobs.runningFor", { time: span(worked) })
      : status === "queued"
        ? paused
          ? t("jobs.status.paused")
          : later
            ? t("jobs.nextTry", { time: when(job.run_at) })
            : t("jobs.waitingSince", { time: when(job.created_at) })
        : sentence([
            when(job.finished_at ?? job.updated_at),
            worked >= 1 && t("jobs.took", { time: span(worked) }),
          ]);
  // Only a long job owes an estimate; a short one is over before it would help.
  const eta =
    live && !paused && !asked
      ? job.eta_seconds != null
        ? left(job.eta_seconds)
        : status === "running" && total != null && t("jobs.estimating")
      : null;
  return (
    <li {...li} className="flex items-start gap-3 py-3">
      <span
        className={cn(
          "mt-0.5 grid size-5 shrink-0 place-items-center",
          status === "failed" ? "text-destructive" : "text-muted-foreground",
        )}
        role="img"
        aria-label={t(`jobs.status.${shown}`)}
      >
        {Icon ? (
          <Icon
            className={cn(
              "size-4",
              shown === "running" && "animate-spin motion-reduce:animate-none",
            )}
          />
        ) : (
          <span className="size-2 rounded-full bg-muted-foreground/50" />
        )}
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-sm break-words">
          {name}
          {(job.label || job.private) && (
            <span className="text-muted-foreground"> · {job.label ?? t("jobs.privateItem")}</span>
          )}
        </p>
        {live && total != null && total > 0 && <Bar done={done} total={total} label={name} />}
        <p className="mt-1 text-xs text-muted-foreground tabular-nums first-letter:uppercase">
          {sentence([
            asked,
            status === "cancelled" && t("jobs.status.cancelled"),
            total != null && total > 0 && t("jobs.progress", { done: n(done), total: n(total) }),
            timing,
            eta,
            job.attempts > 1 && t("jobs.attempts", { n: job.attempts, max: job.max_attempts }),
          ])}
        </p>
        {job.last_error && status !== "done" && (
          <p className="mt-1 text-xs break-words text-destructive">{job.last_error}</p>
        )}
      </div>
      {children}
    </li>
  );
}

function RowButton({
  icon: Icon,
  label,
  name,
  ...button
}: { icon: typeof Pause; label: string; name: string } & ComponentProps<typeof Button>) {
  const { t } = useWords();
  return (
    <Button
      variant="ghost"
      size="icon"
      className="rounded-full"
      title={label}
      aria-label={t("jobs.actionOn", { action: label, name })}
      {...button}
    >
      <Icon />
    </Button>
  );
}

/** A job running or waiting, with what a manager can do to it. */
function LiveJob({ job, onStop }: { job: JobItem; onStop?: (job: JobItem) => void }) {
  const { t, kind, tell } = useWords();
  const control = useControlJob();
  if (!onStop) return <JobRow job={job} />;
  const run = (action: "pause" | "resume") => () =>
    tell(control.mutateAsync({ id: job.id, action }));
  const name = sentence([kind(job.kind), job.label]);
  const canResume = !!job.paused_at;
  const actions: ItemActions = [
    job.can_pause && { label: t("jobs.pause"), icon: Pause, onSelect: run("pause") },
    canResume && { label: t("jobs.resume"), icon: Play, onSelect: run("resume") },
    job.can_stop && {
      label: t("jobs.stop"),
      icon: Square,
      destructive: true,
      separated: job.can_pause || canResume,
      onSelect: () => onStop(job),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <JobRow job={job}>
        <div className="-my-1.5 flex shrink-0">
          {job.can_pause && (
            <RowButton
              icon={Pause}
              label={t("jobs.pause")}
              name={name}
              disabled={control.isPending}
              onClick={run("pause")}
            />
          )}
          {canResume && (
            <RowButton
              icon={Play}
              label={t("jobs.resume")}
              name={name}
              disabled={control.isPending}
              onClick={run("resume")}
            />
          )}
          {job.can_stop && (
            <RowButton
              icon={Square}
              label={t("jobs.stop")}
              name={name}
              onClick={() => onStop(job)}
            />
          )}
        </div>
      </JobRow>
    </ItemMenu>
  );
}

function StopDialog({
  job,
  groups,
  onClose,
}: {
  job: JobItem | null;
  groups: JobGroup[];
  onClose: () => void;
}) {
  const { t, kind, onError } = useWords();
  const control = useControlJob();
  const update = useUpdateJobGroup();
  // Work on a whole library queues itself again; one item doesn't.
  const library = !!job && !job.label && !job.private;
  const canTurnOff = library && !!groups.find((g) => g.id === job?.group)?.can_disable;
  const done = {
    onSuccess: () => toast.success(t("jobs.stopped")),
    onError,
    onSettled: onClose,
  };
  return (
    <Dialog open={!!job} onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        {job && (
          <>
            <DialogHeader>
              <DialogTitle>{t("jobs.stopTitle", { name: kind(job.kind) })}</DialogTitle>
              <DialogDescription>
                {t(canTurnOff ? "jobs.stopLibrary" : "jobs.stopBody")}
              </DialogDescription>
            </DialogHeader>
            <DialogFooter className="gap-2">
              <Button variant="ghost" className="rounded-full" onClick={onClose}>
                {t("jobs.keepRunning")}
              </Button>
              {canTurnOff && (
                <Button
                  variant="destructive"
                  className="rounded-full"
                  disabled={update.isPending || control.isPending}
                  onClick={() => update.mutate({ id: job.group, enabled: false }, done)}
                >
                  {t("jobs.stopAndOff")}
                </Button>
              )}
              <Button
                variant="destructive"
                className="rounded-full"
                disabled={update.isPending || control.isPending}
                onClick={() => control.mutate({ id: job.id, action: "cancel" }, done)}
              >
                {t("jobs.stopOnly")}
              </Button>
            </DialogFooter>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

const list = "-my-3 divide-y divide-border";
const Empty = ({ children }: { children: ReactNode }) => (
  <p className="text-sm text-muted-foreground">{children}</p>
);

function RunningSection({
  manager,
  poll,
  groups,
}: {
  manager: boolean;
  poll: boolean;
  groups: JobGroup[];
}) {
  const { t } = useWords();
  const jobs = useActivityJobs("running", { poll }).data ?? [];
  const [stopping, setStopping] = useState<JobItem | null>(null);
  return (
    <Section title={t("jobs.running")}>
      {jobs.length === 0 ? (
        <Empty>{t("jobs.runningEmpty")}</Empty>
      ) : (
        <ul className={list} aria-label={t("jobs.running")}>
          {jobs.map((j) => (
            <LiveJob key={j.id} job={j} onStop={manager ? setStopping : undefined} />
          ))}
        </ul>
      )}
      <StopDialog job={stopping} groups={groups} onClose={() => setStopping(null)} />
    </Section>
  );
}

function WaitingSection({
  manager,
  poll,
  activity,
}: {
  manager: boolean;
  poll: boolean;
  activity: Activity;
}) {
  const { t } = useWords();
  const [stopping, setStopping] = useState<JobItem | null>(null);
  const groups = activity.groups.filter((g) => g.queued > 0);
  return (
    <Section title={t("jobs.waiting")}>
      {groups.length === 0 ? (
        <Empty>{t("jobs.waitingEmpty")}</Empty>
      ) : (
        <ul className={list} aria-label={t("jobs.waiting")}>
          {groups.map((g) => (
            <WaitingGroup
              key={g.id}
              g={g}
              poll={poll}
              // One or two jobs say more than their count.
              open={groups.length === 1 || g.queued <= 2}
              onStop={manager ? setStopping : undefined}
            />
          ))}
        </ul>
      )}
      <StopDialog job={stopping} groups={activity.groups} onClose={() => setStopping(null)} />
    </Section>
  );
}

function WaitingGroup({
  g,
  poll,
  open: openAtFirst,
  onStop,
}: {
  g: JobGroup;
  poll: boolean;
  open: boolean;
  onStop?: (job: JobItem) => void;
}) {
  const { t, group, n, left } = useWords();
  const [open, setOpen] = useState(openAtFirst);
  const name = group(g.id);
  return (
    <li className="py-1">
      <button
        type="button"
        aria-expanded={open}
        aria-label={t("jobs.showJobs", { name })}
        className="-mx-2 flex min-h-11 w-[calc(100%+1rem)] items-center gap-3 rounded-row px-2 text-left text-sm transition-colors hover:bg-accent"
        onClick={() => setOpen(!open)}
      >
        <ChevronRight
          className={cn("size-4 shrink-0 text-muted-foreground transition", open && "rotate-90")}
        />
        <span className="min-w-0 flex-1 py-1.5 break-words">{name}</span>
        <span className="shrink-0 text-right text-xs text-muted-foreground tabular-nums">
          {sentence([
            t("jobs.waitingCount", { count: n(g.queued) }),
            g.paused_at ? t("jobs.status.paused") : g.eta_seconds != null && left(g.eta_seconds),
          ])}
        </span>
      </button>
      {open && <WaitingJobs g={g} name={name} poll={poll} onStop={onStop} />}
    </li>
  );
}

function WaitingJobs({
  g,
  name,
  poll,
  onStop,
}: {
  g: JobGroup;
  name: string;
  poll: boolean;
  onStop?: (job: JobItem) => void;
}) {
  const { n } = useWords();
  const jobs = useActivityJobs("waiting", { poll, group: g.id }).data ?? [];
  const more = g.queued - jobs.length;
  return (
    <ul className="divide-y divide-border pl-7" aria-label={name}>
      {jobs.map((j) => (
        <LiveJob key={j.id} job={j} onStop={onStop} />
      ))}
      {jobs.length > 0 && more > 0 && (
        <li className="py-3 text-xs text-muted-foreground tabular-nums">+ {n(more)}</li>
      )}
    </ul>
  );
}

function DownloadsSection({ downloads }: { downloads: ModelDownload[] }) {
  const { t, bytes, left, tell } = useWords();
  const admin = useMe().data?.is_admin;
  const remove = useDeleteModel();
  return (
    <Section title={t("jobs.downloads")} hint={t("jobs.downloadsHint")}>
      <ul className={list} aria-label={t("jobs.downloads")}>
        {downloads.map((d) => {
          const cancel = () => tell(remove.mutateAsync(d.id), t("jobs.cancelledDownload"));
          return (
            <ItemMenu
              key={d.id}
              actions={[
                admin && {
                  label: t("jobs.cancelDownload"),
                  icon: X,
                  destructive: true,
                  onSelect: cancel,
                },
              ]}
            >
              <li className="flex items-start gap-3 py-3">
                <div className="min-w-0 flex-1">
                  <p className="text-sm">{d.name}</p>
                  <Bar done={d.bytes_done} total={d.bytes_total} label={d.name} />
                  <p className="mt-1 text-xs text-muted-foreground tabular-nums">
                    {sentence([
                      t("jobs.progress", {
                        done: bytes(d.bytes_done),
                        total: bytes(d.bytes_total),
                      }),
                      !!d.bytes_per_second && t("jobs.speed", { speed: bytes(d.bytes_per_second) }),
                      d.eta_seconds != null ? left(d.eta_seconds) : t("jobs.estimating"),
                    ])}
                  </p>
                </div>
                {admin && (
                  <RowButton
                    icon={X}
                    label={t("jobs.cancelDownload")}
                    name={d.name}
                    disabled={remove.isPending}
                    onClick={cancel}
                  />
                )}
              </li>
            </ItemMenu>
          );
        })}
      </ul>
    </Section>
  );
}

/** A failed or stopped job, which can run again. */
function OverJob({ job, onDismiss }: { job: JobItem; onDismiss?: () => void }) {
  const { t, kind, tell, onError } = useWords();
  const retry = useRetryJob();
  const again = () => tell(retry.mutateAsync(job.id), t("jobs.retried"));
  const error = job.last_error;
  const name = sentence([kind(job.kind), job.label]);
  return (
    <ItemMenu
      actions={[
        job.can_retry && { label: t("jobs.retry"), icon: RotateCw, onSelect: again },
        !!error && {
          label: t("jobs.copyError"),
          icon: Copy,
          onSelect: () =>
            void navigator.clipboard
              .writeText(error)
              .then(() => toast.success(t("jobs.copied")), onError),
        },
        onDismiss && {
          label: t("jobs.dismiss"),
          icon: X,
          separated: true,
          onSelect: onDismiss,
        },
      ]}
    >
      <JobRow job={job}>
        <div className="-my-1.5 flex shrink-0">
          {job.can_retry && (
            <RowButton
              icon={RotateCw}
              label={t("jobs.retry")}
              name={name}
              disabled={retry.isPending}
              onClick={again}
            />
          )}
          {onDismiss && (
            <RowButton icon={X} label={t("jobs.dismiss")} name={name} onClick={onDismiss} />
          )}
        </div>
      </JobRow>
    </ItemMenu>
  );
}

function FailuresSection() {
  const { t, tell, onError } = useWords();
  const jobs = useActivityJobs("failed", { poll: false }).data ?? [];
  const dismiss = useDismissJobs();
  return (
    <Section title={t("jobs.failures")}>
      {jobs.length === 0 ? (
        <Empty>{t("jobs.failuresEmpty")}</Empty>
      ) : (
        <>
          <ul className={list} aria-label={t("jobs.failures")}>
            {jobs.map((j) => (
              <OverJob key={j.id} job={j} onDismiss={() => tell(dismiss.mutateAsync(j.id))} />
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
                    toast.success(t("jobs.dismissed", { count: r?.dismissed ?? 0 })),
                  onError,
                })
              }
            >
              {t("jobs.dismissAll")}
            </Button>
          )}
        </>
      )}
    </Section>
  );
}

/** Each kind of work: paused, turned off or on, by the owner and admins. */
function WorkSection({ groups }: { groups: JobGroup[] }) {
  const { t } = useWords();
  return (
    <Section title={t("jobs.work")} hint={t("jobs.workHint")}>
      <ul className={list} aria-label={t("jobs.work")}>
        {groups.map((g) => (
          <WorkRow key={g.id} g={g} />
        ))}
      </ul>
    </Section>
  );
}

function WorkRow({ g }: { g: JobGroup }) {
  const { t, group, n, onError } = useWords();
  const update = useUpdateJobGroup();
  const name = group(g.id);
  const off = !!g.disabled_at;
  const paused = !!g.paused_at;
  const pause = () => update.mutate({ id: g.id, paused: !paused }, { onError });
  const turn = (enabled: boolean) =>
    update.mutate(
      { id: g.id, enabled },
      {
        onSuccess: () => toast.success(t(enabled ? "jobs.turnedOn" : "jobs.turnedOff", { name })),
        onError,
      },
    );
  return (
    <li className="flex min-h-14 items-center gap-3 py-2">
      <div className="min-w-0 flex-1">
        <p className={cn("text-sm", off && "text-muted-foreground")}>{name}</p>
        <p className="text-xs text-muted-foreground tabular-nums">
          {sentence([
            off ? t("jobs.off") : paused && t("jobs.status.paused"),
            g.done_today > 0 && t("jobs.doneToday", { count: n(g.done_today) }),
            !g.can_disable && t("jobs.essential"),
          ])}
        </p>
      </div>
      {g.can_disable && (
        <Switch
          aria-label={name}
          checked={!off}
          disabled={update.isPending}
          onCheckedChange={turn}
        />
      )}
      {off ? (
        // The switch stays where it is when it turns the pause off with it.
        <span className="size-(--control) shrink-0" />
      ) : (
        <RowButton
          icon={paused ? Play : Pause}
          label={t(paused ? "jobs.resume" : "jobs.pause")}
          name={name}
          disabled={update.isPending}
          onClick={pause}
        />
      )}
    </li>
  );
}

function HistorySection({ manager }: { manager: boolean }) {
  const { t } = useWords();
  const history = useActivityHistory();
  const jobs = history.data?.pages.flat() ?? [];
  return (
    <Section title={t("jobs.history")}>
      {jobs.length === 0 ? (
        <Empty>{t("jobs.historyEmpty")}</Empty>
      ) : (
        <ul className={list} aria-label={t("jobs.history")}>
          {jobs.map((j) =>
            manager && j.can_retry ? <OverJob key={j.id} job={j} /> : <JobRow key={j.id} job={j} />,
          )}
        </ul>
      )}
      {history.hasNextPage && (
        <Button
          variant="ghost"
          className="mt-4 rounded-full"
          disabled={history.isFetchingNextPage}
          onClick={() => history.fetchNextPage()}
        >
          {t("jobs.more")}
        </Button>
      )}
    </Section>
  );
}
