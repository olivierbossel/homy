import {
  formatDate,
  LOG_LIST_MAX,
  type LogIssue,
  type LogScope,
  logsForAgent,
  useInstanceAbout,
  useLogIssue,
  useLogIssues,
  useUpdateLogIssue,
} from "@homy/core";
import { Bot, Check, CircleSlash, ListTree, RotateCcw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { TraceDialog, Words } from "@/components/logs-panel";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";

const STATUSES = ["open", "fixed", "ignored"] as const;

/** What to do about an issue: an installation admin's choice. */
function useIssueActions(scope: LogScope) {
  const { t } = useTranslation();
  const update = useUpdateLogIssue();
  return (issue: LogIssue): ItemActions => {
    if (scope !== "instance") return [];
    const set = (status: string) => () =>
      update.mutate({ id: issue.id, status }, { onError: (e) => toast.error(errorMessage(e, t)) });
    return [
      issue.status !== "fixed" && {
        label: t("logs.issues.markFixed"),
        icon: Check,
        onSelect: set("fixed"),
      },
      issue.status === "open" && {
        label: t("logs.issues.ignore"),
        icon: CircleSlash,
        onSelect: set("ignored"),
      },
      issue.status !== "open" && {
        label: t("logs.issues.reopen"),
        icon: RotateCcw,
        onSelect: set("open"),
      },
    ];
  };
}

/** Errors grouped into issues. Installation admins say what became of them; owners read. */
export function IssuesPanel({ scope }: { scope: LogScope }) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<string>("open");
  const [open, setOpen] = useState<string | null>(null);
  const issues = useLogIssues(scope, status);
  const actionsOf = useIssueActions(scope);
  return (
    <section className="panel grid max-w-5xl grid-cols-[minmax(0,1fr)] gap-6 p-(--panel-pad)">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 className="text-lg font-medium">{t("logs.issues.title")}</h2>
          <p className="mt-1 max-w-prose text-sm text-muted-foreground">{t("logs.issues.hint")}</p>
        </div>
        <Select value={status} onValueChange={setStatus}>
          <SelectTrigger aria-label={t("logs.issues.status")} className="rounded-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {STATUSES.map((s) => (
              <SelectItem key={s} value={s}>
                {t(`logs.issues.statuses.${s}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {issues.error ? (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage(issues.error, t)}
        </p>
      ) : !issues.data ? (
        <Skeleton className="h-12" />
      ) : issues.data.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("logs.issues.empty")}</p>
      ) : (
        <ul className="divide-y divide-border" aria-label={t("logs.issues.title")}>
          {issues.data.map((i) => {
            const actions: ItemActions = [
              { label: t("logs.issues.open"), icon: ListTree, onSelect: () => setOpen(i.id) },
              ...actionsOf(i),
            ];
            const facts = [
              t("logs.issues.times", { count: i.count }),
              !!i.households && t("logs.issues.households", { count: i.households }),
              i.app && t(`nav.${i.app}`),
              t("logs.issues.last", { date: formatDate(i.last_seen, i18n.language) }),
            ].filter(Boolean);
            return (
              <ItemMenu key={i.id} actions={actions}>
                <li className="flex items-start gap-2 py-2">
                  <button
                    type="button"
                    className="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)] gap-1 rounded-row px-3 py-2 text-left hover:bg-accent/50"
                    onClick={() => setOpen(i.id)}
                  >
                    <span className="flex flex-wrap items-center gap-2">
                      <code className="font-mono text-xs text-muted-foreground">{i.event}</code>
                      {i.returned_at && <Badge variant="secondary">{t("logs.issues.back")}</Badge>}
                    </span>
                    <span className="wrap-anywhere" lang="en">
                      {i.message ?? i.place ?? i.code}
                    </span>
                    <span className="text-sm text-muted-foreground tabular-nums">
                      {facts.join(" · ")}
                    </span>
                  </button>
                  <ItemMenuButton actions={actions} label={t("logs.issues.actions")} />
                </li>
              </ItemMenu>
            );
          })}
        </ul>
      )}
      {(issues.data?.length ?? 0) >= LOG_LIST_MAX && (
        <p className="text-sm text-muted-foreground">
          {t("logs.latestOnly", { count: LOG_LIST_MAX })}
        </p>
      )}
      <IssueDialog scope={scope} id={open} onClose={() => setOpen(null)} />
    </section>
  );
}

function IssueDialog({
  scope,
  id,
  onClose,
}: {
  scope: LogScope;
  id: string | null;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const detail = useLogIssue(scope, id);
  const update = useUpdateLogIssue();
  const actionsOf = useIssueActions(scope);
  const version = useInstanceAbout(scope === "instance").data?.version;
  const [note, setNote] = useState("");
  const [trace, setTrace] = useState<string | null>(null);
  const d = detail.data;
  const copy = (list: Parameters<typeof logsForAgent>[0]) =>
    void navigator.clipboard.writeText(logsForAgent(list)).then(
      () => toast.success(t("logs.copied", { count: list.length })),
      (e: unknown) => toast.error(errorMessage(e, t)),
    );
  return (
    <>
      <Dialog open={!!id} onOpenChange={(o) => !o && onClose()}>
        <DialogContent size="2xl">
          <DialogHeader>
            <DialogTitle className="wrap-anywhere">{d?.issue.event ?? "…"}</DialogTitle>
            <DialogDescription>
              {d &&
                t("logs.issues.since", {
                  date: formatDate(d.issue.first_seen, i18n.language),
                  version: d.issue.first_version,
                })}
              {d?.issue.fixed_in && ` · ${t("logs.issues.fixedIn", { version: d.issue.fixed_in })}`}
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
                <div className="flex flex-wrap gap-2">
                  {actionsOf(d.issue).map(
                    (a) =>
                      a && (
                        <Button
                          key={a.label}
                          variant="outline"
                          className="rounded-full"
                          disabled={update.isPending}
                          onClick={a.onSelect}
                        >
                          {a.icon && <a.icon />} {a.label}
                        </Button>
                      ),
                  )}
                  <Button
                    variant="outline"
                    className="rounded-full"
                    disabled={d.examples.length === 0}
                    onClick={() => copy([...d.changes, ...d.examples])}
                  >
                    <Bot /> {t("logs.copyForAgent")}
                  </Button>
                </div>
                {scope === "instance" && d.issue.status === "open" && version && (
                  <p className="text-sm text-muted-foreground">
                    {t("logs.issues.markFixedHint", { version })}
                  </p>
                )}
                <Entries
                  title={t("logs.issues.examples")}
                  scope={scope}
                  entries={d.examples}
                  onOpen={setTrace}
                />
                <Entries
                  title={t("logs.issues.changes")}
                  scope={scope}
                  entries={d.changes}
                  onOpen={setTrace}
                />
                {scope === "instance" && (
                  <div className="grid gap-3">
                    <h3 className="font-medium">{t("logs.issues.notes")}</h3>
                    <ul className="grid gap-3" aria-label={t("logs.issues.notes")}>
                      {d.notes.map((n) => (
                        <li key={n.id} className="rounded-xl bg-secondary p-3">
                          <p className="wrap-anywhere whitespace-pre-wrap">{n.text}</p>
                          <p className="mt-1 text-sm text-muted-foreground">
                            {n.by_agent
                              ? t("logs.issues.byAgent", { name: n.user_name ?? "?" })
                              : n.user_name}{" "}
                            · {formatDate(n.at, i18n.language)}
                          </p>
                        </li>
                      ))}
                    </ul>
                    <form
                      className="grid gap-2"
                      onSubmit={(e) => {
                        e.preventDefault();
                        if (!note.trim()) return;
                        update.mutate(
                          { id: d.issue.id, note },
                          {
                            onSuccess: () => setNote(""),
                            onError: (err) => toast.error(errorMessage(err, t)),
                          },
                        );
                      }}
                    >
                      <Label htmlFor="issue-note">{t("logs.issues.note")}</Label>
                      <Textarea
                        id="issue-note"
                        value={note}
                        maxLength={4000}
                        onChange={(e) => setNote(e.target.value)}
                      />
                      <Button
                        type="submit"
                        className="w-fit rounded-full px-5"
                        disabled={!note.trim() || update.isPending}
                      >
                        {t("logs.issues.noteSave")}
                      </Button>
                    </form>
                  </div>
                )}
              </div>
            )}
          </DialogBody>
        </DialogContent>
      </Dialog>
      <TraceDialog scope={scope} id={trace} onClose={() => setTrace(null)} onCopy={copy} />
    </>
  );
}

function Entries({
  title,
  scope,
  entries,
  onOpen,
}: {
  title: string;
  scope: LogScope;
  entries: Parameters<typeof logsForAgent>[0];
  onOpen: (trace: string | null) => void;
}) {
  if (entries.length === 0) return null;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
      <h3 className="font-medium">{title}</h3>
      <ul className="divide-y divide-border" aria-label={title}>
        {entries.map((e) => (
          <li key={e.id} className="py-1">
            <button
              type="button"
              className="w-full rounded-row px-3 py-2 hover:bg-accent/50"
              disabled={!e.trace_id}
              onClick={() => onOpen(e.trace_id ?? null)}
            >
              <Words entry={e} scope={scope} />
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
