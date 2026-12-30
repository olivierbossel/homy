import { type Schemas, unwrap } from "@homy/api-client";
import {
  keepPreviousData,
  type QueryClient,
  type QueryKey,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { daysUntil, isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { parseTaskLine, type QuickTask } from "../quick-add";
import { calendarKeys } from "./calendar";
import { useAppEnabled } from "./index";
import { rewardKeys } from "./rewards";

export type TodoList = Schemas["TodoList"];
export type TodoListDetail = Schemas["TodoListDetail"];
export type TodoSection = Schemas["TodoSection"];
export type TodoTask = Schemas["TodoTask"];
export type TodoTaskDetail = Schemas["TodoTaskDetail"];
export type TodoPerson = Schemas["TodoPerson"];
export type TodoComment = Schemas["TodoComment"];
export type MyTodo = Schemas["MyTodo"];
export type NewTodoTask = Schemas["NewTodoTask"];
export type TodoRepeat = Schemas["TodoRepeat"];
export type TodoAttachment = Schemas["TodoAttachment"];

/** How often a task can come back. */
export const TODO_UNITS = ["day", "week", "month", "year"] as const;

export const todoKeys = {
  all: (hid: string | null) => ["todo", hid] as const,
  mine: (hid: string | null) => ["todo", hid, "mine"] as const,
  list: (hid: string | null, id: string | null) => ["todo", hid, "list", id] as const,
  task: (hid: string | null, id: string | null) => ["todo", hid, "task", id] as const,
};

// ---------------------------------------------------------------- when

export const TODO_GROUPS = ["overdue", "today", "week", "later", "someday"] as const;
export type TodoGroup = (typeof TODO_GROUPS)[number];

/** `HH:MM` of a time from the server. */
export const todoTime = (time: string | null | undefined) => time?.slice(0, 5) || null;

/** Late: its day is past, or it is today and its time is. */
export function isOverdue(
  t: Pick<TodoTask, "due_date" | "due_time" | "completed_at">,
  now = new Date(),
): boolean {
  if (!t.due_date || t.completed_at) return false;
  const days = daysUntil(t.due_date, now);
  if (days !== 0) return days < 0;
  const p = (n: number) => String(n).padStart(2, "0");
  const time = todoTime(t.due_time);
  return !!time && time < `${p(now.getHours())}:${p(now.getMinutes())}`;
}

/** Where a task goes in My tasks. The week ends on Sunday; on Sunday "this week" is tomorrow. */
export function todoGroup(
  t: Pick<TodoTask, "due_date" | "due_time" | "completed_at">,
  now = new Date(),
): TodoGroup {
  if (!t.due_date) return "someday";
  if (isOverdue(t, now)) return "overdue";
  const days = daysUntil(t.due_date, now);
  if (days === 0) return "today";
  const toSunday = (7 - now.getDay()) % 7;
  return days <= Math.max(toSunday, 1) ? "week" : "later";
}

/** The priorities, as a member picks them. */
export const TODO_PRIORITIES = ["low", "medium", "high"] as const;
export type TodoPriority = (typeof TODO_PRIORITIES)[number];

/** Where a priority comes: the high ones first, those without one last. */
const rank = (t: Pick<TodoTask, "priority">) =>
  t.priority ? TODO_PRIORITIES.indexOf(t.priority) + 1 : 0;

/** The groups that have tasks, in order: the highest priority first, then the first due. */
export function groupTodos<T extends TodoTask>(
  tasks: readonly T[],
  now = new Date(),
): { group: TodoGroup; tasks: T[] }[] {
  const when = (t: T) => `${t.due_date ?? "9999"} ${t.due_time ?? "99"}`;
  return TODO_GROUPS.map((group) => ({
    group,
    tasks: tasks
      .filter((t) => todoGroup(t, now) === group)
      .sort((a, b) => rank(b) - rank(a) || when(a).localeCompare(when(b))),
  })).filter((g) => g.tasks.length > 0);
}

/** How many of the member's tasks are due today or late. */
export const dueCount = (tasks: readonly TodoTask[], now = new Date()) =>
  tasks.filter((t) => t.due_date && daysUntil(t.due_date, now) <= 0).length;

// ---------------------------------------------------------------- adding

/** The tasks in pasted text: one for each line, without its bullet or box. */
export const taskLines = (text: string): string[] =>
  text
    .split(/\r?\n/)
    .map((l) => l.replace(/^\s*(?:[-*•–]\s+)?(?:\[[ xX]?\]\s*)?/, "").trim())
    .filter(Boolean);

/** A line as the server takes it. */
export function newTask(q: QuickTask): Pick<NewTodoTask, "title" | "due_date" | "due_time"> {
  const p = (n: number) => String(n).padStart(2, "0");
  return {
    title: q.title,
    due_date: q.due && isoDay(q.due),
    due_time: q.due && q.timed ? `${p(q.due.getHours())}:${p(q.due.getMinutes())}:00` : null,
  };
}

export const readTask = (line: string, now = new Date()) => newTask(parseTaskLine(line, now));

// ---------------------------------------------------------------- order

/** What a list shows: the tasks of a section (or of a task), in order, open or done. */
export const tasksIn = (
  tasks: readonly TodoTask[],
  place: { section?: string | null; parent?: string },
  done = false,
): TodoTask[] =>
  tasks.filter(
    (t) =>
      !!t.completed_at === done &&
      (place.parent
        ? t.parent_id === place.parent
        : !t.parent_id && (t.section_id ?? null) === (place.section ?? null)),
  );

/**
 * What a step up or down puts it in front of: an id, `null` for last, or `undefined` when it
 * can't go further.
 */
export function stepBefore(
  order: readonly { id: string }[],
  id: string,
  by: -1 | 1,
): string | null | undefined {
  const at = order.findIndex((x) => x.id === id);
  if (at < 0 || at + by < 0 || at + by >= order.length) return undefined;
  return order[by < 0 ? at - 1 : at + 2]?.id ?? null;
}

// ---------------------------------------------------------------- reading

/** The lists of the selected spaces. */
export function useTodoLists(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("todo");
  return useQuery({
    queryKey: [...todoKeys.all(hid), "lists"],
    enabled: on && enabled,
    queryFn: async () => unwrap(await api.GET("/api/todo/lists")),
  });
}

/** A list and all that is on it; `live` refreshes it every few seconds, so members see each other. */
export function useTodoList(id: string | null, live = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: todoKeys.list(hid, id),
    enabled: !!id,
    refetchInterval: live ? 5000 : false,
    queryFn: async () =>
      unwrap(await api.GET("/api/todo/lists/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

/** The templates of every space the member sees. */
export function useTodoTemplates(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("todo");
  return useQuery({
    queryKey: [...todoKeys.all(hid), "templates"],
    enabled: on && enabled,
    queryFn: async () => unwrap(await api.GET("/api/todo/templates")),
  });
}

/** A file of a task. */
export function useTodoFile(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["todo-file", hid, id],
    enabled: !!id,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/todo/files/{id}", {
          params: { path: { id: id ?? "" } },
          parseAs: "blob",
        }),
      ) as unknown as Blob,
  });
}

