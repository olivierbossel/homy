import { type FilesItem, filesType, useFilesThumb, useSpaceOf } from "@homy/core";
import {
  Archive,
  CalendarDays,
  File,
  FileAudio,
  FileSpreadsheet,
  FileText,
  FileVideo,
  Folder,
  FolderHeart,
  Image as ImageIcon,
  Images,
  Inbox,
  type LucideIcon,
  Users,
} from "lucide-react";
import { type MouseEvent, type PointerEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
import { SpaceBadge } from "@/components/space-look";
import { cn } from "@/lib/utils";

const TYPE_ICON: Record<ReturnType<typeof filesType>, LucideIcon> = {
  image: ImageIcon,
  video: FileVideo,
  audio: FileAudio,
  pdf: FileText,
  text: FileText,
  spreadsheet: FileSpreadsheet,
  archive: Archive,
  other: File,
};

/** The icon of a folder or file, before (or instead of) its thumbnail. */
export function itemIcon(item: FilesItem): LucideIcon {
  if (item.type === "file") return TYPE_ICON[filesType(item.mime, item.name)];
  switch (item.kind) {
    case "spaces":
      return Users;
    case "space":
      return FolderHeart;
    case "app":
      return item.name === "Photos" ? Images : item.name === "Inbox" ? Inbox : Folder;
    case "album":
      return Images;
    case "date":
      return CalendarDays;
    default:
      return Folder;
  }
}

/** What the Kind column and the info panel say an item is. */
export function useKindLabel() {
  const { t } = useTranslation();
  return (item: FilesItem) =>
    item.type === "folder"
      ? t(`files.kind_${item.kind}`)
      : t(`files.type_${filesType(item.mime, item.name)}`);
}

/** True once the element has been on screen: thumbnails load as they scroll into view. */
function useSeen<T extends Element>() {
  const ref = useRef<T>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el || seen) return;
    if (typeof IntersectionObserver === "undefined") {
      setSeen(true);
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) setSeen(true);
      },
      { rootMargin: "200px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [seen]);
  return [ref, seen] as const;
}

/** A file's thumbnail when it has one, else its icon. */
export function ItemVisual({
  item,
  className,
  iconClassName,
  thumbs = true,
}: {
  item: FilesItem;
  className?: string;
  iconClassName?: string;
  /** Load thumbnails (Icons, Columns' preview); lists show icons only. */
  thumbs?: boolean;
}) {
  const [ref, seen] = useSeen<HTMLSpanElement>();
  const wants = thumbs && item.type === "file" && item.has_thumb;
  const thumb = useFilesThumb(wants && seen && item.type === "file" ? item.id : null);
  const url = useObjectUrl(thumb.data);
  const Icon = itemIcon(item);
  // A space's folder wears the badge of the space.
  const of = useSpaceOf();
  const space =
    item.type === "folder" && item.kind === "space" ? of(item.space_id).space : undefined;
  return (
    <span ref={ref} className={cn("grid place-items-center overflow-hidden", className)}>
      {url ? (
        <img src={url} alt="" draggable={false} className="size-full object-cover" />
      ) : space ? (
        <SpaceBadge space={space} className={cn("size-5", iconClassName)} />
      ) : (
        <Icon
          aria-hidden
          className={cn(
            "text-muted-foreground",
            item.type === "folder" && "text-primary/80",
            iconClassName,
          )}
          strokeWidth={1.5}
        />
      )}
    </span>
  );
}

/**
 * Click handling shared by the views: on a mouse, a click selects (Shift: range, Cmd/Ctrl: add)
 * and a double click opens; a tap opens, or ticks the item in Select mode.
 */
export function useItemPointer({
  selecting,
  onSelect,
  onOpen,
}: {
  selecting: boolean;
  onSelect: (path: string, mode: "only" | "toggle" | "range") => void;
  onOpen: (item: FilesItem) => void;
}) {
  const pointer = useRef("mouse");
  return (item: FilesItem) => ({
    onPointerDown: (e: PointerEvent) => {
      pointer.current = e.pointerType;
    },
    onClick: (e: MouseEvent) => {
      if (selecting) return onSelect(item.path, "toggle");
      if (pointer.current === "touch" || pointer.current === "pen") {
        onSelect(item.path, "only");
        return onOpen(item);
      }
      onSelect(item.path, e.shiftKey ? "range" : e.metaKey || e.ctrlKey ? "toggle" : "only");
    },
    onDoubleClick: () => {
      if (!selecting) onOpen(item);
    },
  });
}

/** A stable DOM id for an item of a pane (for `aria-activedescendant`). */
export const itemDomId = (pane: string, index: number) => `files-${pane}-item-${index}`;
