import {
  type FilesFavorite,
  type FilesFolder,
  filesPathChain,
  useFilesFavorites,
  useFilesTree,
} from "@homy/core";
import {
  ChevronRight,
  Clock,
  Expand,
  FileText,
  Folder,
  FolderTree,
  Star,
  StarOff,
  Trash2,
} from "lucide-react";
import { type DragEvent, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { cn } from "@/lib/utils";
import { ItemVisual } from "./items";
import { useFilesNames } from "./names";
import { dragsFiles } from "./pane";

type DropInto = (path: string) => (e: DragEvent) => void;

/**
 * The folders as a tree: spaces, then apps, albums and folders, loaded as they are expanded,
 * then the Trash; Recents and the member's Favorites come first. The way down to `current` opens
 * by itself; folders take drops.
 */
export function NavTree({
  current,
  onGo,
  onReveal,
  onTrash,
  trashOpen,
  onRecent,
  recentOpen,
  dropInto,
}: {
  /** `null` while the Trash, Recents or search results are open. */
  current: string | null;
  onGo: (path: string) => void;
  /** Show a file in its folder. */
  onReveal: (path: string) => void;
  onTrash: () => void;
  trashOpen: boolean;
  onRecent: () => void;
  recentOpen: boolean;
  dropInto?: DropInto;
}) {
  const { t } = useTranslation();
  const root = useFilesTree("");
  const favorites = useFilesFavorites();
  const names = useFilesNames();
  const openFavorite = (f: FilesFavorite) => (f.folder ? onGo(f.path) : onReveal(f.path));
  const [open, setOpen] = useState<Set<string>>(new Set());
  useEffect(() => {
    if (current === null) return;
    setOpen((o) => {
      const chain = filesPathChain(current).slice(1, -1);
      if (chain.every((p) => o.has(p))) return o;
      return new Set([...o, ...chain]);
    });
  }, [current]);
  const toggle = (p: string) =>
    setOpen((o) => {
      const n = new Set(o);
      if (n.has(p)) n.delete(p);
      else n.add(p);
      return n;
    });
  return (
    <nav aria-label={t("files.folders")} className="grid gap-1 text-sm">
      <button
        type="button"
        onClick={() => onGo("")}
        aria-current={current === "" ? "page" : undefined}
        className={cn(
          "flex min-h-(--control-sm) items-center gap-3 rounded-lg px-3 py-2 text-left hover:bg-accent/70",
          current === "" && "bg-secondary font-medium",
        )}
      >
        <FolderTree className="size-5 text-muted-foreground" aria-hidden />
        {t("nav.files")}
      </button>
      <button
        type="button"
        onClick={onRecent}
        aria-current={recentOpen ? "page" : undefined}
        className={cn(
          "flex min-h-(--control-sm) items-center gap-3 rounded-lg px-3 py-2 text-left hover:bg-accent/70",
          recentOpen && "bg-secondary font-medium",
        )}
      >
        <Clock className="size-5 text-muted-foreground" aria-hidden />
        {t("files.recents")}
      </button>
      {!!favorites.data?.length && (
        <section aria-label={t("files.favorites")} className="mb-1">
          <h3 className="px-3 pt-4 pb-1.5 text-xs font-medium text-muted-foreground">
            {t("files.favorites")}
          </h3>
          <ul data-testid="files-favorites">
            {favorites.data.map((f) => {
              const actions = [
                {
                  label: f.folder ? t("itemMenu.open") : t("files.showInFolder"),
                  icon: Expand,
                  onSelect: () => openFavorite(f),
                },
                {
                  label: t("files.unfavorite"),
                  icon: StarOff,
                  separated: true,
                  onSelect: () => void favorites.remove(f.id),
                },
              ];
              const here = f.folder && current === f.path;
              return (
                <li key={f.id}>
                  <ItemMenu actions={actions}>
                    <div
                      className={cn(
                        "group flex items-center rounded-lg hover:bg-accent/70",
                        here && "bg-secondary font-medium",
                      )}
                    >
                      <button
                        type="button"
                        onClick={() => openFavorite(f)}
                        aria-current={here ? "page" : undefined}
                        title={names.label(f.path)}
                        className="flex min-w-0 flex-1 items-center min-h-(--control-sm) gap-3 px-3 py-2 text-left"
                      >
                        {f.folder ? (
                          <Folder className="size-5 shrink-0 text-primary/80" aria-hidden />
                        ) : (
                          <FileText className="size-5 shrink-0 text-muted-foreground" aria-hidden />
                        )}
                        <span className="truncate">{names.last(f.path)}</span>
                      </button>
                      <ItemMenuButton
                        actions={actions}
                        label={t("files.actionsFor", { name: names.last(f.path) })}
                        className="opacity-0 group-hover:opacity-100 pointer-coarse:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
                      />
                    </div>
                  </ItemMenu>
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {!favorites.data?.length && favorites.isSuccess && (
        <p className="flex items-center gap-3 px-3 py-2 text-xs text-muted-foreground">
          <Star className="size-3.5 shrink-0" aria-hidden />
          {t("files.favoritesHint")}
        </p>
      )}
      <ul>
        {root.data?.folders.map((f) => (
          <Node
            key={f.path}
            folder={f}
            depth={0}
            open={open}
            toggle={toggle}
            current={current}
            onGo={onGo}
            dropInto={dropInto}
          />
        ))}
      </ul>
      <button
        type="button"
        onClick={onTrash}
        aria-current={trashOpen ? "page" : undefined}
        className={cn(
          "mt-2 flex items-center min-h-(--control-sm) gap-3 rounded-lg px-3 py-2 text-left hover:bg-accent/70",
          trashOpen && "bg-secondary font-medium",
        )}
      >
        <Trash2 className="size-5 text-muted-foreground" aria-hidden />
        {t("files.trash")}
      </button>
    </nav>
  );
}

function Node({
  folder,
  depth,
  open,
  toggle,
  current,
  onGo,
  dropInto,
}: {
  folder: FilesFolder;
  depth: number;
  open: Set<string>;
  toggle: (p: string) => void;
  current: string | null;
  onGo: (p: string) => void;
  dropInto?: DropInto;
}) {
  const { t } = useTranslation();
  const name = useFilesNames().of({ type: "folder", ...folder });
  const [over, setOver] = useState(false);
  const takes =
    !!dropInto &&
    folder.can_edit &&
    folder.kind !== "space" &&
    folder.kind !== "spaces" &&
    !folder.path.endsWith("/Inbox");
  const expanded = open.has(folder.path);
  const children = useFilesTree(folder.path, expanded);
  const sub = children.data?.folders ?? [];
  // A folder that only holds files has nothing to expand once loaded.
  const leaf = expanded && children.data && sub.length === 0;
  const here = current === folder.path;
  return (
    <li>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: a drop target for mouse drags; the keyboard cuts and pastes */}
      <div
        className={cn(
          "flex items-center rounded-lg hover:bg-accent/70",
          here && "bg-secondary font-medium",
          over && "bg-primary/15 ring-2 ring-primary/50 ring-inset",
        )}
        style={{ paddingLeft: depth * 12 }}
        onDragOver={(e) => {
          if (!takes || !dragsFiles(e)) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = e.altKey ? "copy" : "move";
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(e) => {
          setOver(false);
          if (takes) dropInto?.(folder.path)(e);
        }}
      >
        <button
          type="button"
          onClick={() => toggle(folder.path)}
          aria-expanded={expanded}
          aria-label={t("files.foldersOf", { name })}
          data-compact
          className={cn(
            "grid h-(--control-sm) w-(--control-xs) shrink-0 place-items-center rounded",
            leaf && "invisible",
          )}
        >
          <ChevronRight
            className={cn(
              "size-3.5 text-muted-foreground transition-transform",
              expanded && "rotate-90",
            )}
            aria-hidden
          />
        </button>
        <button
          type="button"
          onClick={() => onGo(folder.path)}
          aria-current={here ? "page" : undefined}
          className="flex min-w-0 flex-1 items-center min-h-(--control-sm) gap-2.5 py-2 pr-3 text-left"
        >
          <ItemVisual
            item={{ type: "folder", ...folder }}
            thumbs={false}
            className="size-5 shrink-0"
            iconClassName="size-4"
          />
          <span className="truncate">{name}</span>
        </button>
      </div>
      {expanded && sub.length > 0 && (
        <ul>
          {sub.map((f) => (
            <Node
              key={f.path}
              folder={f}
              depth={depth + 1}
              open={open}
              toggle={toggle}
              current={current}
              onGo={onGo}
              dropInto={dropInto}
            />
          ))}
        </ul>
      )}
    </li>
  );
}