/** Whether the member's linked chats hear of their tasks. */
export function useTodoMessages(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...todoKeys.all(hid), "messages"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/todo/messages")),
  });
}

/** The member's open tasks, from every list. */
export function useMyTodos(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("todo");
  return useQuery({
    queryKey: todoKeys.mine(hid),
    enabled: on && enabled,
    queryFn: async () => unwrap(await api.GET("/api/todo/mine")),
  });
}

export function useTodoTask(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: todoKeys.task(hid, id),
    enabled: !!id,
    refetchInterval: 5000,
    // Going to a sub-task and back keeps the window in place.
    placeholderData: keepPreviousData,
    queryFn: async () =>
      unwrap(await api.GET("/api/todo/tasks/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

// ---------------------------------------------------------------- changing

function useTodoMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSettled: () => refresh(qc, hid),
  });
}

/** The calendar and the rewards show tasks too. */
function refresh(qc: QueryClient, hid: string | null) {
  void qc.invalidateQueries({ queryKey: calendarKeys.all(hid) });
  void qc.invalidateQueries({ queryKey: rewardKeys.all(hid) });
  return qc.invalidateQueries({ queryKey: todoKeys.all(hid) });
}

const of = (id: string) => ({ params: { path: { id } } });

export const useCreateTodoList = () =>
  useTodoMutation(async (api, body: Schemas["NewTodoList"]) =>
    unwrap(await api.POST("/api/todo/lists", { body })),
  );

