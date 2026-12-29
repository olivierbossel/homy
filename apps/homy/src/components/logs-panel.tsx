import {
  APP_IDS,
  LOG_LEVELS,
  LOG_SOURCES,
  type LogEntry,
  type LogFilters,
  type LogScope,
  logsForAgent,
  useInstanceHouseholds,
  useInstanceUsers,
  useLogs,
  useLogTrace,
  useMembers,
} from "@homy/core";
import { Bot, Filter, ListTree, Loader2, RotateCw, UserRound } from "lucide-react";
import { useDeferredValue, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { MemberItem } from "@/components/person";
import { focusMain } from "@/components/shell/keyboard";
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
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const ALL = "all";
/** How far back, in hours. */
const PERIODS = { hour: 1, day: 24, week: 168 } as const;

interface Choice {
  period: string;
  level: string;
  source: string;
  app: string;
  member: string;
  household: string;
}

const START: Choice = {
  period: "day",
  level: "info",
  source: ALL,
  app: ALL,
  member: ALL,
  household: ALL,
};

function Pick({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { value: string; label: string; person?: boolean }[];
  onChange: (value: string) => void;
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger aria-label={label} className="rounded-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((o) =>
          o.person ? (
            <MemberItem key={o.value} userId={o.value} name={o.label} />
          ) : (
            <SelectItem key={o.value} value={o.value}>
              {o.label}
            </SelectItem>
          ),
        )}
      </SelectContent>
    </Select>
  );
}

