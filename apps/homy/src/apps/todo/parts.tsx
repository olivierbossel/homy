import {
  daysUntil,
  formatDate,
  formatRelativeDays,
  isOverdue,
  type NewTodoTask,
  newTask,
  parseTaskLine,
  type TodoRepeat,
  type TodoTask,
  taskLines,
  todoTime,
  useCompleteTodo,
} from "@homy/core";
import {
  CalendarDays,
  Check,
  Flag,
  ListTree,
  Loader2,
  MessageCircle,
  Paperclip,
  Plus,
  Repeat,
  User,
  X,
} from "lucide-react";
import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";

/** "today 14:00", "tomorrow", "Fri 9 Jan": when a task is due. */
export function useWhen(): (date: string, time?: string | null) => string {
  const { i18n } = useTranslation();
  const lang = i18n.language;
  return (date, time) => {
    const days = daysUntil(date);
    const day =
      Math.abs(days) <= 1
        ? formatRelativeDays(days, lang)
        : formatDate(date, lang, {
            weekday: days > 1 && days < 7 ? "long" : undefined,
            ...((days <= 1 || days >= 7) && { day: "numeric", month: "short" }),
            year: Math.abs(days) > 300 ? "numeric" : undefined,
          });
    return [day, todoTime(time)].filter(Boolean).join(" ");
  };
}

/** "Every 2 weeks". */
export function useRepeatWords() {
  const { t } = useTranslation();
  return (r: TodoRepeat) => t(`todo.repeats.${r.unit}`, { count: r.every });
}

