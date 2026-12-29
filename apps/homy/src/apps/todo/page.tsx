import {
  dueCount,
  type Space,
  type TodoList,
  type TodoSection,
  useAddTodoSection,
  useCopyTodoList,
  useCreateTodoList,
  useDefaultSpace,
  useDeleteTodoList,
  useMyTodos,
  useRenameTodoSection,
  useSpaceWord,
  useTodoList,
  useTodoLists,
  useTodoTemplates,
  useUpdateTodoList,
} from "@homy/core";
import {
  BellRing,
  CopyPlus,
  Expand,
  LayoutTemplate,
  Pencil,
  Plus,
  Rows3,
  Trash2,
} from "lucide-react";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { ListView } from "./list";
import { ListsPanel } from "./lists-panel";
import { MessagesDialog } from "./messages";
import { MyTasks } from "./my-tasks";
import { useTicking } from "./parts";
import { TaskDialog } from "./task-dialog";
import { TemplatesDialog } from "./templates";

/**
 * A list to rename, or a new one: started from a template when `from` is one, or a template made
 * from a list (`save`).
 */
type ListDialogState = { list: TodoList | null; from?: TodoList; save?: boolean } | null;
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
  const [templates, setTemplates] = useState(false);
  const [messages, setMessages] = useState(false);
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
    const shared = {
      kind: "todo_list" as const,
      id: l.id,
      name: l.name,
      spaceId: l.space_id,
      // A template is no list: visitors have nothing to see on it.
      ...(!l.template && { todo: { id: l.id, name: l.name, editable: l.can_edit } }),
    };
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
      l.template
        ? {
            label: t("todo.useTemplate"),
            icon: CopyPlus,
            onSelect: () => setNaming({ list: null, from: l }),
          }
        : {
            label: t("todo.saveTemplate"),
            icon: LayoutTemplate,
            onSelect: () => setNaming({ list: null, from: l, save: true }),
          },
      share.action(shared),
      share.space(shared),
      l.can_edit && {
        label: t(l.template ? "todo.deleteTemplate" : "todo.deleteList"),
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
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.todo")}
        subtitle={
          <p className="mt-1 text-muted-foreground">
            {current?.template
              ? t("todo.template")
              : current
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
          shortLabel: t("todo.newListShort"),
          icon: Plus,
          onSelect: () => setNaming({ list: null }),
        }}
        actions={[
          {
            label: t("todo.templates"),
            icon: LayoutTemplate,
            onSelect: () => setTemplates(true),
          },
          {
            label: t("todo.messages.title"),
            icon: BellRing,
            onSelect: () => setMessages(true),
          },
        ]}
      />

      {/* Where the panel has no room beside the tasks, the lists are a row above them. */}
      <nav
        className="relative flex gap-2 overflow-x-auto px-1 pb-1 lg:hidden"
        aria-label={t("todo.lists")}
      >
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

      <div className="grid gap-(--gutter) lg:grid-cols-[1.7fr_1fr]">
        <div className="grid min-w-0 content-start gap-(--gutter)">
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
              onStart={() => setNaming({ list: null, from: detail.data.list })}
            />
          ) : (
            <Skeleton className="h-64 rounded-3xl" />
          )}
        </div>
        <ListsPanel
          lists={all}
          loading={lists.isLoading}
          current={listId}
          due={due}
          actionsOf={listActions}
          onOpen={setListId}
        />
      </div>

      <ListDialog state={naming} onClose={() => setNaming(null)} onCreated={setListId} />
      <TemplatesDialog
        open={templates}
        onClose={() => setTemplates(false)}
        actionsOf={listActions}
        onOpen={setListId}
        onStart={(from) => setNaming({ list: null, from })}
      />
      <MessagesDialog open={messages} onClose={() => setMessages(false)} />
      <SectionDialog state={section} onClose={() => setSection(null)} />
      <TaskDialog id={taskId} onOpen={setTaskId} onClose={closeTask} />
      {ticking.dialog}
      {share.dialog}
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("todo.deleteListConfirm", { name: leaving?.name ?? "" })}</DialogTitle>
            <DialogDescription>
              {t(leaving?.template ? "todo.deleteTemplateHint" : "todo.deleteListHint")}
            </DialogDescription>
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
              {t(leaving?.template ? "todo.deleteTemplate" : "todo.deleteList")}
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

const BLANK = "blank";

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
  const copy = useCopyTodoList();
  const templates = useTodoTemplates(!!state).data ?? [];
  const startId = useId();
  /** The template a new list starts from; none for an empty one. */
  const [start, setStart] = useState<string>(BLANK);
  const defaultSpace = useDefaultSpace();
  const spaceWord = useSpaceWord();
  const { value: shown } = useLeaving(state);
  const list = shown?.list;
  const { from, save } = shown ?? {};
  // A template is for the same people as its list, until the member says otherwise.
  const was = list
    ? spaceWord(list.space_id)
    : save && from
      ? spaceWord(from.space_id)
      : defaultSpace;
  const [space, setSpace] = useState<Space>(was);
  // Only when the window opens: a refresh meanwhile doesn't undo the choice.
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  useEffect(() => {
    if (!state) return;
    setSpace(was);
    setStart(state.from && !state.save ? state.from.id : BLANK);
  }, [state]);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  return (
    <NameDialog
      open={!!state}
      title={list ? t("todo.renameList") : t(save ? "todo.saveTemplate" : "todo.newList")}
      label={t("todo.listName")}
      initial={list?.name ?? from?.name ?? ""}
      submit={list || save ? t("todo.save") : t("todo.create")}
      busy={create.isPending || update.isPending || copy.isPending}
      onClose={onClose}
      onSubmit={(name) => {
        const source = save ? from?.id : start === BLANK ? null : start;
        if (list)
          update.mutate(
            { id: list.id, name, ...(space !== was && { space }) },
            { onSuccess: onClose, onError },
          );
        else if (source)
          copy.mutate(
            { id: source, name, space, template: !!save },
            {
              onSuccess: (l) => {
                if (save) toast.success(t("todo.templateSaved", { name: l.name }));
                else onCreated(l.id);
                onClose();
              },
              onError,
            },
          );
        else
          create.mutate(
            { name, space },
            {
              onSuccess: (l) => {
                onCreated(l.id);
                onClose();
              },
              onError,
            },
          );
      }}
    >
      <SpacePicker value={space} onChange={setSpace} />
      {save && <p className="text-sm text-muted-foreground">{t("todo.templateHint")}</p>}
      {!list && !save && templates.length > 0 && (
        <div className="grid gap-2">
          <Label htmlFor={startId}>{t("todo.startFrom")}</Label>
          <Select value={start} onValueChange={setStart}>
            <SelectTrigger id={startId} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={BLANK}>{t("todo.blank")}</SelectItem>
              {templates.map((l) => (
                <SelectItem key={l.id} value={l.id}>
                  {l.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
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