/** Reads the logs: filters, entries newest first, and all that one action caused. */
export function LogsPanel({ scope }: { scope: LogScope }) {
  const { t } = useTranslation();
  const [choice, setChoice] = useState(START);
  const [text, setText] = useState("");
  const words = useDeferredValue(text.trim());
  const [event, setEvent] = useState<string | null>(null);
  const [trace, setTrace] = useState<string | null>(null);
  // Counted again when the filters change or on refresh, so that paging keeps the same start.
  const [since, setSince] = useState(() => Date.now());

  const filters = useMemo((): LogFilters => {
    const hours = PERIODS[choice.period as keyof typeof PERIODS];
    const of = (v: string) => (v === ALL ? undefined : v);
    return {
      from: hours ? new Date(since - hours * 3_600_000).toISOString() : undefined,
      level: choice.level,
      source: of(choice.source),
      app: of(choice.app),
      member: of(choice.member),
      household: of(choice.household),
      event: event ?? undefined,
      text: words || undefined,
    };
  }, [choice, event, words, since]);
  const logs = useLogs(scope, filters);
  const entries = logs.data?.pages.flatMap((p) => p.entries) ?? [];
  const set = (part: Partial<Choice>) => {
    setSince(Date.now());
    setChoice((c) => ({ ...c, ...part }));
  };
  const copy = (list: readonly LogEntry[]) =>
    void navigator.clipboard.writeText(logsForAgent(list)).then(
      () => toast.success(t("logs.copied", { count: list.length })),
      (e: unknown) => toast.error(errorMessage(e, t)),
    );

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4">
      <search className="flex flex-wrap items-center gap-2" aria-label={t("logs.filters")}>
        <Input
          type="search"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={t("logs.search")}
          aria-label={t("logs.search")}
          className="h-(--control) w-full rounded-full sm:w-56"
        />
        <Pick
          label={t("logs.period")}
          value={choice.period}
          onChange={(period) => set({ period })}
          options={[...Object.keys(PERIODS), ALL].map((v) => ({
            value: v,
            label: t(`logs.periods.${v}`),
          }))}
        />
        <Pick
          label={t("logs.level")}
          value={choice.level}
          onChange={(level) => set({ level })}
          options={LOG_LEVELS.map((v) => ({ value: v, label: t(`logs.atLeast.${v}`) }))}
        />
        <Pick
          label={t("logs.app")}
          value={choice.app}
          onChange={(app) => set({ app })}
          options={[
            { value: ALL, label: t("logs.allApps") },
            ...APP_IDS.map((id) => ({ value: id, label: t(`nav.${id}`) })),
          ]}
        />
        <Pick
          label={t("logs.source")}
          value={choice.source}
          onChange={(source) => set({ source })}
          options={[
            { value: ALL, label: t("logs.allSources") },
            ...LOG_SOURCES.map((v) => ({ value: v, label: t(`logs.sources.${v}`) })),
          ]}
        />
        {scope === "instance" ? (
          <InstancePicks choice={choice} set={set} />
        ) : (
          <MemberPick choice={choice} set={set} />
        )}
        {event && (
          <Button variant="secondary" className="rounded-full" onClick={() => setEvent(null)}>
            <Filter /> {t("logs.onlyEvent", { event })}
          </Button>
        )}
        <span className="flex-1" />
        <Button
          variant="ghost"
          size="icon"
          className="rounded-full"
          aria-label={t("logs.refresh")}
          onClick={() => {
            setSince(Date.now());
            void logs.refetch();
          }}
        >
          <RotateCw />
        </Button>
        <Button
          variant="outline"
          className="rounded-full"
          disabled={entries.length === 0}
          onClick={() => copy(entries)}
        >
          <Bot /> {t("logs.copyForAgent")}
        </Button>
      </search>

      {logs.error ? (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage(logs.error, t)}
        </p>
      ) : !logs.data ? (
        <div className="grid gap-2">
          <Skeleton className="h-12" />
          <Skeleton className="h-12" />
          <Skeleton className="h-12" />
        </div>
      ) : entries.length === 0 ? (
        <p className="py-8 text-center text-sm text-muted-foreground">{t("logs.empty")}</p>
      ) : (
        <ul className="divide-y divide-border" aria-label={t("logs.title")}>
          {entries.map((e) => (
            <Row
              key={e.id}
              entry={e}
              scope={scope}
              onOpen={() => setTrace(e.trace_id ?? null)}
              actions={[
                !!e.trace_id && {
                  label: t("logs.openTrace"),
                  icon: ListTree,
                  onSelect: () => setTrace(e.trace_id ?? null),
                },
                { label: t("logs.copyForAgent"), icon: Bot, onSelect: () => copy([e]) },
                {
                  label: t("logs.onlyThis"),
                  icon: Filter,
                  separated: true,
                  onSelect: () => setEvent(e.event),
                },
                !!e.user_id && {
                  label: t("logs.onlyMember"),
                  icon: UserRound,
                  onSelect: () => set({ member: e.user_id ?? ALL }),
                },
              ]}
            />
          ))}
        </ul>
      )}
      {logs.hasNextPage && (
        <Button
          variant="outline"
          className="justify-self-center rounded-full"
          disabled={logs.isFetchingNextPage}
          onClick={() => void logs.fetchNextPage()}
        >
          {logs.isFetchingNextPage && <Loader2 className="animate-spin" />}
          {t("logs.older")}
        </Button>
      )}
      <TraceDialog scope={scope} id={trace} onClose={() => setTrace(null)} onCopy={copy} />
    </div>
  );
}

type Picks = { choice: Choice; set: (part: Partial<Choice>) => void };

function InstancePicks({ choice, set }: Picks) {
  const { t } = useTranslation();
  const households = useInstanceHouseholds().data ?? [];
  const users = useInstanceUsers().data ?? [];
  return (
    <>
      <Pick
        label={t("logs.household")}
        value={choice.household}
        onChange={(household) => set({ household })}
        options={[
          { value: ALL, label: t("logs.allHouseholds") },
          ...households.map((h) => ({ value: h.id, label: h.name })),
        ]}
      />
      <Pick
        label={t("logs.member")}
        value={choice.member}
        onChange={(member) => set({ member })}
        options={[
          { value: ALL, label: t("logs.everyone") },
          ...users.map((u) => ({ value: u.id, label: u.name, person: true })),
        ]}
      />
    </>
  );
}

function MemberPick({ choice, set }: Picks) {
  const { t } = useTranslation();
  const members = useMembers().data ?? [];
  return (
    <Pick
      label={t("logs.member")}
      value={choice.member}
      onChange={(member) => set({ member })}
      options={[
        { value: ALL, label: t("logs.everyone") },
        ...members.map((m) => ({ value: m.user_id, label: m.name, person: true })),
      ]}
    />
  );
}

