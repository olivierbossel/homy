import {
  formatDate,
  type SharedTodoInfo,
  type SharedTodoTask,
  sharedTodoUrl,
  useShareBase,
  useSharedTodo,
  useSharedTodoInfo,
  useSharedTodoOps,
  useSharedTodoUnlock,
} from "@homy/core";
import { useQuery } from "@tanstack/react-query";
import { useParams } from "@tanstack/react-router";
import { CalendarDays, Flag, MessageCircle, Paperclip, User } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { LinkGate, useGrant } from "@/components/link-gate";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";
import { FileDialog } from "./files";
import { AddTask, Tick, useWhen } from "./parts";

/**
 * A list as anyone holding its link sees it, without an account: its tasks, to read and (when the
 * link allows it) to complete and add. A link with a password asks for it first.
 */
export function SharedTodoPage() {
  const { t } = useTranslation();
  const { token } = useParams({ strict: false }) as { token: string };
  const [grant, setGrant] = useGrant(`homy.todo.${token}`);
  return (
    <LinkGate
      module="todo"
      title={t("todo.links.protected")}
      info={useSharedTodoInfo(token, grant)}
      onPassword={useSharedTodoUnlock(token)}
      onGrant={setGrant}
    >
      {(info) => <SharedTodo token={token} grant={grant} info={info} />}
    </LinkGate>
  );
}

function SharedTodo({
  token,
  grant,
  info,
}: {
  token: string;
  grant: string | null;
  info: SharedTodoInfo;
}) {
  const { t, i18n } = useTranslation();
  const list = useSharedTodo(token, grant);
  const ops = useSharedTodoOps(token, grant);
  const [open, setOpen] = useState<string | null>(null);
  /** Ticks on their way to the server. */
  const [ticking, setTicking] = useState<Record<string, boolean>>({});
  const tasks = (list.data?.tasks ?? []).map((x) => ({ ...x, done: ticking[x.id] ?? x.done }));
  const tick = async (task: SharedTodoTask) => {
    setTicking((now) => ({ ...now, [task.id]: !task.done }));
    try {
      await ops.done(task.id, !task.done);
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setTicking(({ [task.id]: _, ...rest }) => rest);
    }
  };
  const top = tasks.filter((x) => !x.parent_id);
  const done = top.filter((x) => x.done);
  const groups = [
    { id: null, name: "" },
    ...(list.data?.sections ?? []).map(({ id, name }) => ({ id, name })),
  ];
  const row = (task: SharedTodoTask) => (
    <li key={task.id}>
      <Row
        task={task}
        canTick={info.can_edit}
        onTick={() => void tick(task)}
        onOpen={info.include_details ? () => setOpen(task.id) : undefined}
      />
      {tasks.some((s) => s.parent_id === task.id) && (
        <ul className="pl-8">
          {tasks
            .filter((s) => s.parent_id === task.id)
            .map((s) => (
              <li key={s.id}>
                <Row
                  task={s}
                  canTick={info.can_edit}
                  onTick={() => void tick(s)}
                  onOpen={info.include_details ? () => setOpen(s.id) : undefined}
                />
              </li>
            ))}
        </ul>
      )}
    </li>
  );
  return (
    <div className="mx-auto grid min-h-dvh max-w-3xl grid-cols-[minmax(0,1fr)] content-start gap-6 p-4 sm:p-8">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <Logo />
        <p className="text-sm text-muted-foreground">
          {t(info.can_edit ? "share.sharedToEdit" : "share.sharedWithYou")}
        </p>
      </header>
      <main className="grid grid-cols-[minmax(0,1fr)] gap-4">
        <h1 className="px-2 text-2xl font-light tracking-tight break-words">{info.name}</h1>
        {info.can_edit && (
          <AddTask
            label={t("todo.addTask")}
            placeholder={t("todo.addTask")}
            plain
            onAdd={async (added) => {
              for (const x of added) await ops.add(x.title, null);
            }}
          />
        )}
        {list.error ? (
          <p className="px-2 text-muted-foreground">{errorMessage(list.error, t)}</p>
        ) : !list.data ? (
          <Skeleton className="h-64 rounded-3xl" />
        ) : (
          <section className="panel p-2 sm:p-4">
            {tasks.length === 0 && (
              <p className="px-4 py-6 text-sm text-muted-foreground">{t("todo.emptySection")}</p>
            )}
            {groups.map((g) => {
              const here = top.filter((x) => !x.done && (x.section_id ?? null) === g.id);
              if (here.length === 0) return null;
              return (
                <div key={g.id ?? "none"} className="pb-1">
                  {g.name && <h2 className="px-4 pt-3 pb-1 text-sm font-medium">{g.name}</h2>}
                  <ul>{here.map(row)}</ul>
                </div>
              );
            })}
            {done.length > 0 && (
              <div>
                <h2 className="px-4 pt-3 pb-1 text-sm text-muted-foreground">
                  {t("todo.done", { count: done.length })}
                </h2>
                <ul>{done.map(row)}</ul>
              </div>
            )}
          </section>
        )}
        {info.expires_at && (
          <p className="px-2 text-sm text-muted-foreground">
            {t("share.expires", {
              date: formatDate(info.expires_at, i18n.language, { dateStyle: "medium" }),
            })}
          </p>
        )}
      </main>
      <Details
        task={tasks.find((x) => x.id === open) ?? null}
        token={token}
        grant={grant}
        onClose={() => setOpen(null)}
      />
    </div>
  );
}

