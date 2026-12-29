import type { TodoList } from "@homy/core";
import { cn } from "cn";
import { Expand } from "lucide-react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { BySpace } from "@/components/spaces";
import { Skeleton } from "@/components/ui/skeleton";

/** The lists beside the tasks: my tasks first, then each space's lists with their actions. */
export function ListsPanel({
  lists,
  loading,
  current,
  due,
  actionsOf,
  onOpen,
}: {
  lists: TodoList[];
  loading: boolean;
  /** The list on the page; my tasks when null. */
  current: string | null;
  /** How many of my tasks are due. */
  due: number;
  actionsOf: (l: TodoList) => ItemActions;
  onOpen: (id: string | null) => void;
}) {
  const { t } = useTranslation();
  return (
    <nav
      className="panel side-panel moves-with-bar grid gap-3 p-(--panel-pad) max-lg:hidden"
      aria-labelledby="todo-lists"
    >
      <h2 id="todo-lists" className="px-3 text-lg font-medium">
        {t("todo.lists")}
      </h2>
      <Row name={t("todo.mine")} count={due} active={!current} onOpen={() => onOpen(null)} />
      {loading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : (
        <BySpace items={lists}>
          {(l) => {
            const actions = actionsOf(l);
            return (
              <li key={l.id}>
                <ItemMenu
                  actions={[
                    { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(l.id) },
                    ...actions,
                  ]}
                >
                  <Row
                    name={l.name}
                    count={l.open_count}
                    active={l.id === current}
                    actions={actions}
                    onOpen={() => onOpen(l.id)}
                  />
                </ItemMenu>
              </li>
            );
          }}
        </BySpace>
      )}
    </nav>
  );
}

function Row({
  name,
  count,
  active,
  actions,
  onOpen,
  ...rest
}: {
  name: string;
  count: number;
  active: boolean;
  actions?: ItemActions;
  onOpen: () => void;
} & React.ComponentProps<"div">) {
  const { t } = useTranslation();
  return (
    <div
      {...rest}
      className={cn(
        "group flex items-center gap-1 rounded-row pr-1 transition hover:bg-accent",
        active && "bg-accent",
      )}
    >
      <button
        type="button"
        onClick={onOpen}
        aria-current={active}
        className="flex min-h-(--control-sm) min-w-0 flex-1 items-center gap-3 rounded-row px-3 py-2 text-left"
      >
        <span className={cn("truncate", active && "font-medium")}>{name}</span>
        {count > 0 && <span className="text-xs text-muted-foreground tabular-nums">{count}</span>}
      </button>
      {actions && (
        <ItemMenuButton
          actions={actions}
          label={t("todo.listMenu", { name })}
          className="size-(--control-sm) opacity-70 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100"
        />
      )}
    </div>
  );
}
