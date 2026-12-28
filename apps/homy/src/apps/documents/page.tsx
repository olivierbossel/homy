import {
  type Document,
  type DocumentKind,
  documentKinds,
  editableDocument,
  editorKind,
  type Folder,
  folderPath,
  formatBytes,
  formatDate,
  highlightSnippet,
  type Space,
  useCreateFolder,
  useDefaultSpace,
  useDeleteDocument,
  useDeleteFolder,
  useDeleteTag,
  useDocument,
  useDocumentFile,
  useDocumentPreferences,
  useDocuments,
  useFolders,
  useMoveDocument,
  useRecentItem,
  useRenameTag,
  useSpaces,
  useSpaceWord,
  useTags,
  useUnfileDocument,
  useUpdateDocument,
  useUpdateFolder,
  useUploadDocument,
} from "@homy/core";
import {
  ChevronRight,
  Download,
  File as FileIcon,
  FilePlus2,
  FileText,
  Folder as FolderIcon,
  FolderInput,
  FolderMinus,
  FolderOpen,
  FolderPlus,
  History,
  ImageIcon,
  Languages,
  Loader2,
  MoreHorizontal,
  NotebookPen,
  Pencil,
  PencilLine,
  ScanLine,
  Search,
  Settings2,
  Tags,
  Trash2,
  Upload,
} from "lucide-react";
import { type DragEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useAddFiles, useSpaceInside } from "@/components/add-files-dialog";
import { openEditor, showVersions } from "@/components/editor/store";
import { canPreview, FilePreview } from "@/components/file-preview";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import {
  AwaitingMark,
  SpaceMark,
  SpacePicker,
  useShareAction,
  useSpaceLabel,
} from "@/components/spaces";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { useUserSettings } from "@/lib/user-settings";
import { cn } from "@/lib/utils";
import { DocumentEntries } from "./entries";
import { Scanner } from "./scanner";
import { DocumentTranslation } from "./translation";

/** What a dragged document carries, so folders take it and the page's file drop ignores it. */
const DOC_DRAG = "application/x-homy-document";

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setV(value), ms);
    return () => clearTimeout(id);
  }, [value, ms]);
  return v;
}

function fileIcon(mime: string) {
  if (mime.startsWith("image/")) return ImageIcon;
  if (mime === "application/pdf" || mime.startsWith("text/")) return FileText;
  return FileIcon;
}

/** Whether the member may change what a space holds. */
function useCanEdit() {
  const spaces = useSpaces().data ?? [];
  return (spaceId: string) => spaces.find((s) => s.id === spaceId)?.role === "edit";
}

