import {
  type FilesFile,
  type FilesItem,
  type FilesSortKey,
  filesItems,
  filesPathChain,
  useFilesTree,
} from "@homy/core";
import { ArrowDown, ArrowUp, ChevronRight, HardDrive, Lock } from "lucide-react";
import {
  type DragEvent,
  type PointerEvent as ReactPointerEvent,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { DOUBLE_CLICK_MS } from "@/components/item-info";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { useAudience } from "@/components/spaces";
import { Checkbox } from "@/components/ui/checkbox";
import { cn } from "@/lib/utils";
import { ItemVisual, itemDomId, useItemPointer, useKindLabel } from "./items";
import { useFilesNames } from "./names";
import { DRAG_TYPE } from "./ops";
import { ICON_PX, type IconSize, type Pane } from "./state";

export interface ViewProps {
  pane: Pane;
  /** Handle a drop on a folder (its path). */
  dropInto: (path: string) => (e: DragEvent) => void;
  /** Paths cut to the clipboard, shown faded until pasted. */
  cutPaths: string[];
  paneId: "1" | "2";
  iconSize: IconSize;
  /** Select mode: a click or a tap ticks an item. */
  selecting: boolean;
  onSelecting: () => void;
  /** Show a file's information (a click); opening it takes a double click or Enter. */
  onShow: (item: FilesFile) => void;
  onOpen: (item: FilesItem) => void;
  /** The context menu of an item (for the whole selection when the item is in it). */
  actionsFor: (item: FilesItem) => ItemActions;
  size: (n: number) => string;
  date: (iso: string) => string;
}

/** Items are dragged with a mouse; on touch screens a long press is the context menu. */
const finePointer = typeof window !== "undefined" && window.matchMedia?.("(pointer: fine)").matches;

/** An item: selectable, with its context menu; right click on an unselected item selects it. */
function Option({
  props,
  item,
  index,
  className,
  children,
  extra,
}: {
  props: ViewProps;
  item: FilesItem;
  index: number;
  className?: string;
  children: React.ReactNode;
  extra?: Record<string, unknown>;
}) {
  const { pane, paneId, selecting, onSelecting, onShow, onOpen } = props;
  const { actionsFor, dropInto, cutPaths } = props;
  const pointer = useItemPointer({
    selecting,
    onSelecting,
    onSelect: pane.select,
    onShow,
    onOpen,
  });
  const selected = pane.selected.includes(item.path);
  const [over, setOver] = useState(false);
  const target = item.type === "folder" && item.can_edit;
  const drag = {
    draggable: finePointer,
    onDragStart: (e: DragEvent) => {
      const paths = selected ? pane.selected : [item.path];
      // While selecting, what is ticked stays ticked.
      if (!selected && !selecting) pane.select(item.path, "only");
      e.dataTransfer.setData(DRAG_TYPE, JSON.stringify(paths));
      e.dataTransfer.setData("text/plain", paths.join("\n"));
      e.dataTransfer.effectAllowed = "copyMove";
    },
    ...(target && {
      onDragOver: (e: DragEvent) => {
        const types = e.dataTransfer.types;
        if (!types.includes(DRAG_TYPE) && !types.includes("Files")) return;
        e.preventDefault();
        e.stopPropagation();
        e.dataTransfer.dropEffect = e.altKey ? "copy" : "move";
        setOver(true);
      },
      onDragLeave: () => setOver(false),
      onDrop: (e: DragEvent) => {
        e.stopPropagation();
        setOver(false);
        dropInto(item.path)(e);
      },
    }),
  };
  return (
    <ItemMenu actions={actionsFor(item)}>
      <div
        role="option"
        tabIndex={-1}
        id={itemDomId(paneId, index)}
        aria-selected={selected}
        data-path={item.path}
        data-cursor={pane.cursor === item.path || undefined}
        onContextMenu={() => {
          if (!selected) pane.select(item.path, "only");
        }}
        {...pointer(item)}
        {...drag}
        {...extra}
        className={cn(
          "select-none outline-none",
          selected ? "bg-primary/12 text-foreground" : "hover:bg-accent/70",
          over && "bg-primary/15 ring-2 ring-primary/50 ring-inset",
          cutPaths.includes(item.path) && "opacity-50",
          "data-[cursor]:ring-2 data-[cursor]:ring-ring/40 data-[cursor]:ring-inset",
          className,
        )}
      >
        {selecting && (
          <Checkbox
            checked={selected}
            tabIndex={-1}
            aria-hidden
            className="pointer-events-none shrink-0"
          />
        )}
        {children}
      </div>
    </ItemMenu>
  );
}

function Where({ item }: { item: FilesItem }) {
  const { t } = useTranslation();
  const storages =
    item.type === "folder"
      ? item.storages.filter((s): s is string => !!s)
      : [item.storage].filter((s): s is string => !!s);
  return (
    <span className="flex min-w-0 items-center gap-1.5 text-muted-foreground">
      {item.encrypted && (
        <Lock className="size-3.5 shrink-0" aria-label={t("files.encrypted")}>
          <title>{t("files.encrypted")}</title>
        </Lock>
      )}
      {storages.length > 0 ? (
        <>
          <HardDrive className="size-3.5 shrink-0" aria-hidden />
          <span className="truncate">
            {storages.length === 1 ? storages[0] : t("files.severalStorages")}
          </span>
        </>
      ) : (
        <span className="truncate">{t("files.homyServer")}</span>
      )}
    </span>
  );
}

const COLUMNS: { key: FilesSortKey | "where"; label: string; className: string }[] = [
  { key: "name", label: "files.colName", className: "min-w-0 flex-1" },
  { key: "kind", label: "files.colKind", className: "hidden w-32 @2xl:block" },
  { key: "size", label: "files.colSize", className: "w-24 text-right" },
  { key: "modified", label: "files.colModified", className: "hidden w-40 @lg:block" },
  { key: "where", label: "files.colWhere", className: "hidden w-36 @4xl:block" },
];

/** Rows with sortable columns: name, kind, size, modified, where. */
export function ListView(props: ViewProps) {
  const { t } = useTranslation();
  const { pane, size, date } = props;
  const kindOf = useKindLabel();
  const names = useFilesNames();
  const audience = useAudience();
  return (
    <div className="grid">
      <div className="sticky top-0 z-10 flex items-center gap-3 border-b border-border/60 bg-panel px-4 pb-1 text-xs font-medium text-muted-foreground backdrop-blur">
        {COLUMNS.map((c) => {
          if (c.key === "where") {
            return (
              <span key={c.key} className={c.className}>
                {t(c.label)}
              </span>
            );
          }
          const key = c.key;
          const active = pane.sort.key === key;
          const Arrow = pane.sort.desc ? ArrowDown : ArrowUp;
          return (
            <button
              key={key}
              type="button"
              onClick={() => pane.setSort({ key, desc: active ? !pane.sort.desc : false })}
              className={cn(
                "flex h-(--control-sm) items-center gap-1 rounded hover:text-foreground",
                c.key === "size" && "justify-end",
                c.className,
                active && "text-foreground",
              )}
            >
              {t(c.label)}
              {active && <Arrow className="size-3" aria-hidden />}
            </button>
          );
        })}
      </div>
      {pane.items.map((item, i) => (
        <Option
          key={item.path}
          props={props}
          item={item}
          index={i}
          className="flex items-center min-h-12 gap-4 rounded-lg px-4 py-2 text-sm"
        >
          <span className="flex min-w-0 flex-1 items-center gap-2.5">
            <ItemVisual
              item={item}
              thumbs={false}
              className="size-6 shrink-0"
              iconClassName="size-6"
            />
            <span className="grid min-w-0">
              <span className="truncate">{names.of(item)}</span>
              {item.type === "folder" && item.kind === "space" && (
                <span className="truncate text-xs text-muted-foreground">
                  {audience(names.space(item.path))}
                </span>
              )}
            </span>
          </span>
          <span className="hidden w-32 truncate text-muted-foreground @2xl:block">
            {kindOf(item)}
          </span>
          <span className="w-24 text-right text-muted-foreground tabular-nums">
            {item.type === "folder" ? t("files.items", { count: item.files }) : size(item.size)}
          </span>
          <span className="hidden w-40 truncate text-muted-foreground tabular-nums @lg:block">
            {item.modified_at ? date(item.modified_at) : "—"}
          </span>
          <span className="hidden w-36 @4xl:flex">
            <Where item={item} />
          </span>
        </Option>
      ))}
    </div>
  );
}

/** A grid of thumbnails; drag on the background to select with a rectangle. */
export function IconsView(props: ViewProps) {
  const { pane, iconSize } = props;
  const names = useFilesNames();
  const px = ICON_PX[iconSize];
  const ref = useRef<HTMLDivElement>(null);
  const [band, setBand] = useState<{ x: number; y: number; x2: number; y2: number } | null>(null);
  const start = useRef<{ x: number; y: number; base: string[] } | null>(null);

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget || e.button !== 0 || e.pointerType !== "mouse") return;
    e.currentTarget.setPointerCapture(e.pointerId);
    start.current = {
      x: e.clientX,
      y: e.clientY,
      base: e.metaKey || e.ctrlKey || e.shiftKey ? pane.selected : [],
    };
    if (!start.current.base.length) pane.clear();
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const s = start.current;
    if (!s) return;
    const r = {
      x: Math.min(s.x, e.clientX),
      y: Math.min(s.y, e.clientY),
      x2: Math.max(s.x, e.clientX),
      y2: Math.max(s.y, e.clientY),
    };
    if (r.x2 - r.x < 4 && r.y2 - r.y < 4) return;
    setBand(r);
    const hit: string[] = [];
    for (const el of ref.current?.querySelectorAll<HTMLElement>("[data-path]") ?? []) {
      const b = el.getBoundingClientRect();
      if (b.right > r.x && b.left < r.x2 && b.bottom > r.y && b.top < r.y2) {
        hit.push(el.dataset.path ?? "");
      }
    }
    pane.setSelected([...new Set([...s.base, ...hit])]);
  };
  const end = () => {
    start.current = null;
    setBand(null);
  };

  return (
    <div
      ref={ref}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      className="grid min-h-full content-start gap-3 p-1"
      style={{ gridTemplateColumns: `repeat(auto-fill, minmax(${px}px, 1fr))` }}
    >
      {pane.items.map((item, i) => (
        <Option
          key={item.path}
          props={props}
          item={item}
          index={i}
          className="relative grid content-start justify-items-center gap-2.5 rounded-xl p-3 text-center"
        >
          <ItemVisual
            item={item}
            className="aspect-square w-full rounded-lg bg-secondary/60"
            iconClassName={
              iconSize === "small" ? "size-9" : iconSize === "medium" ? "size-12" : "size-16"
            }
          />
          <span className="line-clamp-2 w-full text-sm break-words">{names.of(item)}</span>
        </Option>
      ))}
      {band && (
        <div
          aria-hidden
          className="pointer-events-none fixed z-20 rounded-sm border border-primary/60 bg-primary/10"
          style={{
            left: band.x,
            top: band.y,
            width: band.x2 - band.x,
            height: band.y2 - band.y,
          }}
        />
      )}
    </div>
  );
}

