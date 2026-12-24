import { type FilesFolder, filesPathChain, useFilesTree } from "@homy/core";
import { ChevronRight, FolderTree } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { ItemVisual } from "./items";

/**
 * The folders as a tree: spaces, then apps, albums and folders, loaded as they are expanded.
 * The way down to `current` opens by itself.
 */
export function NavTree({ current, onGo }: { current: string; onGo: (path: string) => void }) {
  const { t } = useTranslation();
  const root = useFilesTree("");
  const [open, setOpen] = useState<Set<string>>(new Set());
  useEffect(() => {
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
    <nav aria-label={t("files.folders")} className="grid gap-0.5 text-sm">
      <button
        type="button"
        onClick={() => onGo("")}
        aria-current={current === "" ? "page" : undefined}
        className={cn(
          "flex items-center gap-2 rounded-lg px-2 py-1.5 text-left hover:bg-accent/70",
          current === "" && "bg-secondary font-medium",
        )}
      >
        <FolderTree className="size-4 text-muted-foreground" aria-hidden />
        {t("nav.files")}
      </button>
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
          />
        ))}
      </ul>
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
}: {
  folder: FilesFolder;
  depth: number;
  open: Set<string>;
  toggle: (p: string) => void;
  current: string;
  onGo: (p: string) => void;
}) {
  const { t } = useTranslation();
  const expanded = open.has(folder.path);
  const children = useFilesTree(folder.path, expanded);
  const sub = children.data?.folders ?? [];
  // A folder that only holds files has nothing to expand once loaded.
  const leaf = expanded && children.data && sub.length === 0;
  const here = current === folder.path;
  return (
    <li>
      <div
        className={cn(
          "flex items-center rounded-lg hover:bg-accent/70",
          here && "bg-secondary font-medium",
        )}
        style={{ paddingLeft: depth * 12 }}
      >
        <button
          type="button"
          onClick={() => toggle(folder.path)}
          aria-expanded={expanded}
          aria-label={t("files.foldersOf", { name: folder.name })}
          className={cn("grid size-6 shrink-0 place-items-center rounded", leaf && "invisible")}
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
          className="flex min-w-0 flex-1 items-center gap-2 py-1.5 pr-2 text-left"
        >
          <ItemVisual
            item={{ type: "folder", ...folder }}
            thumbs={false}
            className="size-4 shrink-0"
            iconClassName="size-4"
          />
          <span className="truncate">{folder.name}</span>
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
            />
          ))}
        </ul>
      )}
    </li>
  );
}
