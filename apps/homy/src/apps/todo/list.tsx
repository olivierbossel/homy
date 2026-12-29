import {
  stepBefore,
  type TodoListDetail,
  type TodoSection,
  type TodoTask,
  tasksIn,
  useAddTodoTasks,
  useCanEditIn,
  useDeleteTodoSection,
  useDeleteTodoTask,
  useMe,
  useMoveTodoSection,
  useMoveTodoTask,
  useTodoLists,
  useUpdateTodoTask,
} from "@homy/core";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronDown,
  CopyPlus,
  Expand,
  Flag,
  FolderInput,
  Pencil,
  Plus,
  Rows3,
  SquareCheckBig,
  Trash2,
  Undo2,
} from "lucide-react";
import { type DragEvent, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { AddTask, TaskRow } from "./parts";

/** What a dragged task carries, so that nothing else takes it. */
const TASK_DRAG = "application/x-homy-todo";

/** Where a dragged task would go: in front of a task, or last (`null`). */
interface Place {
  section: string | null;
  before: string | null;
}

/** A list: its tasks by section, and those that are done. */
export function ListView({
  detail,
  listActions,
  onTick,
  onOpen,
  onSection,
  onStart,
}: {
  detail: TodoListDetail;
  listActions: ItemActions;
  onTick: (task: TodoTask, openSubtasks: number) => void;
  onOpen: (id: string) => void;
  /** Name a section: a new one, or this one. */
  onSection: (section: TodoSection | null) => void;
  /** Start a list from this one, a template. */
  onStart: () => void;
}) {
  const { t } = useTranslation();
  const { list, sections, tasks } = detail;
  const me = useMe().data?.user.id;
  const lists = useTodoLists().data ?? [];
  const canEditIn = useCanEditIn();
  const add = useAddTodoTasks();
  const move = useMoveTodoTask();
  const update = useUpdateTodoTask();
  const del = useDeleteTodoTask();
  const moveSection = useMoveTodoSection();
  const deleteSection = useDeleteTodoSection();
  const [adding, setAdding] = useState<string | null>(null);
  const [showDone, setShowDone] = useState(false);
  const [dragged, setDragged] = useState<string | null>(null);
  const [over, setOver] = useState<Place | null>(null);
  const doneId = useId();
  const editable = list.can_edit;
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  const subtasksOf = (task: TodoTask) => tasks.filter((s) => s.parent_id === task.id);
  const done = tasks.filter((x) => !x.parent_id && x.completed_at);
  const open = tasks.filter((x) => !x.parent_id && !x.completed_at);
  const groups: (TodoSection | null)[] = [null, ...sections];

  const actionsOf = (task: TodoTask, order: TodoTask[]): ItemActions => {
    const openSubtasks = subtasksOf(task).filter((s) => !s.completed_at).length;
    const mayTick = editable || (!!me && task.assignee_id === me);
    const section = task.section_id ?? null;
    const step = (by: -1 | 1) => {
      const before = stepBefore(order, task.id, by);
      return {
        disabled: before === undefined,
        onSelect: () =>
          before !== undefined && move.mutate({ id: task.id, section, before }, { onError }),
      };
    };
    const others = list.template
      ? []
      : lists.filter((l) => l.id !== list.id && canEditIn(l.space_id));
    const movable = editable && !task.completed_at;
    return [
      mayTick &&
        !list.template && {
          label: task.completed_at ? t("todo.reopen") : t("todo.complete"),
          icon: task.completed_at ? Undo2 : Check,
          onSelect: () => onTick(task, openSubtasks),
        },
      { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(task.id) },
      editable && {
        label: t("todo.important"),
        icon: Flag,
        checked: task.important,
        onSelect: () => update.mutate({ id: task.id, important: !task.important }, { onError }),
      },
      movable && { label: t("todo.moveUp"), icon: ArrowUp, separated: true, ...step(-1) },
      movable && { label: t("todo.moveDown"), icon: ArrowDown, ...step(1) },
      movable &&
        sections.length > 0 && {
          label: t("todo.toSection"),
          icon: Rows3,
          items: groups.map((s) => ({
            id: s?.id ?? "none",
            label: s?.name ?? t("todo.noSection"),
            disabled: (s?.id ?? null) === section,
            onSelect: () =>
              move.mutate({ id: task.id, section: s?.id ?? null, before: null }, { onError }),
          })),
        },
      movable &&
        others.length > 0 && {
          label: t("todo.toList"),
          icon: FolderInput,
          items: others.map((l) => ({
            id: l.id,
            label: l.name,
            onSelect: () =>
              void move
                .mutateAsync({ id: task.id, listId: l.id, section: null, before: null })
                .then(() => toast.success(t("todo.movedTo", { name: task.title, list: l.name })))
                .catch(onError),
          })),
        },
      editable && {
        label: t("todo.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        // Awaited: the row unmounts once the list refetches, dropping `mutate` callbacks.
        onSelect: () =>
          void del
            .mutateAsync(task.id)
            .then(() => toast.success(t("todo.removed", { name: task.title })))
            .catch(onError),
      },
    ];
  };

  const row = (task: TodoTask, order: TodoTask[]) => {
    const parts = subtasksOf(task);
    const partsDone = parts.filter((s) => s.completed_at).length;
    return (
      <TaskRow
        task={task}
        subtasks={parts.length}
        subtasksDone={partsDone}
        canTick={editable || (!!me && task.assignee_id === me)}
        plain={list.template}
        actions={actionsOf(task, order)}
        onTick={() => onTick(task, parts.length - partsDone)}
        onOpen={() => onOpen(task.id)}
      />
    );
  };

  const dragOver = (e: DragEvent, place: Place) => {
    if (!dragged || !e.dataTransfer.types.includes(TASK_DRAG)) return;
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer.dropEffect = "move";
    if (over?.section !== place.section || over.before !== place.before) setOver(place);
  };
  const drop = (e: DragEvent) => {
    if (!dragged || !over) return;
    e.preventDefault();
    // Dropped where it already is, there is nothing to do.
    const order = tasksIn(tasks, { section: over.section });
    const at = order.findIndex((x) => x.id === dragged);
    const same = at >= 0 && (order[at + 1]?.id ?? null) === over.before;
    if (over.before !== dragged && !same)
      move.mutate({ id: dragged, section: over.section, before: over.before }, { onError });
    setDragged(null);
    setOver(null);
  };

  const sectionActions = (s: TodoSection): ItemActions => {
    const step = (by: -1 | 1) => {
      const before = stepBefore(sections, s.id, by);
      return {
        disabled: before === undefined,
        onSelect: () =>
          before !== undefined && moveSection.mutate({ id: s.id, before }, { onError }),
      };
    };
    return [
      { label: t("todo.addTask"), icon: Plus, onSelect: () => setAdding(s.id) },
      { label: t("todo.renameSection"), icon: Pencil, onSelect: () => onSection(s) },
      { label: t("todo.moveUp"), icon: ArrowUp, ...step(-1) },
      { label: t("todo.moveDown"), icon: ArrowDown, ...step(1) },
      {
        label: t("todo.deleteSection"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () =>
          void deleteSection
            .mutateAsync(s.id)
            .then(() => toast.success(t("todo.sectionDeleted", { name: s.name })))
            .catch(onError),
      },
    ];
  };

  return (
    <>
      <section className="panel grid grid-cols-[minmax(0,1fr)] gap-4 p-(--panel-pad)">
        <div className="flex items-center gap-3">
          <span className="tile size-10 [&_svg]:size-4" style={tileStyle("todo")}>
            <SquareCheckBig strokeWidth={1.75} />
          </span>
          <h2 className="min-w-0 max-sm:flex-1 max-sm:break-words sm:max-w-[60%] sm:shrink-0 sm:truncate text-lg font-medium">
            {list.name}
          </h2>
          <SpaceMark
            name
            spaceId={list.space_id}
            item={{ kind: "todo_list", id: list.id, name: list.name }}
          />
          <span className="flex-1 max-sm:hidden" />
          <ItemMenuButton
            actions={listActions}
            label={t("itemMenu.actions", { name: list.name })}
            className="size-(--control-sm)"
          />
        </div>
        {editable ? (
          <AddTask
            key={list.id}
            label={t("todo.addTask")}
            placeholder={t(list.template ? "todo.addTask" : "todo.addPlaceholder")}
            plain={list.template}
            onAdd={(added) => add.mutateAsync({ listId: list.id, tasks: added })}
          />
        ) : (
          !list.template && <p className="text-sm text-muted-foreground">{t("todo.readOnly")}</p>
        )}
        {list.template && (
          <div className="flex flex-wrap items-center gap-3">
            <p className="min-w-0 flex-1 basis-60 text-sm text-muted-foreground">
              {t("todo.templateNote")}
            </p>
            <Button variant="outline" onClick={onStart}>
              <CopyPlus />
              {t("todo.useTemplate")}
            </Button>
          </div>
        )}
      </section>

      <section className="panel p-2 sm:p-4" data-arrow-nav="rows">
        {open.length === 0 && sections.length === 0 && (
          <p className="px-4 py-6 text-sm text-muted-foreground">
            {done.length > 0 ? t("todo.allDone") : t("todo.empty")}
          </p>
        )}
        {groups.map((s) => {
          const section = s?.id ?? null;
          const order = tasksIn(tasks, { section });
          if (!s && order.length === 0 && !dragged) return null;
          return (
            // biome-ignore lint/a11y/noStaticElementInteractions: the menu moves tasks without a mouse
            <div
              key={section ?? "none"}
              className="pb-1"
              onDragOver={(e) => dragOver(e, { section, before: null })}
              onDrop={drop}
            >
              {s && (
                <ItemMenu actions={editable ? sectionActions(s) : []}>
                  <div className="flex items-center gap-2 pt-3 pr-2 pl-4">
                    <h3 className="min-w-0 flex-1 truncate text-sm font-medium">{s.name}</h3>
                    {editable && (
                      <>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          className="text-muted-foreground"
                          aria-label={t("todo.addTo", { name: s.name })}
                          onClick={() => setAdding(adding === s.id ? null : s.id)}
                        >
                          <Plus />
                        </Button>
                        <ItemMenuButton
                          actions={sectionActions(s)}
                          label={t("itemMenu.actions", { name: s.name })}
                          className="size-(--control-sm) text-muted-foreground"
                        />
                      </>
                    )}
                  </div>
                </ItemMenu>
              )}
              <ul>
                {order.map((task, i) => (
                  <li
                    key={task.id}
                    draggable={editable}
                    onDragStart={(e) => {
                      e.dataTransfer.setData(TASK_DRAG, task.id);
                      e.dataTransfer.effectAllowed = "move";
                      setDragged(task.id);
                    }}
                    onDragEnd={() => {
                      setDragged(null);
                      setOver(null);
                    }}
                    onDragOver={(e) => {
                      const box = e.currentTarget.getBoundingClientRect();
                      const upper = e.clientY < box.top + box.height / 2;
                      const before = upper ? task.id : (order[i + 1]?.id ?? null);
                      dragOver(e, { section, before });
                    }}
                    className={cn(
                      "relative transition-opacity",
                      dragged === task.id && "opacity-40",
                    )}
                  >
                    {over?.section === section && over.before === task.id && <DropLine />}
                    {row(task, order)}
                  </li>
                ))}
              </ul>
              {order.length === 0 && s && adding !== s.id && (
                <p className="px-4 py-2 text-sm text-muted-foreground">{t("todo.emptySection")}</p>
              )}
              <div className="relative h-1">
                {dragged && over?.section === section && over.before === null && <DropLine />}
              </div>
              {s && adding === s.id && (
                <div className="animate-in px-2 py-2 fade-in slide-in-from-top-2 motion-reduce:animate-none">
                  <AddTask
                    autoFocus
                    label={t("todo.addTo", { name: s.name })}
                    placeholder={t("todo.addTo", { name: s.name })}
                    plain={list.template}
                    onAdd={(added) =>
                      add.mutateAsync({
                        listId: list.id,
                        tasks: added.map((x) => ({ ...x, section_id: s.id })),
                      })
                    }
                    onLeave={() => setAdding(null)}
                  />
                </div>
              )}
            </div>
          );
        })}
        {editable && (
          <Button
            variant="ghost"
            className="mt-1 text-muted-foreground"
            onClick={() => onSection(null)}
          >
            <Plus />
            {t("todo.newSection")}
          </Button>
        )}
      </section>

      {done.length > 0 && (
        <section className="panel p-2 sm:p-4">
          <Button
            variant="ghost"
            className="w-full justify-between px-4 text-muted-foreground"
            aria-expanded={showDone}
            aria-controls={doneId}
            onClick={() => setShowDone(!showDone)}
          >
            {t("todo.done", { count: done.length })}
            <ChevronDown className={cn("transition-transform", showDone && "rotate-180")} />
          </Button>
          <ul id={doneId} hidden={!showDone} data-arrow-nav="rows">
            {showDone && done.map((task) => <li key={task.id}>{row(task, done)}</li>)}
          </ul>
        </section>
      )}
    </>
  );
}

/** Where a dragged task would land. */
const DropLine = () => (
  <span
    aria-hidden
    className="pointer-events-none absolute inset-x-3 top-0 z-10 h-0.5 -translate-y-1/2 rounded-full bg-primary"
  />
);