/**
 * Miller columns: one column per folder from the top down to the current one, the current one
 * selectable, and a preview of the selected file at the end.
 */
export function ColumnsView(props: ViewProps & { preview: React.ReactNode }) {
  const { pane, preview } = props;
  const names = useFilesNames();
  const chain = filesPathChain(pane.path);
  const scroller = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll when the folder or preview changes
  useEffect(() => {
    // A clicked file stays under the pointer until a second click may have come.
    const timer = setTimeout(
      () => {
        const el = scroller.current;
        if (el) el.scrollTo({ left: el.scrollWidth, behavior: "smooth" });
      },
      preview ? DOUBLE_CLICK_MS : 0,
    );
    return () => clearTimeout(timer);
  }, [pane.path, !!preview]);
  return (
    <div ref={scroller} className="flex h-full min-h-0 overflow-x-auto">
      {chain.slice(0, -1).map((p, i) => (
        <ParentColumn key={p} path={p} next={chain[i + 1] ?? ""} props={props} />
      ))}
      <div className="w-72 shrink-0 overflow-y-auto border-r border-border/60 p-2.5">
        {pane.items.map((item, i) => (
          <Option
            key={item.path}
            props={props}
            item={item}
            index={i}
            className="flex items-center min-h-(--control) gap-3 rounded-lg px-3 py-2 text-sm"
          >
            <ItemVisual
              item={item}
              thumbs={false}
              className="size-6 shrink-0"
              iconClassName="size-6"
            />
            <span className="min-w-0 flex-1 truncate">{names.of(item)}</span>
            {item.type === "folder" && (
              <ChevronRight className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            )}
          </Option>
        ))}
      </div>
      {preview && <div className="w-72 shrink-0 overflow-y-auto p-5">{preview}</div>}
    </div>
  );
}