/** Start a list from a template, or save a list as one. */
export const useCopyTodoList = () =>
  useTodoMutation(async (api, { id, ...body }: Schemas["CopyTodoList"] & { id: string }) =>
    unwrap(await api.POST("/api/todo/lists/{id}/copy", { ...of(id), body })),
  );

export const useAttachTodoFile = () =>
  useTodoMutation(async (api, { taskId, file }: { taskId: string; file: File }) => {
    const form = new FormData();
    form.append("file", file, file.name);
    return unwrap(
      await api.POST("/api/todo/tasks/{id}/files", {
        ...of(taskId),
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });

export const useDeleteTodoFile = () =>
  useTodoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/todo/files/{id}", of(id))),
  );

export const useSetTodoMessages = () =>
  useTodoMutation(async (api, on: boolean) =>
    unwrap(await api.PUT("/api/todo/messages", { body: { on } })),
  );

export const useUpdateTodoList = () =>
  useTodoMutation(async (api, { id, ...body }: Schemas["UpdateTodoList"] & { id: string }) =>
    unwrap(await api.PATCH("/api/todo/lists/{id}", { ...of(id), body })),
  );

export const useDeleteTodoList = () =>
  useTodoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/todo/lists/{id}", of(id))),
  );

export const useAddTodoSection = () =>
  useTodoMutation(async (api, { listId, name }: { listId: string; name: string }) =>
    unwrap(await api.POST("/api/todo/lists/{id}/sections", { ...of(listId), body: { name } })),
  );

export const useRenameTodoSection = () =>
  useTodoMutation(async (api, { id, name }: { id: string; name: string }) =>
    unwrap(await api.PATCH("/api/todo/sections/{id}", { ...of(id), body: { name } })),
  );

export const useMoveTodoSection = () =>
  useTodoMutation(async (api, { id, before }: { id: string; before: string | null }) =>
    unwrap(await api.POST("/api/todo/sections/{id}/move", { ...of(id), body: { before } })),
  );

export const useDeleteTodoSection = () =>
  useTodoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/todo/sections/{id}", of(id))),
  );

export const useAddTodoTasks = () =>
  useTodoMutation(async (api, { listId, tasks }: { listId: string; tasks: NewTodoTask[] }) =>
    unwrap(await api.POST("/api/todo/lists/{id}/tasks", { ...of(listId), body: { tasks } })),
  );

export const useDeleteTodoTask = () =>
  useTodoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/todo/tasks/{id}", of(id))),
  );

export const useCommentTodo = () =>
  useTodoMutation(async (api, { taskId, body }: { taskId: string; body: string }) =>
    unwrap(await api.POST("/api/todo/tasks/{id}/comments", { ...of(taskId), body: { body } })),
  );

export const useUpdateTodoComment = () =>
  useTodoMutation(async (api, { id, body }: { id: string; body: string }) =>
    unwrap(await api.PATCH("/api/todo/comments/{id}", { ...of(id), body: { body } })),
  );

export const useDeleteTodoComment = () =>
  useTodoMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/todo/comments/{id}", of(id))),
  );