/** Completing a task: asks first when sub-tasks are open, and offers to undo. */
export function useTicking(): {
  tick: (task: TodoTask, openSubtasks: number) => void;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const complete = useCompleteTodo();
  const [asking, setAsking] = useState<{ task: TodoTask; open: number } | null>(null);
  const { value: shown } = useLeaving(asking);
  // Awaited: the row goes to another place, and drops `mutate` callbacks.
  const set = (id: string, done: boolean) =>
    complete.mutateAsync({ id, done }).then(
      () => true,
      (e: unknown) => {
        toast.error(errorMessage(e, t));
        return false;
      },
    );
  const finish = async (task: TodoTask) => {
    if (await set(task.id, true))
      toast.success(t("todo.completed", { name: task.title }), {
        action: { label: t("todo.undo"), onClick: () => void set(task.id, false) },
      });
  };
  return {
    tick: (task, open) => {
      if (task.completed_at) void set(task.id, false);
      else if (open > 0) setAsking({ task, open });
      else void finish(task);
    },
    dialog: (
      <Dialog open={!!asking} onOpenChange={(o) => !o && setAsking(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("todo.completeAll", { name: shown?.task.title ?? "" })}</DialogTitle>
            <DialogDescription>
              {t("todo.completeAllHint", { count: shown?.open ?? 0 })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setAsking(null)}>
              {t("todo.cancel")}
            </Button>
            <Button
              onClick={() => {
                if (asking) void finish(asking.task);
                setAsking(null);
              }}
            >
              {t("todo.complete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    ),
  };
}

/** The round box of a task. */
export function Tick({
  task,
  disabled,
  onTick,
}: {
  task: Pick<TodoTask, "title" | "completed_at">;
  disabled?: boolean;
  onTick: () => void;
}) {
  const { t } = useTranslation();
  const done = !!task.completed_at;
  return (
    <button
      type="button"
      aria-pressed={done}
      aria-label={t("todo.tick", { name: task.title })}
      disabled={disabled}
      onClick={onTick}
      className="grid size-12 shrink-0 place-items-center rounded-full disabled:opacity-50"
    >
      <span
        className={cn(
          "grid size-6 place-items-center rounded-full ring-2 transition",
          done
            ? "bg-primary text-primary-foreground ring-primary"
            : "ring-border not-disabled:hover:ring-foreground/40",
        )}
      >
        {done && <Check className="size-3.5" strokeWidth={3} />}
      </span>
    </button>
  );
}

/** A task in a list: its box, its name, and what matters about it. A click opens it. */
export function TaskRow({
  task,
  subtasks = 0,
  subtasksDone = 0,
  place,
  mark,
  canTick,
  plain,
  actions,
  onTick,
  onOpen,
}: {
  task: TodoTask;
  subtasks?: number;
  subtasksDone?: number;
  /** Where it is, in My tasks. */
  place?: string;
  /** The mark of its space. */
  mark?: ReactNode;
  canTick: boolean;
  /** In a template: nothing to complete. */
  plain?: boolean;
  actions: ItemActions;
  onTick: () => void;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const when = useWhen();
  const words = useRepeatWords();
  const done = !!task.completed_at;
  return (
    <ItemMenu actions={actions}>
      <div className="flex items-center gap-1 rounded-row pr-2 transition hover:bg-accent/60">
        {plain ? (
          <span className="w-3 shrink-0" />
        ) : (
          <Tick task={task} disabled={!canTick} onTick={onTick} />
        )}
        <button
          type="button"
          onClick={onOpen}
          data-arrow-item
          className="grid min-w-0 flex-1 gap-0.5 py-3 text-left"
        >
          <span className="flex min-w-0 items-center gap-2">
            {task.important && (
              <Flag
                role="img"
                aria-label={t("todo.important")}
                className={cn("size-3.5 shrink-0 fill-current", done && "text-muted-foreground")}
              />
            )}
            <span className={cn("truncate", done && "text-muted-foreground line-through")}>
              {task.title}
            </span>
            {mark}
          </span>
          <span className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-sm text-muted-foreground empty:hidden">
            {done && task.completed_by_name && (
              <span>{t("todo.doneBy", { name: task.completed_by_name })}</span>
            )}
            {!done && task.due_date && (
              <span
                className={cn(
                  "inline-flex items-center gap-1 tabular-nums",
                  isOverdue(task) && "text-destructive",
                )}
              >
                <CalendarDays className="size-3.5" aria-hidden />
                {isOverdue(task) && <span className="sr-only">{t("todo.groups.overdue")}</span>}
                <span className="inline-block first-letter:uppercase">
                  {when(task.due_date, task.due_time)}
                </span>
              </span>
            )}
            {!done && task.repeat && (
              <span className="inline-flex items-center gap-1">
                <Repeat className="size-3.5" aria-hidden />
                {words(task.repeat)}
              </span>
            )}
            {!done && task.assignee_name && (
              <span className="inline-flex items-center gap-1">
                <User className="size-3.5" aria-hidden />
                {task.assignee_name}
              </span>
            )}
            {subtasks > 0 && (
              <span className="inline-flex items-center gap-1 tabular-nums">
                <ListTree className="size-3.5" aria-hidden />
                {t("todo.subtasksDone", { done: subtasksDone, count: subtasks })}
              </span>
            )}
            {task.comment_count > 0 && (
              <span className="inline-flex items-center gap-1 tabular-nums">
                <MessageCircle className="size-3.5" aria-hidden />
                {t("todo.commentCount", { count: task.comment_count })}
              </span>
            )}
            {task.attachment_count > 0 && (
              <span className="inline-flex items-center gap-1 tabular-nums">
                <Paperclip className="size-3.5" aria-hidden />
                {t("todo.fileCount", { count: task.attachment_count })}
              </span>
            )}
            {place && <span className="truncate">{place}</span>}
          </span>
        </button>
        <ItemMenuButton
          actions={actions}
          label={t("itemMenu.actions", { name: task.title })}
          className="size-(--control-sm) text-muted-foreground"
        />
      </div>
    </ItemMenu>
  );
}

/**
 * The field that adds tasks: reads when they are due (not when `plain`: a visitor's, or a
 * template's), and takes several pasted lines.
 */
export function AddTask({
  label,
  placeholder,
  onAdd,
  plain,
  children,
  autoFocus,
  field,
  onLeave,
}: {
  label: string;
  placeholder: string;
  onAdd: (tasks: NewTodoTask[]) => Promise<unknown>;
  plain?: boolean;
  /** Next to the field (which list). */
  children?: ReactNode;
  autoFocus?: boolean;
  field?: RefObject<HTMLInputElement | null>;
  /** Escape, for a field that comes and goes. */
  onLeave?: () => void;
}) {
  const { t } = useTranslation();
  const when = useWhen();
  const [text, setText] = useState("");
  const [asWritten, setAsWritten] = useState(false);
  const [busy, setBusy] = useState(false);
  const own = useRef<HTMLInputElement>(null);
  const input = field ?? own;
  const readLine = (line: string): NewTodoTask =>
    plain ? { title: line.trim() } : newTask(parseTaskLine(line));
  const read = readLine(text);
  const due = !asWritten && read.due_date;
  const send = async (tasks: NewTodoTask[]) => {
    if (busy || tasks.length === 0) return false;
    setBusy(true);
    try {
      await onAdd(tasks);
      return true;
    } catch (e) {
      toast.error(errorMessage(e, t));
      return false;
    } finally {
      setBusy(false);
      input.current?.focus();
    }
  };
  const submit = async () => {
    const title = text.trim();
    if (!title) return;
    if (await send([asWritten ? { title } : read])) {
      setText("");
      setAsWritten(false);
    }
  };
  return (
    <form
      className="grid gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div className="flex flex-wrap gap-2">
        <Input
          ref={input}
          value={text}
          autoFocus={autoFocus}
          maxLength={300}
          onChange={(e) => {
            setText(e.target.value);
            if (!e.target.value) setAsWritten(false);
          }}
          onPaste={(e) => {
            const lines = taskLines(e.clipboardData.getData("text"));
            if (lines.length < 2 || text.trim()) return;
            e.preventDefault();
            void send(lines.map(readLine)).then(
              (ok) => ok && toast.success(t("todo.added", { count: lines.length })),
            );
          }}
          onKeyDown={(e) => {
            if (e.key !== "Escape" || !onLeave) return;
            e.preventDefault();
            e.stopPropagation();
            onLeave();
          }}
          placeholder={placeholder}
          aria-label={label}
          className={cn(
            "h-12 min-w-0 flex-1 basis-40 rounded-full px-5 text-base",
            children && "max-sm:basis-full",
          )}
          enterKeyHint="done"
        />
        {children}
        <Button
          type="submit"
          className="h-12 shrink-0 sm:px-6"
          disabled={busy || !text.trim()}
          aria-label={label}
        >
          {busy ? <Loader2 className="animate-spin" /> : <Plus />}
          {t("todo.add")}
        </Button>
      </div>
      {due && (
        <p className="flex animate-in items-center gap-2 px-2 text-sm text-muted-foreground fade-in motion-reduce:animate-none">
          <CalendarDays className="size-4" aria-hidden />
          <span aria-live="polite">
            {t("todo.willBeDue", { name: read.title, when: when(due, read.due_time) })}
          </span>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={t("todo.noDate")}
            title={t("todo.noDate")}
            onClick={() => {
              setAsWritten(true);
              input.current?.focus();
            }}
          >
            <X />
          </Button>
        </p>
      )}
    </form>
  );
}

/**
 * A field that saves by itself: once left, or when its window closes. What the member types stays
 * in it until the server has answered, whatever refreshes meanwhile.
 */
export function useDraft(value: string, save: (value: string) => void) {
  const [draft, setDraft] = useState<string | null>(null);
  const sent = useRef<string | null>(null);
  const latest = useRef({ value, draft, save });
  latest.current = { value, draft, save };
  const flush = useRef(() => {
    const now = latest.current;
    if (now.draft === null || now.draft === now.value || now.draft === sent.current) return;
    sent.current = now.draft;
    now.save(now.draft);
  }).current;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new value is the server's answer
  useEffect(() => {
    if (sent.current === null) return;
    sent.current = null;
    setDraft(null);
  }, [value]);
  useEffect(() => flush, [flush]);
  return {
    value: draft ?? value,
    set: setDraft,
    flush,
    /** Back to what is saved. */
    reset: () => {
      sent.current = null;
      setDraft(null);
    },
  };
}
