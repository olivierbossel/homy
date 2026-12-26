import { type FilesItem, splitFilesPath } from "@homy/core";
import {
  ArrowLeft,
  ArrowRight,
  ArrowUpToLine,
  ChevronRight,
  Columns3,
  FolderTree,
  LayoutGrid,
  List,
  Pencil,
  SlidersHorizontal,
} from "lucide-react";
import {
  type DragEvent,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { itemDomId } from "./items";
import { DRAG_TYPE } from "./ops";
import type { FilesView, IconSize, Pane } from "./state";
import { ColumnsView, IconsView, ListView, type ViewProps } from "./views";

/** What a key asks a pane to do to its files. */
export type PaneKey = "copy" | "cut" | "paste" | "rename" | "delete" | "newFolder" | "undo";

/** Whether a drag carries Files items or files from the computer. */
export function dragsFiles(e: DragEvent) {
  return e.dataTransfer.types.includes(DRAG_TYPE) || e.dataTransfer.types.includes("Files");
}

export interface PaneProps extends Omit<ViewProps, "pane"> {
  pane: Pane;
  label: string;
  /** The pane the toolbar and keys act on. */
  focused: boolean;
  onFocus: () => void;
  setIconSize: (s: IconSize) => void;
  /** Actions of the pane itself (its context menu on the background, and its "…" menu). */
  folderActions: (path: string, name: string) => ItemActions;
  /** Actions for the selection, or the folder when nothing is selected. */
  selectionActions: ItemActions;
  onQuickLook: (item: FilesItem) => void;
  onToggleInfo: () => void;
  onKey: (key: PaneKey) => void;
  preview: ReactNode;
}

/** One explorer: its bar (history, path, view, sort) and the folder in the chosen view. */
export function PaneView(props: PaneProps) {
  const { t } = useTranslation();
  const { pane, paneId, label, focused, onFocus, onOpen, onQuickLook, onToggleInfo, onKey } = props;
  const [dropping, setDropping] = useState(false);
  const writable = !!pane.tree.data?.can_edit;
  const body = useRef<HTMLDivElement>(null);
  const segments = splitFilesPath(pane.path);
  const cursorIndex = pane.items.findIndex((i) => i.path === pane.cursor);
  const missing = pane.tree.isError && pane.path !== "";

  // Keep the item the keyboard is on in sight.
  useEffect(() => {
    if (cursorIndex < 0) return;
    document.getElementById(itemDomId(paneId, cursorIndex))?.scrollIntoView({ block: "nearest" });
  }, [cursorIndex, paneId]);

  /** Items per row in Icons, from where they are laid out. */
  const perRow = () => {
    const opts = body.current?.querySelectorAll<HTMLElement>("[role=option]");
    if (!opts?.length) return 1;
    const top = opts[0]?.offsetTop ?? 0;
    let n = 0;
    for (const o of opts) {
      if (o.offsetTop !== top) break;
      n++;
    }
    return Math.max(1, n);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.target !== e.currentTarget) return;
    const mod = e.metaKey || e.ctrlKey;
    const items = pane.items;
    const current = items[cursorIndex];
    const move = (to: number) => {
      const next = items[Math.min(items.length - 1, Math.max(0, to))];
      if (next) pane.select(next.path, e.shiftKey ? "range" : "only");
    };
    const step = (d: number) => move(cursorIndex < 0 ? 0 : cursorIndex + d);
    const handled = () => e.preventDefault();
    const act = (f: () => void) => {
      handled();
      f();
    };
    switch (e.key) {
      case "ArrowDown":
        handled();
        if (mod) return current && onOpen(current);
        return step(pane.view === "icons" ? perRow() : 1);
      case "ArrowUp":
        handled();
        if (mod) return pane.up();
        return step(pane.view === "icons" ? -perRow() : -1);
      case "ArrowRight":
        if (pane.view === "icons") return act(() => step(1));
        if (pane.view === "columns" && current?.type === "folder")
          return act(() => onOpen(current));
        return;
      case "ArrowLeft":
        if (pane.view === "icons") return act(() => step(-1));
        if (pane.view === "columns") return act(() => pane.up());
        return;
      case "Home":
        return act(() => move(0));
      case "End":
        return act(() => move(items.length - 1));
      case "Enter":
        handled();
        return current && onOpen(current);
      case "Backspace":
        handled();
        // Cmd-Backspace puts in the Trash, as on a Mac.
        if (mod) return onKey("delete");
        return pane.up();
      case "Delete":
        return act(() => onKey("delete"));
      case "F2":
        return act(() => onKey("rename"));
      case "c":
      case "C":
        if (mod) return act(() => onKey("copy"));
        return;
      case "x":
      case "X":
        if (mod) return act(() => onKey("cut"));
        return;
      case "v":
      case "V":
        if (mod) return act(() => onKey("paste"));
        return;
      case "n":
      case "N":
        if (mod && e.shiftKey) return act(() => onKey("newFolder"));
        return;
      case "z":
      case "Z":
        if (mod && !e.shiftKey) return act(() => onKey("undo"));
        return;
      case " ":
        handled();
        return current && onQuickLook(current);
      case "Escape":
        return pane.clear();
      case "a":
      case "A":
        if (mod) return act(() => pane.selectAll());
        return;
      case "i":
      case "I":
        if (mod) return act(() => onToggleInfo());
        return;
    }
  };

  return (
    <section
      aria-label={label}
      onFocusCapture={onFocus}
      onPointerDownCapture={onFocus}
      className={cn(
        "panel @container flex min-h-[22rem] min-w-0 flex-1 flex-col overflow-hidden lg:min-h-0",
        focused ? "ring-2 ring-primary/25" : "",
      )}
    >
      <PaneBar {...props} segments={segments} />
      <ItemMenu actions={props.folderActions(pane.path, segments.at(-1) ?? t("nav.files"))}>
        <div
          ref={body}
          role="listbox"
          tabIndex={0}
          aria-label={segments.at(-1) ?? t("nav.files")}
          aria-multiselectable
          aria-activedescendant={cursorIndex >= 0 ? itemDomId(paneId, cursorIndex) : undefined}
          data-testid={`files-pane-${paneId}`}
          onKeyDown={onKeyDown}
          onClick={(e) => {
            if (e.target === e.currentTarget) pane.clear();
          }}
          // Dropped on the pane: into the folder it shows.
          onDragOver={(e) => {
            if (!writable || !dragsFiles(e)) return;
            e.preventDefault();
            e.dataTransfer.dropEffect = e.altKey ? "copy" : "move";
            setDropping(true);
          }}
          onDragLeave={(e) => {
            if (!e.currentTarget.contains(e.relatedTarget as Node)) setDropping(false);
          }}
          onDrop={(e) => {
            setDropping(false);
            if (writable) props.dropInto(pane.path)(e);
          }}
          className={cn(
            "min-h-0 flex-1 outline-none lg:overflow-auto",
            pane.view === "columns" ? "overflow-hidden" : "p-1.5",
            dropping && "bg-primary/5 ring-2 ring-primary/40 ring-inset",
          )}
        >
          {pane.tree.isPending ? (
            <div className="grid gap-2 p-2">
              {[0, 1, 2].map((i) => (
                <Skeleton key={i} className="h-9 rounded-lg" />
              ))}
            </div>
          ) : missing ? (
            <div className="grid justify-items-center gap-3 p-10 text-center">
              <p className="text-muted-foreground">{t("files.gone")}</p>
              <Button variant="outline" onClick={() => pane.go("")}>
                {t("files.backToTop")}
              </Button>
            </div>
          ) : pane.items.length === 0 && pane.view !== "columns" ? (
            <div className="grid justify-items-center gap-3 p-10 text-center">
              <div className="tile size-12" style={tileStyle("files")}>
                <FolderTree className="size-6" />
              </div>
              <p className="max-w-sm text-muted-foreground">
                {pane.path ? t("files.emptyFolder") : t("files.empty")}
              </p>
            </div>
          ) : pane.view === "icons" ? (
            <IconsView {...props} />
          ) : pane.view === "columns" ? (
            <ColumnsView {...props} preview={props.preview} />
          ) : (
            <ListView {...props} />
          )}
        </div>
      </ItemMenu>
    </section>
  );
}

