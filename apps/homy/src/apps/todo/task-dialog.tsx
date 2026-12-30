import {
  formatDate,
  isoDay,
  type TodoComment,
  type TodoTask,
  type TodoTaskDetail,
  todoTime,
  useAddTodoTasks,
  useCommentTodo,
  useDeleteTodoComment,
  useDeleteTodoTask,
  useMe,
  useTodoTask,
  useUpdateTodoComment,
  useUpdateTodoTask,
} from "@homy/core";
import { ArrowLeft, Expand, Loader2, Pencil, Send, Trash2 } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { MemberItem } from "@/components/person";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label, Legend } from "@/components/ui/label";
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
import { useLeaving } from "@/lib/motion";
import { Files } from "./files";
import { AddTask, TaskRow, Tick, useDraft, useTicking } from "./parts";
import { PriorityField } from "./priority";
import { RepeatField } from "./repeat";
import { TaskReward } from "./reward";

const NOBODY = "nobody";

/** A task, to read and to change: what is changed is saved at once, there is nothing to confirm. */
export function TaskDialog({
  id,
  onOpen,
  onClose,
}: {
  id: string | null;
  /** Go to one of its sub-tasks, or back to its task. */
  onOpen: (id: string) => void;
  onClose: () => void;
}) {
  const { value: shown } = useLeaving(id);
  return (
    <Dialog open={!!id} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        {shown && <Loaded id={shown} onOpen={onOpen} onClose={onClose} />}
      </DialogContent>
    </Dialog>
  );
}

