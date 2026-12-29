import {
  dueCount,
  type Space,
  type TodoList,
  type TodoSection,
  useAddTodoSection,
  useCreateTodoList,
  useDefaultSpace,
  useDeleteTodoList,
  useMyTodos,
  useRenameTodoSection,
  useSpaceWord,
  useTodoList,
  useTodoLists,
  useUpdateTodoList,
} from "@homy/core";
import { Expand, Pencil, Plus, Rows3, Trash2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PageHeader, PlaceMenu } from "@/components/page-bar";
import { SpaceMark, SpacePicker, useShareAction } from "@/components/spaces";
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
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { ListView } from "./list";
import { MyTasks } from "./my-tasks";
import { useTicking } from "./parts";
import { TaskDialog } from "./task-dialog";

type ListDialogState = { list: TodoList | null } | null;
/** Which section to name, or a new one, and on which list. */
type SectionDialogState = { listId: string; section: TodoSection | null } | null;

export function TodoPage() {
  const { t } = useTranslation();
  const share = useShareAction();
  const lists = useTodoLists();
  const mine = useMyTodos();
  const del = useDeleteTodoList();
  const ticking = useTicking();
  /** The list on the page, or my tasks. */
  const [listId, setListId] = useState<string | null>(null);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [naming, setNaming] = useState<ListDialogState>(null);
  const [section, setSection] = useState<SectionDialogState>(null);
  const [deleting, setDeleting] = useState<TodoList | null>(null);
  const { value: leaving } = useLeaving(deleting);
  const field = useRef<HTMLInputElement>(null);
  const [asked, setAsked] = useState(0);
  const linked = useOpenParam(
    "/todo",
    undefined,
    {
      new: () => setNaming({ list: null }),
      task: () => {
        setListId(null);
        setAsked((n) => n + 1);
      },
    },
    { list: setListId },
  );
  useEffect(() => {
    if (linked) setTaskId(linked.id);
  }, [linked]);
  // "New task" from anywhere: straight to the field.
  useEffect(() => {
    if (asked) field.current?.focus();
  }, [asked]);
  const closeTask = useCallback(() => setTaskId(null), []);

  const all = lists.data ?? [];
  const detail = useTodoList(listId, true);
  // Deleted by someone, or no longer the member's to see.
  useEffect(() => {
    if (!detail.error) return;
    toast.error(errorMessage(detail.error, t));
    setListId(null);
  }, [detail.error, t]);
  // Its own answer names a list of a space that isn't selected.
  const current = listId ? (all.find((l) => l.id === listId) ?? detail.data?.list) : undefined;
  const due = dueCount(mine.data ?? []);

  /** What a list offers, on its tab and in its own menu. */
  const listActions = (l: TodoList): ItemActions => {
    const shared = { kind: "todo_list" as const, id: l.id, name: l.name, spaceId: l.space_id };
    return [
      l.can_edit && {
        label: t("todo.renameList"),
        icon: Pencil,
        onSelect: () => setNaming({ list: l }),
      },
      l.can_edit && {
        label: t("todo.newSection"),
        icon: Rows3,
        onSelect: () => {
          setListId(l.id);
          setSection({ listId: l.id, section: null });
        },
      },
      share.action(shared),
      share.space(shared),
      l.can_edit && {
        label: t("todo.deleteList"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting(l),
      },
    ];
  };
  const places: { id: string | null; label: string; list?: TodoList; count: number }[] = [
    { id: null, label: t("todo.mine"), count: due },
    ...all.map((l) => ({ id: l.id, label: l.name, list: l, count: l.open_count })),
  ];

  return (
    <div className="mx-auto grid w-full max-w-3xl grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.todo")}
        subtitle={
          <p className="mt-1 text-muted-foreground">
            {current
              ? t("todo.left", { count: current.open_count })
              : due > 0
                ? t("todo.due", { count: due })
                : "\u00a0"}
          </p>
        }
        place={
          <PlaceMenu
            label={current?.name ?? t("todo.mine")}
            items={places.map((p) => ({
              id: p.id ?? "mine",
              label: p.label,
              checked: p.id === listId,
              onSelect: () => setListId(p.id),
            }))}
          />
        }
        main={{
          label: t("todo.newList"),
          icon: Plus,
          onSelect: () => setNaming({ list: null }),
        }}
      />

      <nav className="relative flex gap-2 overflow-x-auto px-1 pb-1" aria-label={t("todo.lists")}>
        {places.map((p) => (
          <ItemMenu
            key={p.id ?? "mine"}
            actions={
              p.list
                ? [
                    {
                      label: t("itemMenu.open"),
                      icon: Expand,
                      onSelect: () => setListId(p.id),
                    },
                    ...listActions(p.list),
                  ]
                : []
            }
          >
            <button
              type="button"
              onClick={() => setListId(p.id)}
              aria-current={p.id === listId}
              className={cn(
                "flex h-(--control-sm) shrink-0 items-center gap-2 rounded-full px-4 text-sm ring-1 ring-border transition",
                p.id === listId
                  ? "bg-primary text-primary-foreground ring-primary"
                  : "bg-card hover:bg-accent",
              )}
            >
              {p.label}
              {p.list && (
                <SpaceMark still spaceId={p.list.space_id} className="text-current opacity-70" />
              )}
              {p.count > 0 && <span className="tabular-nums opacity-70">{p.count}</span>}
            </button>
          </ItemMenu>
        ))}
      </nav>

      {!listId ? (
        <MyTasks
          lists={all}
          field={field}
          onTick={ticking.tick}
          onOpen={setTaskId}
          onList={setListId}
        />
      ) : detail.data && detail.data.list.id === listId ? (
        <ListView
          key={listId}
          detail={detail.data}
          listActions={listActions(detail.data.list)}
          onTick={ticking.tick}
          onOpen={setTaskId}
          onSection={(s) => setSection({ listId, section: s })}
        />
      ) : (
        <Skeleton className="h-64 rounded-3xl" />
      )}

      <ListDialog state={naming} onClose={() => setNaming(null)} onCreated={setListId} />
      <SectionDialog state={section} onClose={() => setSection(null)} />
      <TaskDialog id={taskId} onOpen={setTaskId} onClose={closeTask} />
      {ticking.dialog}
      {share.dialog}
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("todo.deleteListConfirm", { name: leaving?.name ?? "" })}</DialogTitle>
            <DialogDescription>{t("todo.deleteListHint")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeleting(null)}>
              {t("todo.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={del.isPending}
              onClick={() =>
                deleting &&
                del.mutate(deleting.id, {
                  onSuccess: () => {
                    if (deleting.id === listId) setListId(null);
                    setDeleting(null);
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("todo.deleteList")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

/** A window with one name to give, and what goes with it. */
function NameDialog({
  open,
  title,
  label,
  initial,
  submit,
  busy,
  onSubmit,
  onClose,
  children,
}: {
  open: boolean;
  title: string;
  label: string;
  initial: string;
  submit: string;
  busy: boolean;
  onSubmit: (name: string) => void;
  onClose: () => void;
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState(initial);
  useEffect(() => {
    if (open) setName(initial);
  }, [open, initial]);
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="sr-only">{label}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (name.trim() && !busy) onSubmit(name);
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={id}>{label}</Label>
            <Input
              id={id}
              value={name}
              autoFocus
              maxLength={80}
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          {children}
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={onClose}>
              {t("todo.cancel")}
            </Button>
            <Button type="submit" disabled={busy || !name.trim()}>
              {submit}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function ListDialog({
  state,
  onClose,
  onCreated,
}: {
  state: ListDialogState;
  onClose: () => void;
  onCreated: (id: string) => void;
}) {
  const { t } = useTranslation();
  const create = useCreateTodoList();
  const update = useUpdateTodoList();
  const defaultSpace = useDefaultSpace();
  const spaceWord = useSpaceWord();
  const { value: shown } = useLeaving(state);
  const list = shown?.list;
  const was = list ? spaceWord(list.space_id) : defaultSpace;
  const [space, setSpace] = useState<Space>(was);
  // Only when the window opens: a refresh meanwhile doesn't undo the choice.
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  useEffect(() => {
    if (state) setSpace(was);
  }, [state]);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  return (
    <NameDialog
      open={!!state}
      title={list ? t("todo.renameList") : t("todo.newList")}
      label={t("todo.listName")}
      initial={list?.name ?? ""}
      submit={list ? t("todo.save") : t("todo.create")}
      busy={create.isPending || update.isPending}
      onClose={onClose}
      onSubmit={(name) =>
        list
          ? update.mutate(
              { id: list.id, name, ...(space !== was && { space }) },
              { onSuccess: onClose, onError },
            )
          : create.mutate(
              { name, space },
              {
                onSuccess: (l) => {
                  onCreated(l.id);
                  onClose();
                },
                onError,
              },
            )
      }
    >
      <SpacePicker value={space} onChange={setSpace} />
    </NameDialog>
  );
}

function SectionDialog({ state, onClose }: { state: SectionDialogState; onClose: () => void }) {
  const { t } = useTranslation();
  const add = useAddTodoSection();
  const rename = useRenameTodoSection();
  const { value: shown } = useLeaving(state);
  const section = shown?.section;
  const done = { onSuccess: onClose, onError: (e: unknown) => toast.error(errorMessage(e, t)) };
  return (
    <NameDialog
      open={!!state}
      title={section ? t("todo.renameSection") : t("todo.newSection")}
      label={t("todo.sectionName")}
      initial={section?.name ?? ""}
      submit={section ? t("todo.save") : t("todo.create")}
      busy={add.isPending || rename.isPending}
      onClose={onClose}
      onSubmit={(name) =>
        section
          ? rename.mutate({ id: section.id, name }, done)
          : state && add.mutate({ listId: state.listId, name }, done)
      }
    />
  );
}
