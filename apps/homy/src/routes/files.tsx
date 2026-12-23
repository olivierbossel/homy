import {
  type FilesFile,
  type FilesFolder,
  formatBytes,
  splitFilesPath,
  useAppEnabled,
  useCurrentHousehold,
  useFilesDownload,
  useFilesTree,
} from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  ChevronRight,
  Download,
  Expand,
  FileText,
  Folder,
  FolderTree,
  HardDrive,
  Image as ImageIcon,
  Inbox,
  Lock,
  Shrink,
} from "lucide-react";
import { type ComponentProps, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { CompressDialog } from "@/apps/photos/compression";
import { FilePreview } from "@/components/file-preview";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";

/** Save a blob under a file name. */
function save(blob: Blob, name: string) {
  const href = URL.createObjectURL(blob);
  Object.assign(document.createElement("a"), { href, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}

/** The household's files as folders: Photos, Documents and the Inbox, by space. */
export function FilesPage() {
  const { t, i18n } = useTranslation();
  const search = useSearch({ strict: false }) as { path?: string };
  const path = search.path ?? "";
  const navigate = useNavigate();
  const tree = useFilesTree(path);
  const download = useFilesDownload();
  const [zipping, setZipping] = useState(false);
  const [open, setOpen] = useState<FilesFile | null>(null);
  const [compressing, setCompressing] = useState<{ id: string; name: string } | null>(null);
  const role = useCurrentHousehold()?.role;
  const manager = role === "owner" || role === "admin";
  const photosOn = useAppEnabled("photos");
  const segments = splitFilesPath(path);
  const go = (p: string) => void navigate({ to: "/files", search: p ? { path: p } : {} });
  const size = (n: number) => formatBytes(n, i18n.language);
  // A folder that no longer exists (moved, or out of reach) leads back to the top.
  const missing = tree.isError && path !== "";

  const zipOf = async (folder: string, name: string) => {
    setZipping(true);
    try {
      save(await download.zip(folder), `${name}.zip`);
    } catch {
      toast.error(t("files.zipFailed"));
    } finally {
      setZipping(false);
    }
  };
  const zip = () => zipOf(path, segments.at(-1) ?? "Homy");
  const saveFile = async (f: FilesFile) => {
    try {
      save(await download.file(f.id), f.name);
    } catch {
      toast.error(t("files.unreadable"));
    }
  };

  // What a folder's and a file's context menu (right click, long press) offer.
  const folderActions = (f: FilesFolder): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => go(f.path) },
    f.files > 0 && {
      label: t("files.downloadFolder"),
      icon: Download,
      disabled: zipping,
      onSelect: () => void zipOf(f.path, f.name),
    },
  ];
  const fileActions = (f: FilesFile): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpen(f) },
    { label: t("files.download"), icon: Download, onSelect: () => void saveFile(f) },
    f.kind === "photo" &&
      photosOn && {
        label: t("itemMenu.showInPhotos"),
        icon: ImageIcon,
        onSelect: () => void navigate({ to: "/photos", search: { open: f.item_id } }),
      },
    f.kind === "photo" &&
      photosOn &&
      manager && {
        label: t("itemMenu.compress"),
        icon: Shrink,
        onSelect: () => setCompressing({ id: f.item_id, name: f.name }),
      },
  ];

  const data = tree.data;
  const empty = data && data.folders.length === 0 && data.files.length === 0;

  return (
    <div className="grid gap-4">
      <header className="flex flex-wrap items-end justify-between gap-4 px-2 pt-4 pb-2 lg:pt-10">
        <div className="min-w-0">
          <h1 className="text-4xl font-light tracking-tight">{t("nav.files")}</h1>
          {data && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">
              {t("files.summary", { count: data.total_files, size: size(data.total_bytes) })}
            </p>
          )}
        </div>
        {data && data.total_files > 0 && (
          <Button variant="outline" onClick={zip} disabled={zipping}>
            <Download />
            {zipping
              ? t("files.zipping")
              : segments.length
                ? t("files.downloadFolder")
                : t("files.downloadAll")}
          </Button>
        )}
      </header>

      {segments.length > 0 && (
        <nav aria-label={t("files.breadcrumb")} className="flex flex-wrap items-center gap-1 px-2">
          <Button variant="ghost" size="sm" onClick={() => go("")} aria-current={!segments.length}>
            <FolderTree />
            {t("nav.files")}
          </Button>
          {segments.map((s, i) => {
            const to = segments.slice(0, i + 1).join("/");
            const last = i === segments.length - 1;
            return (
              <span key={to} className="flex items-center gap-1">
                <ChevronRight className="size-4 text-muted-foreground" aria-hidden />
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => go(to)}
                  aria-current={last ? "page" : undefined}
                  className={last ? "font-medium" : "text-muted-foreground"}
                >
                  {s}
                </Button>
              </span>
            );
          })}
        </nav>
      )}

      <section className="panel overflow-hidden p-2">
        {tree.isPending ? (
          <div className="grid gap-2 p-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-12 rounded-xl" />
            ))}
          </div>
        ) : missing ? (
          <div className="grid justify-items-center gap-3 p-10 text-center">
            <p className="text-muted-foreground">{t("files.gone")}</p>
            <Button variant="outline" onClick={() => go("")}>
              {t("files.backToTop")}
            </Button>
          </div>
        ) : empty ? (
          <div className="grid justify-items-center gap-3 p-10 text-center">
            <div className="tile size-12" style={tileStyle("files")}>
              <FolderTree className="size-6" />
            </div>
            <p className="max-w-sm text-muted-foreground">{t("files.empty")}</p>
          </div>
        ) : (
          <ul className="grid" data-testid="files-list">
            {data?.folders.map((f) => (
              <ItemMenu key={f.path} actions={folderActions(f)}>
                <FolderRow folder={f} size={size} onOpen={() => go(f.path)} />
              </ItemMenu>
            ))}
            {data?.files.map((f) => (
              <ItemMenu key={f.path} actions={fileActions(f)}>
                <FileRow file={f} size={size} onOpen={() => setOpen(f)} actions={fileActions(f)} />
              </ItemMenu>
            ))}
          </ul>
        )}
      </section>

      <FileDialog file={open} onClose={() => setOpen(null)} size={size} />
      <CompressDialog item={compressing} onClose={() => setCompressing(null)} />
    </div>
  );
}