const VIEWS: { value: FilesView; icon: typeof List; label: string }[] = [
  { value: "list", icon: List, label: "files.viewList" },
  { value: "icons", icon: LayoutGrid, label: "files.viewIcons" },
  { value: "columns", icon: Columns3, label: "files.viewColumns" },
];

function PaneBar({
  pane,
  iconSize,
  setIconSize,
  folderActions,
  selectionActions,
  segments,
}: PaneProps & { segments: string[] }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const crumbs = useRef<HTMLElement>(null);
  // A long path shows its end: where the member is.
  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll when the path changes
  useEffect(() => {
    crumbs.current?.scrollTo({ left: crumbs.current.scrollWidth });
  }, [pane.path, editing]);
  const [typed, setTyped] = useState("");
  const startEditing = () => {
    setTyped(pane.path);
    setEditing(true);
  };

  return (
    <div
      role="toolbar"
      aria-label={t("files.toolbar")}
      className="flex items-center gap-0.5 border-b border-border/60 px-1.5 py-1.5"
    >
      <Button
        variant="ghost"
        size="icon"
        onClick={pane.back}
        disabled={!pane.canBack}
        aria-label={t("files.back")}
      >
        <ArrowLeft />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        onClick={pane.forward}
        disabled={!pane.canForward}
        aria-label={t("files.forward")}
        className="hidden @lg:inline-flex"
      >
        <ArrowRight />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        onClick={pane.up}
        disabled={!pane.path}
        aria-label={t("files.up")}
      >
        <ArrowUpToLine />
      </Button>

      {editing ? (
        <form
          className="min-w-40 flex-1"
          onSubmit={(e) => {
            e.preventDefault();
            setEditing(false);
            pane.go(splitFilesPath(typed).join("/"));
          }}
        >
          <Input
            autoFocus
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            onBlur={() => setEditing(false)}
            onKeyDown={(e) => e.key === "Escape" && setEditing(false)}
            aria-label={t("files.pathLabel")}
            className="h-8"
          />
        </form>
      ) : (
        <nav
          aria-label={t("files.breadcrumb")}
          onDoubleClick={(e) => e.target === e.currentTarget && startEditing()}
          ref={crumbs}
          className="flex min-w-0 flex-1 items-center overflow-x-auto [mask-image:linear-gradient(to_right,transparent,black_1rem)] [scrollbar-width:none]"
        >
          <ItemMenu actions={folderActions("", t("nav.files"))}>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => pane.go("")}
              aria-current={segments.length === 0 ? "page" : undefined}
              className={segments.length ? "text-muted-foreground" : "font-medium"}
            >
              {t("nav.files")}
            </Button>
          </ItemMenu>
          {/* The space all of this path is in. */}
          <SpaceMark
            name="never"
            spaceId={pane.tree.data?.space_id}
            className="mx-0.5"
            badgeClassName="size-4.5"
          />
          {segments.map((s, i) => {
            const to = segments.slice(0, i + 1).join("/");
            const last = i === segments.length - 1;
            return (
              <span key={to} className="flex shrink-0 items-center">
                <ChevronRight className="size-3.5 text-muted-foreground" aria-hidden />
                <ItemMenu actions={folderActions(to, s)}>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => pane.go(to)}
                    aria-current={last ? "page" : undefined}
                    className={last ? "font-medium" : "text-muted-foreground"}
                  >
                    {s}
                  </Button>
                </ItemMenu>
              </span>
            );
          })}
          <Button
            variant="ghost"
            size="icon"
            onClick={startEditing}
            aria-label={t("files.editPath")}
            className="ml-auto size-7 shrink-0 text-muted-foreground"
          >
            <Pencil className="size-3.5" />
          </Button>
        </nav>
      )}

      <ToggleGroup
        type="single"
        size="sm"
        value={pane.view}
        onValueChange={(v) => v && pane.setView(v as FilesView)}
        aria-label={t("files.view")}
        className="hidden @lg:flex"
      >
        {VIEWS.map((v) => (
          <ToggleGroupItem
            key={v.value}
            value={v.value}
            aria-label={t(v.label)}
            title={t(v.label)}
            className={v.value === "columns" ? "hidden md:inline-flex" : undefined}
          >
            <v.icon />
          </ToggleGroupItem>
        ))}
      </ToggleGroup>

      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon" aria-label={t("files.viewOptions")}>
            <SlidersHorizontal />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-44">
          <DropdownMenuLabel>{t("files.view")}</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={pane.view}
            onValueChange={(v) => pane.setView(v as FilesView)}
          >
            {VIEWS.map((v) => (
              <DropdownMenuRadioItem key={v.value} value={v.value}>
                {t(v.label)}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuLabel>{t("files.sortBy")}</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={pane.sort.key}
            onValueChange={(k) => pane.setSort({ ...pane.sort, key: k as typeof pane.sort.key })}
          >
            <DropdownMenuRadioItem value="name">{t("files.sortName")}</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="kind">{t("files.sortKind")}</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="size">{t("files.sortSize")}</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="modified">
              {t("files.sortModified")}
            </DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuRadioGroup
            value={pane.sort.desc ? "desc" : "asc"}
            onValueChange={(d) => pane.setSort({ ...pane.sort, desc: d === "desc" })}
          >
            <DropdownMenuRadioItem value="asc">{t("files.ascending")}</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="desc">{t("files.descending")}</DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          {pane.view === "icons" && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuLabel>{t("files.iconSize")}</DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={iconSize}
                onValueChange={(s) => setIconSize(s as IconSize)}
              >
                <DropdownMenuRadioItem value="small">{t("files.small")}</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="medium">{t("files.medium")}</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="large">{t("files.large")}</DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>

      <ItemMenuButton
        actions={selectionActions}
        label={
          pane.selected.length
            ? t("files.selected", { count: pane.selected.length })
            : t("files.toolbar")
        }
      />
    </div>
  );
}
