import { type FilesItem, type FilesTree, parentFilesPath, useFilesContent } from "@homy/core";
import { FileText } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Fact, Facts, InfoHeader, previewsSmall, SmallPreview } from "@/components/item-info";
import { useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";
import { ItemVisual, itemIcon, useKindLabel } from "./items";
import { useFilesNames } from "./names";

interface InfoProps {
  selection: FilesItem[];
  folder: FilesTree | undefined;
  folderName: string;
  size: (n: number) => string;
  date: (iso: string) => string;
  /** Open a file in its window. */
  onOpen: (item: FilesItem) => void;
}

/** What the information is about: an item, how many, or the folder when nothing is selected. */
export function useInfoTitle() {
  const { t } = useTranslation();
  const names = useFilesNames();
  return (selection: FilesItem[], folderName: string) => {
    const [item] = selection;
    if (!item) return folderName;
    return selection.length > 1 ? t("files.items", { count: selection.length }) : names.of(item);
  };
}

/** The information beside the list, which makes room for it. `null` closes it. */
export function InfoBeside({
  selection,
  onClose,
  ...props
}: Omit<InfoProps, "selection"> & { selection: FilesItem[] | null; onClose: () => void }) {
  const { t } = useTranslation();
  const titleOf = useInfoTitle();
  const { value: shown, leaving } = useLeaving(selection);
  if (!shown) return null;
  return (
    <aside
      aria-label={t("files.info")}
      data-leaving={leaving || undefined}
      inert={leaving}
      data-testid="files-info"
      className={cn(
        "makes-room shrink-0 overflow-x-clip",
        leaving ? "w-0" : "w-[calc(18rem+var(--gutter))] motion-safe:starting:w-0",
      )}
    >
      <div className="panel ml-(--gutter) grid h-full w-72 content-start gap-5 overflow-y-auto p-5">
        <InfoHeader title={titleOf(shown, props.folderName)} onClose={onClose} />
        <InfoPanel {...props} selection={shown} />
      </div>
    </aside>
  );
}

/**
 * What Homy knows of the selection (one item, or totals for several), or of the folder itself when
 * nothing is selected. Its title is `useInfoTitle`.
 */
export function InfoPanel({ selection, folder, size, date, onOpen }: InfoProps) {
  const { t } = useTranslation();
  const names = useFilesNames();
  if (selection.length > 1) {
    const bytes = selection.reduce((n, i) => n + (i.type === "folder" ? i.bytes : i.size), 0);
    const files = selection.reduce((n, i) => n + (i.type === "folder" ? i.files : 1), 0);
    return (
      <Facts>
        <Fact label={t("files.infoContains")}>
          {t("files.summary", { count: files, size: size(bytes) })}
        </Fact>
        <Fact label={t("files.totalSize")}>{size(bytes)}</Fact>
      </Facts>
    );
  }
  const item = selection[0];
  if (item) return <ItemInfo item={item} size={size} date={date} onOpen={onOpen} />;
  if (!folder) return null;
  return (
    <Facts>
      <Fact label={t("files.infoContains")}>
        {t("files.summary", { count: folder.total_files, size: size(folder.total_bytes) })}
      </Fact>
      <Fact label={t("files.infoPath")}>{names.label(folder.path) || "/"}</Fact>
    </Facts>
  );
}

/** A thumbnail when there is one, lighter than the file; else the file itself, or its icon. */
function ItemPreview({ item }: { item: FilesItem }) {
  const file = item.type === "file" ? item : null;
  const fits = !!file && !file.has_thumb && previewsSmall(file.mime, file.name, file.size);
  const content = useFilesContent(fits ? file.id : null);
  if (file?.has_thumb)
    return (
      <ItemVisual
        key={file.id}
        item={item}
        className="h-52 w-full rounded-2xl bg-secondary/60"
        iconClassName="size-12"
      />
    );
  return (
    <SmallPreview
      id={file?.id ?? item.path}
      file={content}
      mime={file?.mime ?? ""}
      name={item.name}
      fits={fits}
      icon={itemIcon(item)}
    />
  );
}

function ItemInfo({
  item,
  size,
  date,
  onOpen,
}: { item: FilesItem } & Pick<InfoProps, "size" | "date" | "onOpen">) {
  const { t } = useTranslation();
  const kindOf = useKindLabel();
  const names = useFilesNames();
  const spaceName = useSpaceName();
  const audience = useAudience();
  const space = names.space(item.path);
  // A space says who sees it.
  const isSpace = item.type === "folder" && item.kind === "space";
  const storages =
    item.type === "folder"
      ? item.storages.map((s) => s ?? t("files.homyServer"))
      : [item.storage ?? t("files.homyServer")];

  return (
    <div className="grid gap-5">
      <ItemPreview item={item} />
      {item.type === "file" && (
        <Button className="w-full rounded-full" onClick={() => onOpen(item)}>
          <FileText />
          {t("docs.openFile")}
        </Button>
      )}
      <Facts>
        <Fact label={t("files.infoKind")}>{kindOf(item)}</Fact>
        {item.type === "file" && <Fact label={t("files.infoType")}>{item.mime}</Fact>}
        <Fact label={item.type === "folder" ? t("files.infoContains") : t("files.infoSize")}>
          {item.type === "folder"
            ? t("files.summary", { count: item.files, size: size(item.bytes) })
            : size(item.size)}
        </Fact>
        {!isSpace && (
          <Fact label={t("docs.folder")}>{names.last(parentFilesPath(item.path)) || "/"}</Fact>
        )}
        {!isSpace && space && (
          <Fact label={t("docs.space")}>
            {spaceName(space)}
            <span className="block text-muted-foreground">{audience(space)}</span>
          </Fact>
        )}
        {item.type === "file" && <Fact label={t("files.infoAdded")}>{date(item.created_at)}</Fact>}
        {item.modified_at && <Fact label={t("files.infoModified")}>{date(item.modified_at)}</Fact>}
        <Fact label={t("files.infoWhere")}>
          {storages.length > 1 ? t("files.severalStorages") : storages[0]}
          <span className="block text-muted-foreground">
            {item.encrypted ? t("files.encryptedAtRest") : t("files.notEncrypted")}
          </span>
        </Fact>
        <Fact label={t(isSpace ? "files.infoSeenBy" : "files.infoAccess")}>
          {isSpace ? audience(space) : item.can_edit ? t("files.canEdit") : t("files.readOnly")}
        </Fact>
        <Fact label={t("files.infoPath")}>
          <span className="text-muted-foreground">{names.label(item.path)}</span>
        </Fact>
      </Facts>
    </div>
  );
}