function Loaded({
  id,
  onOpen,
  onClose,
}: {
  id: string;
  onOpen: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const { data, error } = useTodoTask(id);
  // Deleted by someone, or never the member's to see.
  useEffect(() => {
    if (!error) return;
    toast.error(errorMessage(error, t));
    onClose();
  }, [error, onClose, t]);
  if (!data)
    return (
      <>
        <DialogTitle className="sr-only">{t("todo.task")}</DialogTitle>
        <DialogDescription className="sr-only">{t("todo.task")}</DialogDescription>
        <Skeleton className="h-72 rounded-2xl" />
      </>
    );
  return <Detail key={data.task.id} detail={data} onOpen={onOpen} onClose={onClose} />;
}

function Detail({
  detail,
  onOpen,
  onClose,
}: {
  detail: TodoTaskDetail;
  onOpen: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const { task, list, parent, subtasks, people } = detail;
  const locked = !list.can_edit;
  const update = useUpdateTodoTask();
  const add = useAddTodoTasks();
  const del = useDeleteTodoTask();
  const ticking = useTicking();
  const fail = (e: unknown) => toast.error(errorMessage(e, t));
  // Awaited: the window may be closed when the answer comes.
  const change = (patch: Omit<Parameters<typeof update.mutateAsync>[0], "id">, back?: () => void) =>
    void update.mutateAsync({ id: task.id, ...patch }).catch((e: unknown) => {
      fail(e);
      back?.();
    });
  const title = useDraft(task.title, (v) => {
    if (v.trim()) change({ title: v }, () => title.reset());
    else title.reset();
  });
  const description = useDraft(task.description, (v) =>
    change({ description: v }, () => description.reset()),
  );
  const day = useDraft(task.due_date ?? "", (v) =>
    change({ due_date: v || null }, () => day.reset()),
  );
  const time = useDraft(todoTime(task.due_time) ?? "", (v) => {
    // Its day was taken away in the same go, and the time with it.
    if (day.value) change({ due_time: v ? `${v}:00` : null }, () => time.reset());
  });
  const remove = (what: TodoTask, then?: () => void) =>
    void del
      .mutateAsync(what.id)
      .then(() => {
        then?.();
        toast.success(t("todo.removed", { name: what.title }));
      })
      .catch(fail);
  const openSubtasks = subtasks.filter((s) => !s.completed_at).length;

  return (
    <>
      <DialogHeader className="pr-8">
        {parent ? (
          <Button
            variant="ghost"
            size="sm"
            className="-ml-3 max-w-full justify-self-start self-start"
            onClick={() => onOpen(parent.id)}
          >
            <ArrowLeft />
            <span className="truncate">{t("todo.partOf", { name: parent.title })}</span>
          </Button>
        ) : (
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <span className="truncate">{list.name}</span>
            <SpaceMark name spaceId={list.space_id} />
          </p>
        )}
        <DialogTitle className="sr-only">{task.title}</DialogTitle>
        <DialogDescription className="sr-only">
          {locked ? t("todo.readOnly") : t("todo.savedByItself")}
        </DialogDescription>
        <div className="flex items-center gap-1">
          {!list.template && (
            <Tick
              task={task}
              disabled={!detail.can_complete}
              onTick={() => ticking.tick(task, openSubtasks)}
            />
          )}
          <Input
            value={title.value}
            onChange={(e) => title.set(e.target.value)}
            onBlur={title.flush}
            onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            readOnly={locked}
            maxLength={300}
            aria-label={t("todo.name")}
            className="h-12 rounded-xl text-base font-medium"
          />
        </div>
      </DialogHeader>
      <DialogBody>
        {locked && !list.template && (
          <p className="text-sm text-muted-foreground">{t("todo.readOnly")}</p>
        )}
        {!list.template && (
          <div className="grid gap-4">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-who`}>{t("todo.assignee")}</Label>
              <Select
                value={task.assignee_id ?? NOBODY}
                disabled={locked}
                onValueChange={(v) => change({ assignee_id: v === NOBODY ? null : v })}
              >
                <SelectTrigger id={`${ids}-who`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={NOBODY}>{t("todo.nobody")}</SelectItem>
                  {people.map((p) => (
                    <MemberItem key={p.user_id} userId={p.user_id} name={p.name} />
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="grid min-w-0 gap-2">
                <Label htmlFor={`${ids}-day`}>{t("todo.dueDate")}</Label>
                <Input
                  id={`${ids}-day`}
                  type="date"
                  max="9999-12-31"
                  value={day.value}
                  onChange={(e) => day.set(e.target.value)}
                  onBlur={day.flush}
                  readOnly={locked}
                  className="h-11 rounded-xl"
                />
              </div>
              <div className="grid min-w-0 gap-2">
                <Label htmlFor={`${ids}-time`}>{t("todo.dueTime")}</Label>
                <Input
                  id={`${ids}-time`}
                  type="time"
                  value={day.value ? time.value : ""}
                  onChange={(e) => time.set(e.target.value)}
                  onBlur={time.flush}
                  readOnly={locked}
                  disabled={!day.value}
                  className="h-11 rounded-xl"
                />
              </div>
            </div>
            {!parent && (!locked || task.repeat) && (
              <RepeatField
                value={task.repeat ?? null}
                locked={locked}
                onChange={(repeat, back) =>
                  // It repeats from a day: today, when it has none.
                  change({ repeat, ...(repeat && !day.value && { due_date: isoDay() }) }, back)
                }
              />
            )}
          </div>
        )}
        <PriorityField
          value={task.priority ?? null}
          locked={locked}
          onChange={(priority) => change({ priority })}
        />
        {!parent && (
          <TaskReward
            task={task}
            locked={locked}
            onChange={(reward, back) => change({ reward }, back)}
          />
        )}
        {(!locked || task.description) && (
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-text`}>{t("todo.description")}</Label>
            <Textarea
              id={`${ids}-text`}
              value={description.value}
              onChange={(e) => description.set(e.target.value)}
              onBlur={description.flush}
              readOnly={locked}
              maxLength={20_000}
              rows={3}
              className="rounded-xl"
            />
          </div>
        )}
        {!parent && (subtasks.length > 0 || !locked) && (
          <fieldset className="grid min-w-0 gap-2">
            <Legend>
              {t("todo.subtasks")}
              {subtasks.length > 0 && ` · ${subtasks.length - openSubtasks}/${subtasks.length}`}
            </Legend>
            {subtasks.length > 0 && (
              <ul data-arrow-nav="rows" className="-mx-2">
                {subtasks.map((s) => {
                  const actions: ItemActions = [
                    { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(s.id) },
                    !locked && {
                      label: t("todo.delete"),
                      icon: Trash2,
                      destructive: true,
                      separated: true,
                      onSelect: () => remove(s),
                    },
                  ];
                  return (
                    <li key={s.id}>
                      <TaskRow
                        task={s}
                        canTick={detail.can_complete}
                        plain={list.template}
                        actions={actions}
                        onTick={() => ticking.tick(s, 0)}
                        onOpen={() => onOpen(s.id)}
                      />
                    </li>
                  );
                })}
              </ul>
            )}
            {!locked && (
              <AddTask
                label={t("todo.addSubtask")}
                placeholder={t("todo.addSubtask")}
                plain={list.template}
                onAdd={(tasks) =>
                  add.mutateAsync({
                    listId: task.list_id,
                    tasks: tasks.map((x) => ({ ...x, parent_id: task.id })),
                  })
                }
              />
            )}
          </fieldset>
        )}
        {!list.template && <Files detail={detail} />}
        {!parent && !list.template && <Comments detail={detail} />}
      </DialogBody>
      <DialogActions>
        {!locked && (
          <Button
            variant="destructive-ghost"
            className="mr-auto"
            disabled={del.isPending}
            onClick={() => remove(task, () => (parent ? onOpen(parent.id) : onClose()))}
          >
            <Trash2 />
            {t("todo.delete")}
          </Button>
        )}
        <Button onClick={onClose}>{t("todo.close")}</Button>
      </DialogActions>
      {ticking.dialog}
    </>
  );
}

function Comments({ detail }: { detail: TodoTaskDetail }) {
  const { t } = useTranslation();
  const comment = useCommentTodo();
  const [text, setText] = useState("");
  const send = () => {
    if (!text.trim() || comment.isPending) return;
    comment.mutate(
      { taskId: detail.task.id, body: text },
      { onSuccess: () => setText(""), onError: (e) => toast.error(errorMessage(e, t)) },
    );
  };
  return (
    <fieldset className="grid min-w-0 gap-3">
      <Legend>{t("todo.comments")}</Legend>
      {detail.comments.length > 0 && (
        <ul className="grid gap-3">
          {detail.comments.map((c) => (
            <li key={c.id}>
              <Comment comment={c} canDelete={c.mine || detail.list.can_edit} />
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          send();
        }}
      >
        <Textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Enter" || !(e.metaKey || e.ctrlKey)) return;
            e.preventDefault();
            send();
          }}
          rows={1}
          maxLength={5000}
          placeholder={t("todo.writeComment")}
          aria-label={t("todo.writeComment")}
          className="min-h-11 rounded-xl"
        />
        <Button
          type="submit"
          size="icon"
          className="shrink-0"
          aria-label={t("todo.send")}
          disabled={!text.trim() || comment.isPending}
        >
          {comment.isPending ? <Loader2 className="animate-spin" /> : <Send />}
        </Button>
      </form>
    </fieldset>
  );
}

function Comment({ comment: c, canDelete }: { comment: TodoComment; canDelete: boolean }) {
  const { t, i18n } = useTranslation();
  const me = useMe().data?.user.id;
  const update = useUpdateTodoComment();
  const del = useDeleteTodoComment();
  const [editing, setEditing] = useState<string | null>(null);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const author = c.author_id === me ? t("todo.you") : (c.author_name ?? t("todo.formerMember"));
  const actions: ItemActions = [
    c.mine && { label: t("itemMenu.edit"), icon: Pencil, onSelect: () => setEditing(c.body) },
    canDelete && {
      label: t("todo.deleteComment"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () => void del.mutateAsync(c.id).catch(onError),
    },
  ];
  const save = () => {
    if (!editing?.trim()) return;
    update.mutate({ id: c.id, body: editing }, { onSuccess: () => setEditing(null), onError });
  };
  if (editing !== null)
    return (
      <form
        className="grid gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <Textarea
          autoFocus
          value={editing}
          maxLength={5000}
          onChange={(e) => setEditing(e.target.value)}
          onKeyDown={(e) => {
            // Only this field, not the window.
            if (e.key !== "Escape") return;
            e.preventDefault();
            e.stopPropagation();
            setEditing(null);
          }}
          aria-label={t("todo.editComment")}
          className="rounded-xl"
        />
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={() => setEditing(null)}>
            {t("todo.cancel")}
          </Button>
          <Button type="submit" size="sm" disabled={!editing.trim() || update.isPending}>
            {t("todo.save")}
          </Button>
        </div>
      </form>
    );
  return (
    <ItemMenu actions={actions}>
      <div className="flex items-start gap-2 rounded-2xl bg-secondary py-2 pr-2 pl-4">
        <div className="min-w-0 flex-1 py-1">
          <p className="text-xs text-muted-foreground">
            {author} ·{" "}
            {formatDate(c.created_at, i18n.language, {
              day: "numeric",
              month: "short",
              hour: "2-digit",
              minute: "2-digit",
            })}
            {c.edited_at && ` · ${t("todo.edited")}`}
          </p>
          <p className="break-words whitespace-pre-wrap">{c.body}</p>
        </div>
        {(c.mine || canDelete) && (
          <ItemMenuButton
            actions={actions}
            label={t("todo.commentActions", { name: author })}
            className="size-(--control-sm) text-muted-foreground"
          />
        )}
      </div>
    </ItemMenu>
  );
}
