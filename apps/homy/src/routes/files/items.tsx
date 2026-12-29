import {
  type FilesFile,
  type FilesItem,
  filesType,
  type SelectHow,
  useFilesThumb,
  useIsMarked,
  useSpaceOf,
} from "@homy/core";
import {
  Archive,
  File,
  FileAudio,
  FileSpreadsheet,
  FileText,
  FileVideo,
  Folder,
  Image as ImageIcon,
  type LucideIcon,
} from "lucide-react";
import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
import { SpaceIcon } from "@/components/space-look";
import { useSeen } from "@/lib/seen";
import { pickMode } from "@/lib/selecting";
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
  return item.type === "file" ? TYPE_ICON[filesType(item.mime, item.name)] : Folder;
}

/** What the Kind column and the info panel say an item is. */
export function useKindLabel() {
  const { t } = useTranslation();
  return (item: FilesItem) =>
    item.type === "folder"
      ? t(`files.kind_${item.kind}`)
      : t(`files.type_${filesType(item.mime, item.name)}`);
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
  // Among several spaces, a space's folder wears its icon; the member's own is a plain folder.
  const spaceId = item.type === "folder" && item.kind === "space" ? item.space_id : null;
  const { space } = useSpaceOf()(spaceId);
  const marked = useIsMarked()(spaceId);
  return (
    <span ref={ref} className={cn("grid place-items-center overflow-hidden", className)}>
      {url ? (
        <img src={url} alt="" draggable={false} className="size-full object-cover" />
      ) : marked ? (
        <SpaceIcon space={space} className={cn("size-4.5 text-primary/80", iconClassName)} />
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
 * Click handling shared by the views: a click or a tap opens a folder and shows a file's
 * information, a double click opens the file. Cmd/Ctrl + click starts Select mode, where a click ticks
 * the item and Shift + click adds a range; outside it, Shift + click selects a range.
 */
export function useItemPointer({
  selecting,
  onSelecting,
  onSelect,
  onShow,
  onOpen,
}: {
  selecting: boolean;
  /** Start Select mode. */
  onSelecting: () => void;
  onSelect: (path: string, how: SelectHow) => void;
  /** Show a file's information. */
  onShow: (item: FilesFile) => void;
  onOpen: (item: FilesItem) => void;
}) {
  return (item: FilesItem) => ({
    onClick: (e: MouseEvent) => {
      // The keys go on from what was clicked.
      e.currentTarget.closest<HTMLElement>("[role=listbox]")?.focus({ preventScroll: true });
      const how = pickMode(e, selecting);
      if (how) {
        if (!selecting) onSelecting();
        return onSelect(item.path, how);
      }
      if (e.shiftKey) return onSelect(item.path, "range");
      onSelect(item.path, "only");
      if (item.type === "file") onShow(item);
      else onOpen(item);
    },
    onDoubleClick: (e: MouseEvent) => {
      if (selecting || e.shiftKey || e.metaKey || e.ctrlKey) return;
      if (item.type === "file") onOpen(item);
    },
  });
}

/** A stable DOM id for an item of a pane (for `aria-activedescendant`). */
export const itemDomId = (pane: string, index: number) => `files-${pane}-item-${index}`;

/** The list of a pane, which takes its keys. */
export const paneDomId = (pane: string) => `files-${pane}-list`;

/** The button of a search result or a recent file. */
export const foundDomId = (path: string) => `files-found-${path}`;
