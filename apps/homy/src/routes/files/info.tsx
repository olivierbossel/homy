import type { FilesItem, FilesTree } from "@homy/core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useAudience } from "@/components/spaces";
import { ItemVisual, itemIcon, useKindLabel } from "./items";
import { useFilesNames } from "./names";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[6.5rem_1fr] gap-3 py-2 text-sm">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  );
}

/**
 * The info panel: what is selected (one item, or totals for several), or the folder itself when
 * nothing is.
 */
export function InfoPanel({
  selection,
  folder,
  folderName,
  size,
  date,
}: {
  selection: FilesItem[];
  folder: FilesTree | undefined;
  folderName: string;
  size: (n: number) => string;
  date: (iso: string) => string;
}) {
  const { t } = useTranslation();
  const names = useFilesNames();
  if (selection.length > 1) {
    const bytes = selection.reduce((n, i) => n + (i.type === "folder" ? i.bytes : i.size), 0);
    const files = selection.reduce((n, i) => n + (i.type === "folder" ? i.files : 1), 0);
    return (
      <div className="grid gap-5">
        <h2 className="text-base font-medium">{t("files.items", { count: selection.length })}</h2>
        <dl>
          <Row label={t("files.infoContains")}>
            {t("files.summary", { count: files, size: size(bytes) })}
          </Row>
          <Row label={t("files.totalSize")}>{size(bytes)}</Row>
        </dl>
      </div>
    );
  }
  const item = selection[0];
  if (!item) {
    if (!folder) return null;
    return (
      <div className="grid gap-5">
        <h2 className="truncate text-base font-medium">{folderName}</h2>
        <dl>
          <Row label={t("files.infoContains")}>
            {t("files.summary", { count: folder.total_files, size: size(folder.total_bytes) })}
          </Row>
          <Row label={t("files.infoPath")}>{names.label(folder.path) || "/"}</Row>
        </dl>
      </div>
    );
  }
  return <ItemInfo item={item} size={size} date={date} />;
}

function ItemInfo({
  item,
  size,
  date,
}: {
  item: FilesItem;
  size: (n: number) => string;
  date: (iso: string) => string;
}) {
  const { t } = useTranslation();
  const kindOf = useKindLabel();
  const names = useFilesNames();
  const audience = useAudience();
  // A space says who sees it.
  const isSpace = item.type === "folder" && item.kind === "space";
  const Icon = itemIcon(item);
  const storages =
    item.type === "folder"
      ? item.storages.map((s) => s ?? t("files.homyServer"))
      : [item.storage ?? t("files.homyServer")];

  return (
    <div className="grid gap-5">
      {item.type === "file" && item.has_thumb ? (
        <ItemVisual
          item={item}
          className="aspect-[4/3] w-full rounded-xl bg-secondary/60"
          iconClassName="size-12"
        />
      ) : (
        <div className="grid aspect-[4/3] w-full place-items-center rounded-xl bg-secondary/60">
          <Icon className="size-12 text-muted-foreground" strokeWidth={1.5} aria-hidden />
        </div>
      )}
      <h2 className="text-base font-medium break-words">{names.of(item)}</h2>
      <dl>
        <Row label={t("files.infoKind")}>{kindOf(item)}</Row>
        {item.type === "file" && <Row label={t("files.infoType")}>{item.mime}</Row>}
        <Row label={item.type === "folder" ? t("files.infoContains") : t("files.infoSize")}>
          {item.type === "folder"
            ? t("files.summary", { count: item.files, size: size(item.bytes) })
            : size(item.size)}
        </Row>
        {item.type === "file" && <Row label={t("files.infoAdded")}>{date(item.created_at)}</Row>}
        {item.modified_at && <Row label={t("files.infoModified")}>{date(item.modified_at)}</Row>}
        <Row label={t("files.infoWhere")}>
          {storages.length > 1 ? t("files.severalStorages") : storages[0]}
          <span className="block text-muted-foreground">
            {item.encrypted ? t("files.encryptedAtRest") : t("files.notEncrypted")}
          </span>
        </Row>
        <Row label={t(isSpace ? "files.infoSeenBy" : "files.infoAccess")}>
          {isSpace
            ? audience(names.space(item.path))
            : item.can_edit
              ? t("files.canEdit")
              : t("files.readOnly")}
        </Row>
        <Row label={t("files.infoPath")}>
          <span className="text-muted-foreground">{names.label(item.path)}</span>
        </Row>
      </dl>
    </div>
  );
}
