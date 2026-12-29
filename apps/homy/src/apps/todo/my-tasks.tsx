import {
  groupTodos,
  type MyTodo,
  type NewTodoTask,
  type TodoList,
  type TodoTask,
  useAddTodoTasks,
  useCreateTodoList,
  useDeleteTodoTask,
  useMe,
  useMyTodos,
  useUpdateTodoTask,
} from "@homy/core";
import { Check, Expand, Flag, SquareCheckBig, Trash2 } from "lucide-react";
import { type RefObject, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ItemActions } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { AddTask, TaskRow } from "./parts";

/** What the member has to do, from every list, by when it is due. */
export function MyTasks({
  lists,
  field,
  onTick,
  onOpen,
  onList,
}: {
  lists: TodoList[];
  /** The field that adds a task, for "New task" from anywhere. */
  field: RefObject<HTMLInputElement | null>;
  onTick: (task: TodoTask, openSubtasks: number) => void;
  onOpen: (id: string) => void;
  /** Show the list a task is on. */
  onList: (id: string) => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const mine = useMyTodos();
  const add = useAddTodoTasks();
  const create = useCreateTodoList();
  const update = useUpdateTodoTask();
  const del = useDeleteTodoTask();
  const [picked, setPicked] = useState<string | null>(null);
  const editable = lists.filter((l) => l.can_edit);
  const target = editable.find((l) => l.id === picked) ?? editable[0];
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  // Added here, it is the member's: it would leave the page at once otherwise.
  const onAdd = async (tasks: NewTodoTask[]) => {
    const listId = target?.id ?? (await create.mutateAsync({ name: t("todo.defaultList") })).id;
    await add.mutateAsync({ listId, tasks: tasks.map((x) => ({ ...x, assignee_id: me })) });
  };
  const actionsOf = (task: MyTodo): ItemActions => {
    const editable = lists.find((l) => l.id === task.list_id)?.can_edit;
    return [
      {
        label: t("todo.complete"),
        icon: Check,
        onSelect: () => onTick(task, task.subtasks - task.subtasks_done),
      },
      { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(task.id) },
      {
        label: t("todo.showList", { name: task.list_name }),
        icon: SquareCheckBig,
        onSelect: () => onList(task.list_id),
      },
      editable && {
        label: t("todo.important"),
        icon: Flag,
        checked: task.important,
        onSelect: () => update.mutate({ id: task.id, important: !task.important }, { onError }),
      },
      editable && {
        label: t("todo.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () =>
          void del
            .mutateAsync(task.id)
            .then(() => toast.success(t("todo.removed", { name: task.title })))
            .catch(onError),
      },
    ];
  };

  // A completed task leaves at once, without waiting for the server.
  const groups = groupTodos((mine.data ?? []).filter((x) => !x.completed_at));
  return (
    <>
      <section className="panel p-(--panel-pad)">
        <AddTask
          field={field}
          label={t("todo.addTask")}
          placeholder={t("todo.addPlaceholder")}
          onAdd={onAdd}
        >
          {editable.length > 1 && (
            <Select value={target?.id} onValueChange={setPicked}>
              <SelectTrigger
                aria-label={t("todo.inList")}
                className="h-12! rounded-full px-5 max-sm:min-w-0 max-sm:flex-1 sm:max-w-48"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {editable.map((l) => (
                  <SelectItem key={l.id} value={l.id}>
                    {l.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </AddTask>
      </section>
      {mine.isPending ? (
        <Skeleton className="h-64 rounded-3xl" />
      ) : groups.length === 0 ? (
        <section className="panel grid justify-items-center gap-4 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("todo")}>
            <SquareCheckBig strokeWidth={1.75} />
          </span>
          <p className="max-w-md text-muted-foreground">{t("todo.nothing")}</p>
        </section>
      ) : (
        <section className="panel p-2 sm:p-4" data-arrow-nav="rows">
          {groups.map(({ group, tasks }) => (
            <div key={group} className="pb-1">
              <h2 className="px-4 pt-3 pb-1 text-xs font-medium text-muted-foreground">
                {t(`todo.groups.${group}`)} · {tasks.length}
              </h2>
              <ul>
                {tasks.map((task) => (
                  <li key={task.id}>
                    <TaskRow
                      task={task}
                      subtasks={task.subtasks}
                      subtasksDone={task.subtasks_done}
                      place={[task.list_name, task.parent_title].filter(Boolean).join(" › ")}
                      mark={<SpaceMark still spaceId={task.space_id} />}
                      canTick
                      actions={actionsOf(task)}
                      onTick={() => onTick(task, task.subtasks - task.subtasks_done)}
                      onOpen={() => onOpen(task.id)}
                    />
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </section>
      )}
    </>
  );
}