function Row({
  task,
  canTick,
  onTick,
  onOpen,
}: {
  task: SharedTodoTask;
  canTick: boolean;
  onTick: () => void;
  onOpen?: () => void;
}) {
  const { t } = useTranslation();
  const when = useWhen();
  const body = (
    <>
      <span className="flex min-w-0 items-center gap-2">
        {task.important && (
          <Flag
            role="img"
            aria-label={t("todo.important")}
            className="size-3.5 shrink-0 fill-current"
          />
        )}
        <span
          className={cn("min-w-0 break-words", task.done && "text-muted-foreground line-through")}
        >
          {task.title}
        </span>
      </span>
      <span className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-sm text-muted-foreground empty:hidden">
        {!task.done && task.due_date && (
          <span className="inline-flex items-center gap-1 tabular-nums">
            <CalendarDays className="size-3.5" aria-hidden />
            <span className="inline-block first-letter:uppercase">
              {when(task.due_date, task.due_time)}
            </span>
          </span>
        )}
        {task.assignee_name && (
          <span className="inline-flex items-center gap-1">
            <User className="size-3.5" aria-hidden />
            {task.assignee_name}
          </span>
        )}
        {task.comments.length > 0 && (
          <span className="inline-flex items-center gap-1 tabular-nums">
            <MessageCircle className="size-3.5" aria-hidden />
            {t("todo.commentCount", { count: task.comments.length })}
          </span>
        )}
        {task.files.length > 0 && (
          <span className="inline-flex items-center gap-1 tabular-nums">
            <Paperclip className="size-3.5" aria-hidden />
            {t("todo.fileCount", { count: task.files.length })}
          </span>
        )}
      </span>
    </>
  );
  return (
    <div
      className={cn(
        "flex items-center gap-1 rounded-row pr-2 transition",
        onOpen && "hover:bg-accent/60",
      )}
    >
      <Tick
        task={{ title: task.title, completed_at: task.done ? "done" : null }}
        disabled={!canTick}
        onTick={onTick}
      />
      {onOpen ? (
        <button
          type="button"
          onClick={onOpen}
          aria-label={t("todo.links.open", { name: task.title })}
          className="grid min-w-0 flex-1 gap-0.5 py-3 text-left"
        >
          {body}
        </button>
      ) : (
        <div className="grid min-w-0 flex-1 gap-0.5 py-3">{body}</div>
      )}
    </div>
  );
}

/** What a link with details says of a task. */
function Details({
  task,
  token,
  grant,
  onClose,
}: {
  task: SharedTodoTask | null;
  token: string;
  grant: string | null;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const when = useWhen();
  const base = useShareBase();
  const { value: shown } = useLeaving(task);
  const [file, setFile] = useState<SharedTodoTask["files"][number] | null>(null);
  const { value: fileShown } = useLeaving(file);
  const content = useQuery({
    queryKey: ["shared-todo", token, grant, "file", fileShown?.id],
    enabled: !!fileShown,
    retry: false,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => {
      const r = await fetch(sharedTodoUrl(base, token, `files/${fileShown?.id}`, grant));
      if (!r.ok) throw new Error(r.statusText);
      return r.blob();
    },
  });
  const about = shown && [
    shown.assignee_name,
    shown.due_date && when(shown.due_date, shown.due_time),
  ];
  return (
    <>
      <Dialog open={!!task} onOpenChange={(o) => !o && onClose()}>
        <DialogContent size="lg">
          <DialogHeader>
            <DialogTitle className="pr-8 leading-tight break-words">{shown?.title}</DialogTitle>
            <DialogDescription className={cn(!about?.some(Boolean) && "sr-only")}>
              {about?.filter(Boolean).join(" · ") || t("todo.task")}
            </DialogDescription>
          </DialogHeader>
          <DialogBody>
            {shown?.description && (
              <p className="break-words whitespace-pre-wrap">{shown.description}</p>
            )}
            {!!shown?.files.length && (
              <ul className="flex flex-wrap gap-2" aria-label={t("todo.files")}>
                {shown.files.map((f) => (
                  <li key={f.id} className="max-w-full">
                    <Button variant="outline" className="max-w-full" onClick={() => setFile(f)}>
                      <Paperclip />
                      <span className="truncate">{f.name}</span>
                    </Button>
                  </li>
                ))}
              </ul>
            )}
            {!!shown?.comments.length && (
              <ul className="grid gap-3" aria-label={t("todo.comments")}>
                {shown.comments.map((c) => (
                  <li key={c.id} className="rounded-2xl bg-secondary px-4 py-3">
                    <p className="text-xs text-muted-foreground">
                      {c.author_name ?? t("todo.formerMember")} ·{" "}
                      {formatDate(c.created_at, i18n.language, { day: "numeric", month: "short" })}
                    </p>
                    <p className="break-words whitespace-pre-wrap">{c.body}</p>
                  </li>
                ))}
              </ul>
            )}
          </DialogBody>
        </DialogContent>
      </Dialog>
      <FileDialog open={!!file} file={fileShown} content={content} onClose={() => setFile(null)} />
    </>
  );
}
