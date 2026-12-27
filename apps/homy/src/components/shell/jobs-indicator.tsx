import { useActivityBadge, useIsGuest } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { AlertCircle, ListTodo, Pause } from "lucide-react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";

type State = "idle" | "busy" | "paused" | "failed";

/** What the background work is doing, in a few words; nothing for guests or before it is known. */
export function useJobsState() {
  const { t } = useTranslation();
  const badge = useActivityBadge(!useIsGuest()).data;
  if (!badge) return null;
  const { failed, job, running, downloads, paused } = badge;
  const kinds = t("jobs.kinds", { returnObjects: true }) as Record<string, string>;
  const label = job && (kinds[job.kind] ?? job.kind);
  const busy = running > 0 || downloads > 0 || !!job;
  // What runs comes first; failures then show as a count beside it.
  const state: State = busy ? "busy" : failed > 0 ? "failed" : paused ? "paused" : "idle";
  const doing =
    job?.percent != null
      ? t("jobs.percent", { label, percent: job.percent })
      : running > 1
        ? t("jobs.summary", { count: running })
        : (label ?? t(downloads > 0 ? "jobs.downloading" : "jobs.title"));
  const failures = t("jobs.failed", { count: failed });
  const text = {
    failed: failures,
    busy: doing,
    paused: t("jobs.pausedShort"),
    idle: t("jobs.title"),
  }[state];
  const spoken = state !== "failed" && failed > 0 ? `${text}, ${failures}` : text;
  return {
    state,
    text,
    failed,
    percent: busy ? (job?.percent ?? null) : null,
    name: state === "idle" ? text : `${t("jobs.title")}: ${spoken}`,
  };
}

/** A ring that fills with the progress, or turns while it isn't known. */
function Ring({ percent, className }: { percent: number | null; className?: string }) {
  const r = 6.5;
  const around = 2 * Math.PI * r;
  return (
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      className={cn(
        "shrink-0 -rotate-90",
        percent == null && "animate-spin motion-reduce:animate-none",
        className,
      )}
      fill="none"
      strokeWidth={2.5}
    >
      <circle cx={8} cy={8} r={r} className="stroke-foreground/15" />
      <circle
        cx={8}
        cy={8}
        r={r}
        strokeLinecap="round"
        strokeDasharray={around}
        strokeDashoffset={around * (1 - (percent ?? 25) / 100)}
        className="stroke-brand transition-[stroke-dashoffset] duration-500"
      />
    </svg>
  );
}

function StateIcon({
  state,
  percent,
  className,
}: {
  state: State;
  percent: number | null;
  className?: string;
}) {
  if (state === "busy") return <Ring percent={percent} className={className} />;
  const Icon = { idle: ListTodo, paused: Pause, failed: AlertCircle }[state];
  return <Icon className={cn("shrink-0", className)} strokeWidth={1.75} />;
}

/** In the sidebar and the phone's More sheet: always there, and says what runs. */
export function JobsLink({ onClick }: { onClick?: () => void }) {
  const jobs = useJobsState();
  if (!jobs) return null;
  const { state, text, name, failed, percent } = jobs;
  return (
    <Link
      to="/jobs"
      onClick={onClick}
      title={text}
      aria-label={name}
      data-state={state}
      className={cn(
        "mb-0.5 flex h-10 items-center gap-2.5 rounded-full px-3.5 text-sm transition-colors",
        state === "failed"
          ? "bg-destructive/10 text-destructive hover:bg-destructive/15"
          : "text-muted-foreground hover:bg-accent hover:text-foreground data-[status=active]:bg-accent data-[status=active]:font-medium data-[status=active]:text-foreground",
      )}
    >
      <StateIcon state={state} percent={percent} className="size-4" />
      <span className="truncate tabular-nums">{text}</span>
      {failed > 0 && state !== "failed" && (
        <span className="ml-auto flex shrink-0 items-center gap-1 text-xs text-destructive tabular-nums">
          <AlertCircle className="size-3.5" strokeWidth={1.75} />
          {failed}
        </span>
      )}
    </Link>
  );
}

/** In the phone's header, while there is something to see. */
export function JobsButton() {
  const jobs = useJobsState();
  if (!jobs || jobs.state === "idle") return null;
  const { state, name, failed, percent } = jobs;
  return (
    <Link
      to="/jobs"
      aria-label={name}
      className={cn(
        "relative grid size-11 place-items-center rounded-full transition-colors hover:bg-accent",
        state === "failed" ? "text-destructive" : "text-muted-foreground",
      )}
    >
      <StateIcon state={state} percent={percent} className="size-5" />
      {failed > 0 && state !== "failed" && (
        <span className="absolute top-2 right-2 size-2 rounded-full bg-destructive" />
      )}
    </Link>
  );
}