function Where({ storage, encrypted }: { storage: string | null; encrypted: boolean }) {
  const { t } = useTranslation();
  return (
    <>
      {encrypted && (
        <Lock className="size-4 shrink-0 text-muted-foreground" aria-label={t("files.encrypted")}>
          <title>{t("files.encrypted")}</title>
        </Lock>
      )}
      {storage && (
        <Badge variant="secondary" className="hidden gap-1 sm:inline-flex">
          <HardDrive className="size-3" />
          {storage}
        </Badge>
      )}
    </>
  );
}

function FolderRow({
  folder,
  size,
  onOpen,
  ...li
}: {
  folder: FilesFolder;
  size: (n: number) => string;
  onOpen: () => void;
} & ComponentProps<"li">) {
  const { t } = useTranslation();
  const storages = folder.storages.filter((s): s is string => !!s);
  return (
    <li {...li}>
      <button
        type="button"
        onClick={onOpen}
        className="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-accent focus-visible:bg-accent focus-visible:outline-none"
      >
        <Folder className="size-5 shrink-0 text-muted-foreground" aria-hidden />
        <span className="min-w-0 flex-1 truncate font-medium">{folder.name}</span>
        <Where
          storage={storages.length === 1 ? (storages[0] ?? null) : null}
          encrypted={folder.encrypted}
        />
        <span className="shrink-0 text-sm text-muted-foreground tabular-nums">
          {t("files.summary", { count: folder.files, size: size(folder.bytes) })}
        </span>
        <ChevronRight className="size-4 shrink-0 text-muted-foreground" aria-hidden />
      </button>
    </li>
  );
}

const KIND_ICON = { photo: ImageIcon, document: FileText, inbox: Inbox } as const;

function FileRow({
  file,
  size,
  onOpen,
  actions,
  ...li
}: {
  file: FilesFile;
  size: (n: number) => string;
  onOpen: () => void;
  actions: ItemActions;
} & ComponentProps<"li">) {
  const { t } = useTranslation();
  const Icon = KIND_ICON[file.kind];
  return (
    <li {...li} className="flex items-center gap-1">
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-accent focus-visible:bg-accent focus-visible:outline-none"
      >
        <Icon className="size-5 shrink-0 text-muted-foreground" aria-hidden />
        <span className="min-w-0 flex-1 truncate">{file.name}</span>
        <Where storage={file.storage ?? null} encrypted={file.encrypted} />
        <span className="shrink-0 text-sm text-muted-foreground tabular-nums">
          {size(file.size)}
        </span>
      </button>
      <ItemMenuButton actions={actions} label={t("itemMenu.actions", { name: file.name })} />
    </li>
  );
}

function FileDialog({
  file,
  onClose,
  size,
}: {
  file: FilesFile | null;
  onClose: () => void;
  size: (n: number) => string;
}) {
  const { t } = useTranslation();
  const download = useFilesDownload();
  const [blob, setBlob] = useState<Blob | undefined>();
  const [failed, setFailed] = useState(false);
  const id = file?.id;

  // biome-ignore lint/correctness/useExhaustiveDependencies: refetch only when the file changes
  useEffect(() => {
    setBlob(undefined);
    setFailed(false);
    if (!id) return;
    let live = true;
    download.file(id).then(
      (b) => live && setBlob(b),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [id]);

  return (
    <Dialog open={!!file} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle className="truncate pr-6">{file?.name}</DialogTitle>
          <DialogDescription>
            {file &&
              [
                size(file.size),
                file.storage ?? t("files.homyServer"),
                file.encrypted ? t("files.encrypted") : null,
              ]
                .filter(Boolean)
                .join(" · ")}
          </DialogDescription>
        </DialogHeader>
        {failed ? (
          <p className="rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground">
            {t("files.unreadable")}
          </p>
        ) : (
          file && <FilePreview blob={blob} mime={file.mime} />
        )}
        <DialogFooter>
          <Button disabled={!blob || !file} onClick={() => blob && file && save(blob, file.name)}>
            <Download />
            {t("files.download")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