export function DocumentsPage() {
  const userSettings = useUserSettings();
  const { t, i18n } = useTranslation();
  const [q, setQ] = useState("");
  const [folderId, setFolderId] = useState<string | undefined>();
  const [tag, setTag] = useState<string | undefined>();
  const [managingTags, setManagingTags] = useState(false);
  const defaultSpace = useDefaultSpace();
  const spaceLabel = useSpaceLabel();
  const [openId, setOpenId] = useState<string | null>(null);
  const [translating, setTranslating] = useState(false);
  // A link (the assistant, a contact, Settings → Apps) asks for a document or the settings.
  const linked = useOpenParam(
    "/documents",
    "documents",
    {
      upload: () => adding.open(),
      scan: () => setScanning(true),
    },
    { q: setQ },
  );
  useEffect(() => {
    if (linked && linked.id !== "settings") setOpenId(linked.id);
  }, [linked]);
  const searchField = useRef<HTMLInputElement>(null);
  const [scanning, setScanning] = useState(false);
  const [foldersOpen, setFoldersOpen] = useState(false);
  const [deleting, setDeleting] = useState<Document | null>(null);
  const [folderDialog, setFolderDialog] = useState<FolderDialogState | null>(null);

  const prefs = useDocumentPreferences().data;
  const showTree = prefs?.show_folders ?? true;
  const search = useDebounced(q.trim(), 250);
  const docs = useDocuments({ q: search, folder_id: folderId, tag, sort: prefs?.sort });
  const folders = useFolders().data ?? [];
  const tags = useTags().data ?? [];
  const upload = useUploadDocument();
  const move = useMoveDocument();
  const deleteFolder = useDeleteFolder();
  const deleteDoc = useDeleteDocument();

  const currentFolder = folders.find((f) => f.id === folderId);
  const breadcrumb = useMemo(() => {
    const path = [];
    let f = currentFolder;
    while (f) {
      path.unshift(f);
      const parent = f.parent_id;
      f = folders.find((x) => x.id === parent);
    }
    return path;
  }, [currentFolder, folders]);

  const uploadFiles = async (list: File[], target: Space) => {
    const toastId = toast.loading(t("docs.uploading", { count: list.length }));
    let ok = 0;
    for (const file of list) {
      try {
        const doc = await upload.mutateAsync({
          file,
          filename: file.name,
          folder_id: folderId,
          tags: tag ? [tag] : undefined,
          space: target,
        });
        ok++;
        const same = doc.duplicate_of;
        if (same)
          toast.info(t("docs.duplicate", { title: same.title }), {
            action: { label: t("docs.openDuplicate"), onClick: () => setOpenId(same.id) },
          });
      } catch (err) {
        toast.error(`${file.name}: ${errorMessage(err, t)}`);
      }
    }
    if (ok)
      toast.success(t("docs.uploaded", { count: ok }), {
        id: toastId,
        description: t("spaces.addedTo", { name: spaceLabel(target) }),
      });
    else toast.dismiss(toastId);
  };

  // Inside a shared folder, what is added starts in its space.
  const inside = useSpaceInside(currentFolder?.space_id);
  const adding = useAddFiles({
    title: t("docs.upload"),
    dropLabel: t("docs.dropHere"),
    confirmLabel: (list) => t("docs.confirmUpload", { count: list.length }),
    space: inside ?? defaultSpace,
    into: currentFolder?.name,
    onAdd: (list, space) => void uploadFiles(list, space),
  });

  /** Open the editor on a new document of this folder, stored at the first save. */
  const writeNew = (name: string, mime: string) =>
    openEditor({
      app: "documents",
      id: null,
      fileId: null,
      name,
      mime,
      size: 0,
      folderId,
      space: inside ?? defaultSpace,
      tags: tag ? [tag] : [],
    });

  /** Put a document in a folder (or none), as the member's choice. */
  const moveTo = (id: string, folder: string | null) =>
    move.mutate(
      { id, folder_id: folder },
      {
        onSuccess: () =>
          toast.success(
            folder ? t("docs.moved", { path: folderPath(folders, folder) }) : t("docs.movedOut"),
          ),
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );

  const removeFolder = (f: Folder) =>
    deleteFolder.mutate(f.id, {
      onSuccess: () => {
        if (folderId === f.id || breadcrumb.some((b) => b.id === f.id))
          setFolderId(f.parent_id ?? undefined);
        toast.success(t("docs.deleteFolderHint"));
      },
      onError: (err) => toast.error(errorMessage(err, t)),
    });

  const tree = (onPicked?: () => void) => (
    <FolderTree
      folders={folders}
      current={folderId}
      onSelect={(id) => {
        setFolderId(id);
        onPicked?.();
      }}
      onDropDocument={moveTo}
      onNew={(parentId) => setFolderDialog({ name: "", parentId })}
      onRename={(f) => setFolderDialog({ id: f.id, name: f.name })}
      onDelete={removeFolder}
    />
  );

  const items = docs.data?.items ?? [];
  const filtered = !!(search || folderId || tag);

  return (
    <div className="relative grid gap-(--gutter)" {...adding.dropProps}>
      <PageHeader
        title={t("nav.documents")}
        subtitle={
          docs.data && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">
              {t("docs.count", { count: docs.data.total })}
            </p>
          )
        }
        place={[currentFolder?.name ?? t("nav.documents"), tag && `#${tag}`]
          .filter(Boolean)
          .join(" · ")}
        main={{
          label: t("docs.upload"),
          icon: Upload,
          pending: upload.isPending,
          onSelect: adding.open,
        }}
        extra={{ label: t("docs.scan.open"), icon: ScanLine, onSelect: () => setScanning(true) }}
        actions={[
          {
            label: t("editor.newMarkdown"),
            icon: NotebookPen,
            onSelect: () => writeNew(t("editor.untitledNote"), "text/markdown"),
          },
          {
            label: t("editor.newText"),
            icon: FilePlus2,
            onSelect: () => writeNew(t("editor.untitledText"), "text/plain"),
          },
          {
            label: t("docs.newFolder"),
            icon: FolderPlus,
            onSelect: () => setFolderDialog({ name: "", parentId: folderId }),
          },
          tags.length > 0 && {
            label: t("docs.manageTags"),
            icon: Tags,
            onSelect: () => setManagingTags(true),
          },
          {
            label: t("docs.settings"),
            icon: Settings2,
            separated: true,
            onSelect: () => userSettings.open("documents"),
          },
        ]}
        search={{ value: q, onChange: setQ, label: t("docs.search"), field: searchField }}
      />
      <Scanner
        open={scanning}
        onClose={() => setScanning(false)}
        folderId={folderId}
        space={inside ?? defaultSpace}
        onSaved={(doc) => setOpenId(doc.id)}
      />

      <div className={cn("grid items-start gap-4", showTree && "lg:grid-cols-[17rem_1fr]")}>
        {showTree && (
          <nav
            aria-label={t("docs.folders")}
            className="panel side-panel moves-with-bar hidden p-3 lg:block"
          >
            {tree()}
          </nav>
        )}

        <div className="grid min-w-0 gap-4">
          <div className="panel grid gap-4 p-(--panel-pad)">
            <div className="flex flex-wrap items-center gap-3">
              <div className="relative min-w-56 flex-1">
                <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
                <Input
                  ref={searchField}
                  type="search"
                  value={q}
                  onChange={(e) => setQ(e.target.value)}
                  placeholder={t("docs.search")}
                  aria-label={t("docs.search")}
                  className="h-11 rounded-full pl-10"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                className={cn("h-(--control-sm) rounded-full px-4", showTree && "lg:hidden")}
                onClick={() => setFoldersOpen(true)}
              >
                <FolderOpen />
                {t("docs.folders")}
              </Button>
              <Chip active={!folderId} onClick={() => setFolderId(undefined)}>
                {t("docs.all")}
              </Chip>
              {breadcrumb.map((f) => (
                <Chip key={f.id} active={f.id === folderId} onClick={() => setFolderId(f.id)}>
                  {f.name}
                </Chip>
              ))}
              {currentFolder && (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="size-(--control-sm) rounded-full"
                      aria-label={currentFolder.name}
                    >
                      <MoreHorizontal />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start">
                    <DropdownMenuItem
                      onSelect={() =>
                        setFolderDialog({ id: currentFolder.id, name: currentFolder.name })
                      }
                    >
                      {t("docs.rename")}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      variant="destructive"
                      onSelect={() => removeFolder(currentFolder)}
                    >
                      {t("docs.deleteFolder")}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            </div>

            {tags.length > 0 && (
              <div className="flex flex-wrap gap-2">
                {tags.slice(0, 12).map((tc) => (
                  <button
                    key={tc.tag}
                    type="button"
                    onClick={() => setTag(tag === tc.tag ? undefined : tc.tag)}
                    aria-pressed={tag === tc.tag}
                    className={cn(
                      "h-(--control-sm) rounded-full px-4 text-xs transition-colors",
                      tag === tc.tag
                        ? "bg-primary text-primary-foreground"
                        : "bg-secondary text-secondary-foreground hover:bg-accent",
                    )}
                  >
                    #{tc.tag}
                  </button>
                ))}
              </div>
            )}
          </div>

          <section className="panel overflow-hidden" aria-busy={docs.isFetching}>
            {docs.isLoading ? (
              <div className="grid gap-3 p-5">
                {[0, 1, 2].map((i) => (
                  <Skeleton key={i} className="h-14 rounded-2xl" />
                ))}
              </div>
            ) : items.length === 0 ? (
              filtered ? (
                <p className="px-6 py-14 text-center text-muted-foreground">
                  {t("docs.noResults")}
                </p>
              ) : (
                <div className="flex flex-col items-center gap-4 px-6 py-16 text-center">
                  <span className="tile size-14" style={tileStyle("documents")}>
                    <FileText className="size-6" strokeWidth={1.5} />
                  </span>
                  <div>
                    <p className="text-lg font-medium">{t("docs.emptyTitle")}</p>
                    <p className="mx-auto mt-1 max-w-sm text-muted-foreground">
                      {t("docs.emptyBody")}
                    </p>
                  </div>
                  <Button
                    variant="outline"
                    className="h-11 rounded-full px-5"
                    onClick={adding.open}
                  >
                    <Upload />
                    {t("docs.upload")}
                  </Button>
                </div>
              )
            ) : (
              <ul className="divide-y divide-border/60" data-arrow-nav>
                {items.map((d) => (
                  <DocumentRow
                    key={d.id}
                    doc={d}
                    folders={folders}
                    query={search}
                    locale={i18n.language}
                    onOpen={() => setOpenId(d.id)}
                    onTranslate={() => {
                      setTranslating(true);
                      setOpenId(d.id);
                    }}
                    onMove={(folder) => moveTo(d.id, folder)}
                    onDelete={() => setDeleting(d)}
                  />
                ))}
              </ul>
            )}
          </section>
        </div>
      </div>

      {adding.element}

      <Sheet open={foldersOpen} onOpenChange={setFoldersOpen}>
        <SheetContent side="left" className="gap-0 overflow-y-auto">
          <SheetHeader className="border-b border-border p-6">
            <SheetTitle>{t("docs.folders")}</SheetTitle>
            <SheetDescription className="sr-only">{t("docs.folders")}</SheetDescription>
          </SheetHeader>
          <div className="p-3">{tree(() => setFoldersOpen(false))}</div>
        </SheetContent>
      </Sheet>

      <DocumentDialog
        id={openId}
        translate={translating}
        onClose={() => {
          setOpenId(null);
          setTranslating(false);
        }}
      />
      <TagManager
        open={managingTags}
        onClose={() => setManagingTags(false)}
        onRenamed={(from, to) => tag === from && setTag(to)}
        onDeleted={(gone) => tag === gone && setTag(undefined)}
      />
      <FolderDialog
        state={folderDialog}
        space={folderDialog?.parentId ? undefined : defaultSpace}
        onClose={() => setFolderDialog(null)}
        onCreated={(id) => setFolderId(id)}
      />
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("docs.delete")}</DialogTitle>
            <DialogDescription>
              {t("docs.deleteConfirm", { title: deleting?.title })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setDeleting(null)}>
              {t("docs.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={deleteDoc.isPending}
              onClick={() =>
                deleting &&
                deleteDoc.mutate(deleting.id, {
                  onSuccess: () => setDeleting(null),
                  onError: (err) => toast.error(errorMessage(err, t)),
                })
              }
            >
              {t("docs.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

/**
 * The household's folders as a tree: pick one to list what it holds, drop a document on it to
 * move the document there, right click (or long press) for its actions.
 */
function FolderTree({
  folders,
  current,
  onSelect,
  onDropDocument,
  onNew,
  onRename,
  onDelete,
}: {
  folders: Folder[];
  current?: string;
  onSelect: (id: string | undefined) => void;
  onDropDocument: (documentId: string, folderId: string | null) => void;
  onNew: (parentId?: string) => void;
  onRename: (f: Folder) => void;
  onDelete: (f: Folder) => void;
}) {
  const { t, i18n } = useTranslation();
  const children = useMemo(() => {
    const m = new Map<string | null, Folder[]>();
    for (const f of folders) {
      const list = m.get(f.parent_id ?? null) ?? [];
      list.push(f);
      m.set(f.parent_id ?? null, list);
    }
    for (const list of m.values())
      list.sort((a, b) => a.name.localeCompare(b.name, i18n.language, { numeric: true }));
    return m;
  }, [folders, i18n.language]);
  const [open, setOpen] = useState<Set<string>>(new Set());
  // The folder being shown keeps its ancestors open.
  useEffect(() => {
    if (!current) return;
    setOpen((prev) => {
      const next = new Set(prev);
      let f = folders.find((x) => x.id === current);
      while (f?.parent_id) {
        next.add(f.parent_id);
        const parent = f.parent_id;
        f = folders.find((x) => x.id === parent);
      }
      return next;
    });
  }, [current, folders]);
  const toggle = (id: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const node = (f: Folder, depth: number): React.ReactNode => {
    const kids = children.get(f.id) ?? [];
    const expanded = open.has(f.id);
    return (
      <li key={f.id}>
        <ItemMenu
          actions={[
            { label: t("itemMenu.open"), icon: FolderOpen, onSelect: () => onSelect(f.id) },
            { label: t("docs.newSubfolder"), icon: FolderPlus, onSelect: () => onNew(f.id) },
            { label: t("itemMenu.rename"), icon: Pencil, onSelect: () => onRename(f) },
            {
              label: t("docs.deleteFolder"),
              icon: Trash2,
              destructive: true,
              separated: true,
              onSelect: () => onDelete(f),
            },
          ]}
        >
          <div>
            <TreeRow
              label={f.name}
              spaceId={f.space_id}
              count={f.document_count}
              depth={depth}
              active={current === f.id}
              expanded={kids.length ? expanded : undefined}
              onToggle={() => toggle(f.id)}
              onSelect={() => onSelect(f.id)}
              onDropDocument={(id) => onDropDocument(id, f.id)}
            />
          </div>
        </ItemMenu>
        {expanded && kids.length > 0 && <ul>{kids.map((k) => node(k, depth + 1))}</ul>}
      </li>
    );
  };

  return (
    <div className="grid gap-1">
      <TreeRow
        label={t("docs.allDocuments")}
        depth={0}
        active={!current}
        onSelect={() => onSelect(undefined)}
        onDropDocument={(id) => onDropDocument(id, null)}
      />
      <ul>{(children.get(null) ?? []).map((f) => node(f, 0))}</ul>
      <Button
        variant="ghost"
        className="mt-1 h-(--control-sm) justify-start rounded-(--row-radius) px-3 text-muted-foreground"
        onClick={() => onNew(current)}
      >
        <FolderPlus />
        {t("docs.newFolder")}
      </Button>
    </div>
  );
}

function TreeRow({
  label,
  spaceId,
  count,
  depth,
  active,
  expanded,
  onToggle,
  onSelect,
  onDropDocument,
}: {
  label: string;
  spaceId?: string;
  count?: number;
  depth: number;
  active: boolean;
  /** `undefined`: nothing inside to show. */
  expanded?: boolean;
  onToggle?: () => void;
  onSelect: () => void;
  onDropDocument: (documentId: string) => void;
}) {
  const { t } = useTranslation();
  const [over, setOver] = useState(false);
  const takes = (e: DragEvent) => e.dataTransfer.types.includes(DOC_DRAG);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a drop target; moving stays reachable from the document's menu
    <div
      className={cn(
        "flex items-center gap-1 rounded-row pr-1 transition-colors",
        active ? "bg-primary text-primary-foreground" : "hover:bg-accent",
        over && "ring-2 ring-primary",
      )}
      style={{ paddingLeft: `${depth * 0.875}rem` }}
      onDragOver={(e) => {
        if (!takes(e)) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = "move";
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        if (!takes(e)) return;
        e.preventDefault();
        setOver(false);
        onDropDocument(e.dataTransfer.getData(DOC_DRAG));
      }}
    >
      {expanded === undefined ? (
        <span className="size-(--control-xs) shrink-0" aria-hidden />
      ) : (
        <button
          type="button"
          onClick={onToggle}
          aria-expanded={expanded}
          aria-label={t(expanded ? "docs.collapse" : "docs.expand", { name: label })}
          data-compact
          className="grid size-(--control-xs) shrink-0 place-items-center rounded-lg opacity-70 hover:opacity-100"
        >
          <ChevronRight className={cn("size-4 transition-transform", expanded && "rotate-90")} />
        </button>
      )}
      <button
        type="button"
        onClick={onSelect}
        aria-current={active ? "true" : undefined}
        className="flex h-(--control-sm) min-w-0 flex-1 items-center gap-2 text-left text-sm"
      >
        <FolderIcon className="size-4 shrink-0 opacity-70" strokeWidth={1.75} />
        <span className="truncate">{label}</span>
        <SpaceMark still spaceId={spaceId} className="text-current opacity-70" />
        {count !== undefined && count > 0 && (
          <span className="ml-auto text-xs tabular-nums opacity-70">{count}</span>
        )}
      </button>
    </div>
  );
}

function Chip({
  active,
  onClick,
  children,
}: {
  active?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={cn(
        "inline-flex h-(--control-sm) items-center gap-2 rounded-full px-4 text-sm transition-colors",
        active ? "bg-primary text-primary-foreground" : "bg-secondary hover:bg-accent",
      )}
    >
      {children}
    </button>
  );
}

function DocumentRow({
  doc,
  folders,
  query,
  locale,
  onOpen,
  onTranslate,
  onMove,
  onDelete,
}: {
  doc: Document;
  folders: Folder[];
  query?: string;
  locale: string;
  onOpen: () => void;
  onTranslate: () => void;
  onMove: (folderId: string | null) => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation();
  const Icon = fileIcon(doc.mime);
  const date = doc.doc_date ?? doc.created_at;
  const targets = useMemo(
    () =>
      folders
        .filter((f) => f.id !== doc.folder_id)
        .map((f) => ({ id: f.id, path: folderPath(folders, f.id) }))
        .sort((a, b) => a.path.localeCompare(b.path, locale, { numeric: true })),
    [folders, doc.folder_id, locale],
  );
  const share = useShareAction();
  const spaceWord = useSpaceWord();
  const canEdit = useCanEdit();
  const actions: ItemActions = [
    { label: t("itemMenu.open"), icon: FileText, onSelect: onOpen },
    canEdit(doc.space_id) &&
      !!editorKind(doc.mime, doc.filename) && {
        label: t("editor.edit"),
        icon: PencilLine,
        onSelect: () => openEditor(editableDocument(doc, spaceWord(doc.space_id))),
      },
    canEdit(doc.space_id) &&
      !doc.imported && {
        label: t("editor.versions"),
        icon: History,
        onSelect: () => showVersions(editableDocument(doc, spaceWord(doc.space_id))),
      },
    { label: t("docs.translation.translate"), icon: Languages, onSelect: onTranslate },
    !doc.awaiting_approval &&
      share.action({ kind: "document", id: doc.id, name: doc.title, spaceId: doc.space_id }),
    share.space({ kind: "document", id: doc.id, name: doc.title, spaceId: doc.space_id }),
    targets.length > 0 && {
      label: t("docs.moveTo"),
      icon: FolderInput,
      items: targets.map((f) => ({
        label: f.path,
        icon: FolderIcon,
        onSelect: () => onMove(f.id),
      })),
    },
    !!doc.folder_id && {
      label: t("docs.removeFromFolder"),
      icon: FolderMinus,
      onSelect: () => onMove(null),
    },
    {
      label: t("itemMenu.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: onDelete,
    },
  ];
  return (
    <>
      {share.dialog}
      <ItemMenu actions={actions}>
        <li className="flex items-center pr-2 sm:pr-3">
          <button
            type="button"
            draggable
            onDragStart={(e) => {
              e.dataTransfer.setData(DOC_DRAG, doc.id);
              e.dataTransfer.effectAllowed = "move";
            }}
            onClick={onOpen}
            data-arrow-item
            className="focus-inset flex min-w-0 flex-1 items-center gap-4 py-3.5 pr-2 pl-4 text-left transition-colors hover:bg-accent/50 focus-visible:bg-accent/60 sm:pl-5"
          >
            <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-secondary text-muted-foreground">
              <Icon className="size-5" strokeWidth={1.5} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="flex items-center gap-2">
                <span className="truncate font-medium">{doc.title}</span>
                {doc.awaiting_approval ? (
                  <AwaitingMark label />
                ) : (
                  <SpaceMark still spaceId={doc.space_id} />
                )}
                {doc.status === "pending" && (
                  <span className="inline-flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
                    <Loader2 className="size-3 animate-spin" />
                    {t("docs.reading")}
                  </span>
                )}
              </span>
              <span className="mt-0.5 flex flex-wrap items-center gap-x-2 text-sm text-muted-foreground">
                <span>{t(`kinds.${doc.kind}`)}</span>
                <span aria-hidden>·</span>
                <span className="tabular-nums">{formatDate(date, locale)}</span>
                <span aria-hidden className="hidden sm:inline">
                  ·
                </span>
                <span className="hidden tabular-nums sm:inline">
                  {formatBytes(doc.size_bytes, locale)}
                </span>
              </span>
              {doc.snippet && <Snippet text={doc.snippet} page={doc.page} query={query ?? ""} />}
            </span>
            {doc.tags.length > 0 && (
              <span className="hidden max-w-[40%] flex-wrap justify-end gap-1 md:flex">
                {doc.tags.slice(0, 3).map((tg) => (
                  <Badge key={tg} variant="secondary" className="rounded-full font-normal">
                    #{tg}
                  </Badge>
                ))}
              </span>
            )}
          </button>
          <ItemMenuButton
            actions={actions}
            label={t("itemMenu.actions", { name: doc.title })}
            className="size-(--control-sm) text-muted-foreground"
          />
        </li>
      </ItemMenu>
    </>
  );
}

/** The passage a search matched, its words marked. */
function Snippet({ text, page, query }: { text: string; page?: number | null; query: string }) {
  const { t } = useTranslation();
  return (
    <span className="mt-1.5 line-clamp-2 text-sm leading-relaxed text-muted-foreground">
      {page != null && (
        <span className="mr-1.5 font-medium text-foreground/70 tabular-nums">
          {t("docs.page", { page })}
        </span>
      )}
      {highlightSnippet(text, query).map((part, i) =>
        part.match ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: parts never move
          <mark key={i} className="rounded-sm bg-primary/15 px-0.5 text-foreground">
            {part.text}
          </mark>
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: parts never move
          <span key={i}>{part.text}</span>
        ),
      )}
    </span>
  );
}

/** Rename, merge or remove the household's tags. */
function TagManager({
  open,
  onClose,
  onRenamed,
  onDeleted,
}: {
  open: boolean;
  onClose: () => void;
  onRenamed: (from: string, to: string) => void;
  onDeleted: (tag: string) => void;
}) {
  const { t } = useTranslation();
  const tags = useTags().data ?? [];
  const rename = useRenameTag();
  const remove = useDeleteTag();
  const [editing, setEditing] = useState<{ tag: string; name: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  useEffect(() => {
    if (!open) {
      setEditing(null);
      setDeleting(null);
    }
  }, [open]);
  const target = editing?.name.trim().replace(/^#/, "").toLowerCase() ?? "";
  const merges = !!editing && target !== editing.tag && tags.some((x) => x.tag === target);
  const done = { onError: (err: unknown) => toast.error(errorMessage(err, t)) };
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("docs.manageTags")}</DialogTitle>
          <DialogDescription>{t("docs.manageTagsHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {tags.length === 0 ? (
            <p className="py-6 text-center text-muted-foreground">{t("docs.noTags")}</p>
          ) : (
            <ul className="grid gap-1">
              {tags.map((tc) =>
                editing?.tag === tc.tag ? (
                  <li key={tc.tag}>
                    <form
                      className="grid gap-2 rounded-2xl bg-secondary/60 p-2"
                      onSubmit={(e) => {
                        e.preventDefault();
                        if (!target || target === tc.tag) return setEditing(null);
                        rename.mutate(
                          { tag: tc.tag, name: target },
                          {
                            ...done,
                            onSuccess: () => {
                              onRenamed(tc.tag, target);
                              setEditing(null);
                            },
                          },
                        );
                      }}
                    >
                      <Input
                        autoFocus
                        aria-label={t("docs.tagName")}
                        value={editing.name}
                        onChange={(e) => setEditing({ tag: tc.tag, name: e.target.value })}
                        className="h-(--control-sm) rounded-xl bg-background"
                      />
                      {merges && (
                        <p className="px-1 text-sm text-muted-foreground">
                          {t("docs.mergeHint", { from: tc.tag, to: target })}
                        </p>
                      )}
                      <div className="flex justify-end gap-2">
                        <Button
                          type="button"
                          variant="ghost"
                          className="rounded-full"
                          onClick={() => setEditing(null)}
                        >
                          {t("docs.cancel")}
                        </Button>
                        <Button
                          type="submit"
                          className="rounded-full"
                          disabled={!target || rename.isPending}
                        >
                          {merges ? t("docs.merge") : t("docs.rename")}
                        </Button>
                      </div>
                    </form>
                  </li>
                ) : deleting === tc.tag ? (
                  <li
                    key={tc.tag}
                    className="flex items-center gap-2 rounded-2xl bg-destructive/10 px-3 py-2"
                  >
                    <span className="min-w-0 flex-1 text-sm">
                      {t("docs.deleteTagConfirm", { tag: tc.tag, count: tc.count })}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      className="rounded-full"
                      onClick={() => setDeleting(null)}
                    >
                      {t("docs.cancel")}
                    </Button>
                    <Button
                      variant="destructive"
                      size="sm"
                      className="rounded-full"
                      disabled={remove.isPending}
                      onClick={() =>
                        remove.mutate(tc.tag, {
                          ...done,
                          onSuccess: () => {
                            onDeleted(tc.tag);
                            setDeleting(null);
                          },
                        })
                      }
                    >
                      {t("docs.removeTag")}
                    </Button>
                  </li>
                ) : (
                  <li
                    key={tc.tag}
                    className="group flex items-center gap-2 rounded-row px-3 py-1.5 hover:bg-accent/50"
                  >
                    <span className="min-w-0 flex-1 truncate">#{tc.tag}</span>
                    <span className="text-sm text-muted-foreground tabular-nums">
                      {t("docs.count", { count: tc.count })}
                    </span>
                    <Button
                      variant="ghost"
                      size="sm"
                      className="rounded-full"
                      onClick={() => setEditing({ tag: tc.tag, name: tc.tag })}
                    >
                      {t("docs.rename")}
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="size-(--control-sm) rounded-full text-muted-foreground"
                      aria-label={t("docs.removeTagNamed", { tag: tc.tag })}
                      onClick={() => setDeleting(tc.tag)}
                    >
                      <Trash2 className="size-4" />
                    </Button>
                  </li>
                ),
              )}
            </ul>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

function Preview({
  id,
  mime,
  name,
  text,
}: {
  id: string;
  mime: string;
  name: string;
  text: string;
}) {
  const previewable = canPreview(mime, name);
  const file = useDocumentFile(id, previewable);
  if (!previewable) {
    return text ? (
      <pre className="max-h-80 overflow-auto rounded-2xl bg-secondary p-4 text-xs whitespace-pre-wrap">
        {text}
      </pre>
    ) : (
      <FilePreview blob={undefined} mime={mime} />
    );
  }
  return <FilePreview blob={file.data} mime={mime} name={name} />;
}

function DocumentDialog({
  id,
  translate,
  onClose,
}: {
  id: string | null;
  /** Translate it as soon as it is open. */
  translate: boolean;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const spaceWord = useSpaceWord();
  const canEdit = useCanEdit();
  const ids = useId();
  const doc = useDocument(id);
  const shown = id ? doc.data : undefined;
  useRecentItem(
    shown && { kind: "document", id: shown.id, title: shown.title, spaceId: shown.space_id },
  );
  const folders = useFolders().data ?? [];
  const update = useUpdateDocument();
  const unfile = useUnfileDocument();
  const del = useDeleteDocument();
  const file = useDocumentFile(id, false);
  const [confirm, setConfirm] = useState(false);
  const [form, setForm] = useState({
    title: "",
    kind: "other" as DocumentKind,
    doc_date: "",
    folder_id: "",
    tags: "",
    notes: "",
    space: "mine" as Space,
  });

  const d = doc.data;
  useEffect(() => {
    if (!d) return;
    setForm({
      title: d.title,
      kind: d.kind as DocumentKind,
      doc_date: d.doc_date ?? "",
      folder_id: d.folder_id ?? "",
      tags: d.tags.join(", "),
      notes: d.notes,
      space: d.awaiting_approval ? "family" : spaceWord(d.space_id),
    });
  }, [d, spaceWord]);

  const download = async () => {
    if (!d) return;
    const r = file.data ? { data: file.data } : await file.refetch();
    if (!r.data) return;
    const url = URL.createObjectURL(r.data);
    const a = Object.assign(document.createElement("a"), { href: url, download: d.filename });
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  return (
    <Dialog open={!!id} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="2xl">
        <DialogHeader>
          <DialogTitle className="pr-8 text-xl leading-tight font-medium">
            {d?.title ?? "…"}
          </DialogTitle>
          <DialogDescription>
            {d ? `${d.filename} · ${formatBytes(d.size_bytes, i18n.language)}` : ""}
          </DialogDescription>
        </DialogHeader>
        {d && (
          <>
            <DialogBody>
              <Preview id={d.id} mime={d.mime} name={d.filename} text={d.content_text} />
              <DocumentTranslation key={d.id} doc={d} start={translate} />

              {d.auto_filed && d.folder_id && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-2xl bg-secondary/60 px-4 py-3 text-sm">
                  <FolderIcon className="size-4 shrink-0 text-muted-foreground" />
                  <span className="min-w-0 flex-1">
                    <span className="font-medium">
                      {t("docs.filedIn", { path: folderPath(folders, d.folder_id) })}
                    </span>
                    <span className="block text-muted-foreground">{t("docs.filedBy")}</span>
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="rounded-full"
                    disabled={unfile.isPending}
                    onClick={() => {
                      const path = folderPath(folders, d.folder_id);
                      unfile.mutate(d.id, {
                        onSuccess: () => toast.success(t("docs.unfiled", { path })),
                        onError: (err) => toast.error(errorMessage(err, t)),
                      });
                    }}
                  >
                    {t("docs.undoFiling")}
                  </Button>
                </div>
              )}

              <DocumentEntries documentId={d.id} />

              <form
                id={`${ids}-form`}
                className="grid gap-4 sm:grid-cols-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  update.mutate(
                    {
                      id: d.id,
                      title: form.title,
                      kind: form.kind,
                      doc_date: form.doc_date || null,
                      folder_id: form.folder_id || null,
                      tags: form.tags.split(","),
                      notes: form.notes,
                      ...(form.space !==
                        (d.awaiting_approval ? "family" : spaceWord(d.space_id)) && {
                        space: form.space,
                      }),
                    },
                    {
                      onSuccess: (doc) =>
                        toast.success(
                          doc.awaiting_approval && !d.awaiting_approval
                            ? t("spaces.askedToShare")
                            : t("settings.saved"),
                        ),
                      onError: (err) => toast.error(errorMessage(err, t)),
                    },
                  );
                }}
              >
                <div className="grid gap-2 sm:col-span-2">
                  <Label htmlFor={`${ids}-title`}>{t("docs.title")}</Label>
                  <Input
                    id={`${ids}-title`}
                    value={form.title}
                    onChange={(e) => setForm({ ...form, title: e.target.value })}
                    className="h-11 rounded-xl"
                  />
                </div>
                <SpacePicker
                  className="sm:col-span-2"
                  value={form.space}
                  onChange={(space) => setForm({ ...form, space })}
                />
                <div className="grid gap-2">
                  <Label htmlFor={`${ids}-kind`}>{t("docs.kind")}</Label>
                  <Select
                    value={form.kind}
                    onValueChange={(v) => setForm({ ...form, kind: v as DocumentKind })}
                  >
                    <SelectTrigger id={`${ids}-kind`} className="w-full min-w-0">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {documentKinds.map((k) => (
                        <SelectItem key={k} value={k}>
                          {t(`kinds.${k}`)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-2">
                  <Label htmlFor={`${ids}-date`}>{t("docs.date")}</Label>
                  <Input
                    id={`${ids}-date`}
                    type="date"
                    value={form.doc_date}
                    onChange={(e) => setForm({ ...form, doc_date: e.target.value })}
                    className="h-11 rounded-xl"
                  />
                </div>
                <div className="grid gap-2">
                  <Label htmlFor={`${ids}-folder`}>{t("docs.folder")}</Label>
                  <Select
                    value={form.folder_id || "none"}
                    onValueChange={(v) => setForm({ ...form, folder_id: v === "none" ? "" : v })}
                  >
                    <SelectTrigger id={`${ids}-folder`} className="w-full min-w-0">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="none">{t("docs.noFolder")}</SelectItem>
                      {folders
                        .map((f) => ({ id: f.id, path: folderPath(folders, f.id) }))
                        .sort((a, b) =>
                          a.path.localeCompare(b.path, i18n.language, { numeric: true }),
                        )
                        .map((f) => (
                          <SelectItem key={f.id} value={f.id}>
                            {f.path}
                          </SelectItem>
                        ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-2">
                  <Label htmlFor={`${ids}-tags`}>{t("docs.tags")}</Label>
                  <Input
                    id={`${ids}-tags`}
                    value={form.tags}
                    placeholder={t("docs.tagsHint")}
                    onChange={(e) => setForm({ ...form, tags: e.target.value })}
                    className="h-11 rounded-xl"
                  />
                </div>
                <div className="grid gap-2 sm:col-span-2">
                  <Label htmlFor={`${ids}-notes`}>{t("docs.notes")}</Label>
                  <Textarea
                    id={`${ids}-notes`}
                    value={form.notes}
                    onChange={(e) => setForm({ ...form, notes: e.target.value })}
                    className="min-h-20 rounded-xl"
                  />
                </div>
              </form>

              {d.mime !== "text/plain" && (
                <details className="group rounded-2xl bg-secondary/60 p-4">
                  <summary className="text-sm font-medium">{t("docs.text")}</summary>
                  <p className="mt-3 max-h-64 overflow-auto text-sm whitespace-pre-wrap text-muted-foreground">
                    {d.status === "pending"
                      ? t("docs.reading")
                      : d.content_text || t("docs.noText")}
                  </p>
                </details>
              )}
            </DialogBody>
            <DialogActions>
              <Button
                type="button"
                variant="ghost"
                className="mr-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
                onClick={() => setConfirm(true)}
              >
                <Trash2 />
                <span className="max-sm:sr-only">{t("docs.delete")}</span>
              </Button>
              <Button
                type="button"
                variant="outline"
                className="h-11 rounded-full px-5"
                onClick={download}
              >
                <Download />
                <span className="max-sm:sr-only">{t("docs.download")}</span>
              </Button>
              {canEdit(d.space_id) && editorKind(d.mime, d.filename) && (
                <Button
                  type="button"
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => openEditor(editableDocument(d, spaceWord(d.space_id)))}
                >
                  <PencilLine />
                  <span className="max-sm:sr-only">{t("editor.edit")}</span>
                </Button>
              )}
              <Button
                type="submit"
                form={`${ids}-form`}
                className="h-11 rounded-full px-6"
                disabled={update.isPending}
              >
                {update.isPending && <Loader2 className="animate-spin" />}
                {t("settings.save")}
              </Button>
            </DialogActions>
          </>
        )}
        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t("docs.delete")}</DialogTitle>
              <DialogDescription>{t("docs.deleteConfirm", { title: d?.title })}</DialogDescription>
            </DialogHeader>
            <DialogFooter>
              <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
                {t("docs.cancel")}
              </Button>
              <Button
                variant="destructive"
                className="rounded-full"
                disabled={del.isPending}
                onClick={() =>
                  d &&
                  del.mutate(d.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      onClose();
                    },
                    onError: (err) => toast.error(errorMessage(err, t)),
                  })
                }
              >
                {t("docs.delete")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </DialogContent>
    </Dialog>
  );
}

interface FolderDialogState {
  /** The folder renamed; none for a new folder. */
  id?: string;
  name: string;
  /** Where a new folder goes; none for the top level. */
  parentId?: string;
}

function FolderDialog({
  state,
  space,
  onClose,
  onCreated,
}: {
  state: FolderDialogState | null;
  /** Space of a new top-level folder; a subfolder follows its parent. */
  space?: Space;
  onClose: () => void;
  onCreated: (id: string) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const create = useCreateFolder();
  const rename = useUpdateFolder();
  const [name, setName] = useState("");
  useEffect(() => setName(state?.name ?? ""), [state]);
  const pending = create.isPending || rename.isPending;
  return (
    <Dialog open={!!state} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            const done = { onError: (err: unknown) => toast.error(errorMessage(err, t)) };
            if (state?.id) {
              rename.mutate({ id: state.id, name }, { ...done, onSuccess: onClose });
            } else {
              create.mutate(
                { name, parent_id: state?.parentId ?? null, space: space ?? null },
                {
                  ...done,
                  onSuccess: (f) => {
                    onCreated(f.id);
                    onClose();
                  },
                },
              );
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>{state?.id ? t("docs.rename") : t("docs.newFolder")}</DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={id}>{t("docs.folderName")}</Label>
            <Input
              id={id}
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("docs.cancel")}
            </Button>
            <Button type="submit" className="rounded-full" disabled={!name.trim() || pending}>
              {state?.id ? t("docs.rename") : t("docs.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