function LevelBadge({ level }: { level: string }) {
  const { t } = useTranslation();
  return (
    <Badge
      variant={level === "error" ? "destructive" : level === "warn" ? "secondary" : "outline"}
      className="w-fit"
    >
      {t(`logs.levels.${level}`)}
    </Badge>
  );
}

/** The technical words stay English, as an agent or a developer will search for them. */
export function Words({ entry: e, scope }: { entry: LogEntry; scope: LogScope }) {
  const { t, i18n } = useTranslation();
  const at = new Intl.DateTimeFormat(i18n.language, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(new Date(e.at));
  const about = [
    at,
    scope === "instance" && e.household_name,
    e.user_name,
    e.space_kind && t(`logs.spaces.${e.space_kind}`),
    e.app && t(`nav.${e.app}`),
    e.duration_ms != null && `${e.duration_ms.toLocaleString(i18n.language)} ms`,
  ].filter(Boolean);
  return (
    <span className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-1 text-left">
      <span className="flex min-w-0 flex-wrap items-center gap-2">
        <LevelBadge level={e.level} />
        <code className="font-mono text-xs text-muted-foreground">{e.event}</code>
      </span>
      <span className="text-sm wrap-anywhere" lang="en">
        {e.limited ? (e.route ?? t("logs.limited")) : e.message}
      </span>
      <span className="text-xs text-muted-foreground tabular-nums">{about.join(" · ")}</span>
    </span>
  );
}

function Row({
  entry,
  scope,
  actions,
  onOpen,
}: {
  entry: LogEntry;
  scope: LogScope;
  actions: ItemActions;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-start gap-2 py-2">
        <button
          type="button"
          className="min-w-0 flex-1 rounded-row px-3 py-2 hover:bg-accent/50"
          onClick={onOpen}
          disabled={!entry.trace_id}
        >
          <Words entry={entry} scope={scope} />
        </button>
        <ItemMenuButton actions={actions} label={t("logs.actions", { event: entry.event })} />
      </li>
    </ItemMenu>
  );
}

export function TraceDialog({
  scope,
  id,
  onClose,
  onCopy,
}: {
  scope: LogScope;
  id: string | null;
  onClose: () => void;
  onCopy: (entries: readonly LogEntry[]) => void;
}) {
  const { t } = useTranslation();
  const trace = useLogTrace(scope, id);
  const entries = trace.data ?? [];
  const opener = useRef<HTMLElement | null>(null);
  return (
    <Dialog open={!!id} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        size="xl"
        onOpenAutoFocus={() => {
          const el = document.activeElement as HTMLElement | null;
          // Opened from an entry's "…" menu, which closes: focus goes back to its button.
          const button = el?.closest("[role=menu]")?.getAttribute("aria-labelledby");
          opener.current = button ? document.getElementById(button) : el;
        }}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          const el = opener.current;
          if (el?.isConnected && el !== document.body) el.focus({ preventScroll: true });
          else focusMain();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t("logs.trace")}</DialogTitle>
          <DialogDescription>{t("logs.traceHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody className="gap-4">
          <code className="font-mono text-xs break-all text-muted-foreground">{id}</code>
          <Button
            variant="outline"
            className="w-fit rounded-full"
            disabled={entries.length === 0}
            onClick={() => onCopy(entries)}
          >
            <Bot /> {t("logs.copyForAgent")}
          </Button>
          {trace.isPending && <Skeleton className="h-24" />}
          {trace.error && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(trace.error, t)}
            </p>
          )}
          <ol className="grid grid-cols-[minmax(0,1fr)] gap-4" aria-label={t("logs.trace")}>
            {entries.map((e) => (
              <li
                key={e.id}
                className={cn(
                  "grid grid-cols-[minmax(0,1fr)] gap-2 border-l-2 border-border pl-4",
                  e.level === "error" && "border-destructive",
                )}
              >
                <Words entry={e} scope={scope} />
                {Object.keys(e.details).length > 0 && (
                  <pre className="rounded-xl bg-secondary p-3 font-mono text-xs wrap-anywhere whitespace-pre-wrap">
                    {JSON.stringify(e.details, null, 2)}
                  </pre>
                )}
              </li>
            ))}
          </ol>
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
