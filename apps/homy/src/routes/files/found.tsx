import { type FilesFile, type FilesItem, parentFilesPath } from "@homy/core";
import { Clock, Search, X } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { foundDomId, ItemVisual, useKindLabel } from "./items";
import { useFilesNames } from "./names";

/**
 * A flat list of files and folders from anywhere: search results or Recents. Each row says
 * where the item is; a click on a folder goes there; on a file it shows its information, and a
 * double click (or Enter) opens it.
 */
export function FoundView({
  kind,
  title,
  items,
  loading,
  empty,
  filters,
  shown,
  onShow,
  onOpen,
  actionsFor,
  onClose,
  size,
  date,
}: {
  kind: "search" | "recent";
  title: string;
  items: FilesItem[];
  loading: boolean;
  empty: string;
  filters?: ReactNode;
  /** The path of the file whose information is shown. */
  shown?: string;
  onShow: (item: FilesFile) => void;
  onOpen: (item: FilesItem) => void;
  actionsFor: (item: FilesItem) => ItemActions;
  onClose: () => void;
  size: (n: number) => string;
  date: (iso: string) => string;
}) {
  const { t } = useTranslation();
  const kindLabel = useKindLabel();
  const names = useFilesNames();
  const Icon = kind === "search" ? Search : Clock;
  return (
    <section aria-label={title} className="panel flex min-w-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-border/60 px-4 py-2.5">
        <h2 className="mr-auto truncate text-base font-medium">{title}</h2>
        {filters}
        <Button variant="ghost" size="sm" onClick={onClose}>
          <X />
          {t("files.close")}
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-auto p-2" data-testid={`files-${kind}`}>
        {loading ? (
          <div className="grid gap-2 p-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-11 rounded-lg" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <div className="grid justify-items-center gap-3 p-10 text-center">
            <div className="tile size-12" style={tileStyle("files")}>
              <Icon className="size-6" />
            </div>
            <p className="max-w-sm text-muted-foreground">{empty}</p>
          </div>
        ) : (
          <ul className="grid">
            {items.map((item) => {
              const where = parentFilesPath(item.path);
              return (
                <li key={`${item.type}:${item.path}`}>
                  <ItemMenu actions={actionsFor(item)}>
                    <div
                      className={cn(
                        "flex items-center min-h-12 gap-3 rounded-lg px-3 py-2 text-sm",
                        shown === item.path ? "bg-primary/12" : "hover:bg-accent/70",
                      )}
                    >
                      <button
                        type="button"
                        id={foundDomId(item.path)}
                        aria-current={shown === item.path || undefined}
                        onClick={() => (item.type === "file" ? onShow(item) : onOpen(item))}
                        onDoubleClick={() => item.type === "file" && onOpen(item)}
                        onKeyDown={(e) => {
                          if (e.key !== "Enter") return;
                          e.preventDefault();
                          if (!e.repeat) onOpen(item);
                        }}
                        className="flex min-w-0 flex-1 items-center gap-3 text-left"
                      >
                        <ItemVisual
                          item={item}
                          className="size-10 shrink-0 rounded-md bg-secondary/60"
                          iconClassName="size-5"
                        />
                        <span className="grid min-w-0 flex-1">
                          <span className="truncate">{item.name}</span>
                          <span className="truncate text-xs text-muted-foreground">
                            {names.label(where, " › ") || t("nav.files")}
                          </span>
                        </span>
                        <SpaceMark still spaceId={names.space(item.path)?.id} />
                        <span className="hidden w-32 truncate text-muted-foreground md:block">
                          {kindLabel(item)}
                        </span>
                        <span className="hidden w-20 text-right text-muted-foreground tabular-nums sm:block">
                          {item.type === "file" ? size(item.size) : ""}
                        </span>
                        <span className="hidden w-44 truncate text-right text-muted-foreground tabular-nums lg:block">
                          {item.modified_at ? date(item.modified_at) : "—"}
                        </span>
                      </button>
                      <ItemMenuButton actions={actionsFor(item)} label={item.name} />
                    </div>
                  </ItemMenu>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </section>
  );
}