/** Change tasks at once wherever they show, and put them back when the server refuses. */
function useTaskPatch<T extends { id: string }, R>(
  fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>,
  change: (tasks: TodoTask[], arg: T) => TodoTask[],
) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const mutationKey = ["todo-tasks", hid];
  return useMutation({
    mutationKey,
    // One after the other: completing a task must not overtake the change just before it.
    scope: { id: "todo-tasks" },
    mutationFn: (arg: T) => fn(api, arg),
    onMutate: async (arg: T) => {
      const all = todoKeys.all(hid);
      await qc.cancelQueries({ queryKey: all });
      const before: [QueryKey, unknown][] = [
        ...qc.getQueriesData({ queryKey: [...all, "list"] }),
        ...qc.getQueriesData({ queryKey: [...all, "task"] }),
        ...qc.getQueriesData({ queryKey: todoKeys.mine(hid) }),
      ];
      qc.setQueriesData<TodoListDetail>(
        { queryKey: [...all, "list"] },
        (d) => d && { ...d, tasks: change(d.tasks, arg) },
      );
      qc.setQueriesData<TodoTaskDetail>(
        { queryKey: [...all, "task"] },
        (d) =>
          d && {
            ...d,
            task: change([d.task], arg)[0] ?? d.task,
            subtasks: change(d.subtasks, arg),
          },
      );
      qc.setQueryData<MyTodo[]>(todoKeys.mine(hid), (d) => d && (change(d, arg) as MyTodo[]));
      return before;
    },
    onError: (_e, _arg, before) => {
      for (const [key, data] of before ?? []) qc.setQueryData(key, data);
    },
    // Only after the last one: what the server says before that lacks those still waiting.
    onSettled: () => {
      if (qc.isMutating({ mutationKey }) === 1) return refresh(qc, hid);
    },
  });
}

type TaskPatch = Schemas["UpdateTodoTask"] & { id: string };

/** Change what a task says: only what is given; `null` empties the person, the day, the time and the repeat. */
export const useUpdateTodoTask = () =>
  useTaskPatch(
    async (api, { id, ...body }: TaskPatch) =>
      unwrap(await api.PATCH("/api/todo/tasks/{id}", { ...of(id), body })),
    (tasks, { id, ...patch }) =>
      tasks.map((t) =>
        t.id === id
          ? ({
              ...t,
              ...Object.fromEntries(Object.entries(patch).filter(([, v]) => v !== undefined)),
              ...(patch.due_date === null && { due_time: null, repeat: null }),
            } as TodoTask)
          : t,
      ),
  );

/** Complete a task with its open sub-tasks, or undo it with those completed with it. */
export const useCompleteTodo = () =>
  useTaskPatch(
    async (api, { id, done }: { id: string; done: boolean }) =>
      unwrap(await api.PUT("/api/todo/tasks/{id}/done", { ...of(id), body: { done } })),
    (tasks, { id, done }) => {
      const now = new Date().toISOString();
      const was = tasks.find((t) => t.id === id)?.completed_at;
      return tasks.map((t) => {
        if (done && (t.id === id || t.parent_id === id) && !t.completed_at)
          return { ...t, completed_at: now };
        if (!done && (t.id === id || (t.parent_id === id && !!was && t.completed_at === was)))
          return { ...t, completed_at: null, completed_by_name: null };
        return t;
      });
    },
  );

export interface TaskMove {
  id: string;
  /** Another list. */
  listId?: string;
  /** The section it goes to; `null` for none. */
  section: string | null;
  /** The task it goes in front of; `null` for last. */
  before: string | null;
}

/** Move a task: it is in its new place at once. */
export const useMoveTodoTask = () =>
  useTaskPatch(
    async (api, { id, listId, section, before }: TaskMove) =>
      unwrap(
        await api.POST("/api/todo/tasks/{id}/move", {
          ...of(id),
          body: { list_id: listId, section_id: section, before },
        }),
      ),
    (tasks, { id, listId, section, before }) => {
      const task = tasks.find((t) => t.id === id);
      if (!task) return tasks;
      if (listId && listId !== task.list_id)
        return tasks.filter((t) => t.id !== id && t.parent_id !== id);
      const rest = tasks.filter((t) => t.id !== id);
      const moved = { ...task, section_id: section };
      const at = before ? rest.findIndex((t) => t.id === before) : -1;
      return at < 0 ? [...rest, moved] : [...rest.slice(0, at), moved, ...rest.slice(at)];
    },
  );