/** A folder above the current one: its items, the one on the way down marked. A click on a
 * folder goes there; on a file, goes to its folder and selects it (a double click opens it). */
function ParentColumn({ path, next, props }: { path: string; next: string; props: ViewProps }) {
  const { pane, actionsFor, onShow, onOpen } = props;
  const names = useFilesNames();
  const tree = useFilesTree(path);
  const items = filesItems(tree.data, pane.sort);
  return (
    // A column of buttons: keyboard users move with the arrows in the current column.
    <div className="w-64 shrink-0 overflow-y-auto border-r border-border/60 p-2.5">
      {items.map((item) => (
        <ItemMenu key={item.path} actions={actionsFor(item)}>
          <button
            type="button"
            tabIndex={-1}
            onClick={() => (item.type === "folder" ? pane.go(item.path) : onShow(item))}
            onDoubleClick={() => item.type === "file" && onOpen(item)}
            className={cn(
              "flex w-full items-center min-h-(--control) gap-3 rounded-lg px-3 py-2 text-left text-sm",
              item.path === next ? "bg-secondary font-medium" : "hover:bg-accent/70",
            )}
          >
            <ItemVisual
              item={item}
              thumbs={false}
              className="size-6 shrink-0"
              iconClassName="size-6"
            />
            <span className="min-w-0 flex-1 truncate">{names.of(item)}</span>
            {item.type === "folder" && (
              <ChevronRight className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            )}
          </button>
        </ItemMenu>
      ))}
    </div>
  );
}
