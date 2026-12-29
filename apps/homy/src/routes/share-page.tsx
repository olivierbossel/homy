import {
  type EditableFile,
  editableShared,
  editorOf,
  formatBytes,
  type SharedFile,
  sharedUrl,
  useShareBase,
  useSharedContent,
  useSharedFiles,
  useSharedInfo,
  useSharedTree,
  useShareUnlock,
  type VisitedLink,
} from "@homy/core";
import { useParams } from "@tanstack/react-router";
import {
  ChevronRight,
  Download,
  Eye,
  FileArchive,
  FileText,
  Folder,
  Loader2,
  Pencil,
  PencilLine,
  Trash2,
  Upload,
} from "lucide-react";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { EditorHost } from "@/components/editor/host";
import { openEditor } from "@/components/editor/store";
import { canPreview, FilePreview } from "@/components/file-preview";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { LinkGate, useGrant } from "@/components/link-gate";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { SharedAlbumView } from "./shared-album";

/** Previews load files up to this size. */
const PREVIEW_MAX = 50 * 1024 * 1024;

/** What the visitor may do with the files of the link. */
interface Rights {
  link: VisitedLink;
  download: boolean;
  edit: boolean;
}

/** What opens the file in the editor, when the link lets visitors change it and Homy can. */
const editing = (file: SharedFile, { link, edit }: Rights): EditableFile | null => {
  const f = editableShared(file, link);
  return edit && editorOf(f) ? f : null;
};

/**
 * What a share link shows to anyone holding it, without an account: a file with its preview, a
 * folder to browse or an album of photos, with downloads when the link allows them. When it lets
 * visitors make changes, they edit files, and in a folder add, rename and delete some. A link with a
 * password asks for it first.
 */
export function SharePage() {
  const { t } = useTranslation();
  const { token } = useParams({ strict: false }) as { token: string };
  const [grant, setGrant] = useGrant(`homy.share.${token}`);
  return (
    <LinkGate
      module="files"
      title={t("share.protected")}
      info={useSharedInfo(token, grant)}
      onPassword={useShareUnlock(token)}
      onGrant={setGrant}
    >
      {(data) => {
        const rights: Rights = {
          link: { token, grant, folder: data.folder },
          download: data.allow_download,
          edit: data.allow_edit,
        };
        return (
          <div
            className={cn(
              "mx-auto grid min-h-dvh grid-cols-[minmax(0,1fr)] content-start gap-6 p-4 sm:p-8",
              data.album ? "max-w-7xl" : "max-w-4xl",
            )}
          >
            <header className="flex flex-wrap items-center justify-between gap-4">
              <Logo />
              <p className="text-sm text-muted-foreground">
                {t(data.allow_edit ? "share.sharedToEdit" : "share.sharedWithYou")}
              </p>
            </header>
            {data.album ? (
              <SharedAlbumView token={token} grant={grant} info={data} />
            ) : data.folder ? (
              <SharedFolderView name={data.name} rights={rights} />
            ) : data.file ? (
              <SharedFileView file={data.file} name={data.name} rights={rights} />
            ) : null}
            {data.expires_at && (
              <p className="text-center text-xs text-muted-foreground">
                {t("share.expires", { date: new Date(data.expires_at).toLocaleDateString() })}
              </p>
            )}
            {data.allow_edit && <EditorHost />}
          </div>
        );
      }}
    </LinkGate>
  );
}

function SharedFileView({
  file,
  name = file.name,
  rights,
}: {
  file: SharedFile;
  /** The link's own name, which stands for the file's. */
  name?: string;
  rights: Rights;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const { token, grant } = rights.link;
  const previewable = canPreview(file.mime, file.name) && file.size <= PREVIEW_MAX;
  const blob = useSharedContent(token, previewable ? file.path : null, grant, file.file_id);
  const editable = editing(file, rights);
  return (
    <section className="panel grid gap-4 p-(--panel-pad)" aria-label={name}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <h1 className="truncate text-2xl font-light tracking-tight">{name}</h1>
          <p className="truncate text-sm text-muted-foreground tabular-nums">
            {[name !== file.name && file.name, formatBytes(file.size, i18n.language)]
              .filter(Boolean)
              .join(" · ")}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          {rights.download && (
            <Button asChild variant={editable ? "outline" : "default"}>
              <a
                href={sharedUrl(base, token, "content", { path: file.path, grant, download: true })}
              >
                <Download />
                {t("share.download")}
              </a>
            </Button>
          )}
          {editable && (
            <Button onClick={() => openEditor(editable)}>
              <PencilLine />
              {t("itemMenu.edit")}
            </Button>
          )}
        </div>
      </div>
      {previewable ? (
        <FilePreview blob={blob.data} mime={blob.data?.type || file.mime} name={file.name} />
      ) : (
        <p className="rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground">
          {t("files.noPreview")}
        </p>
      )}
    </section>
  );
}

function SharedFolderView({ name, rights }: { name: string; rights: Rights }) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const { token, grant } = rights.link;
  const [path, setPath] = useState("");
  const [openPath, setOpenPath] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<SharedFile | null>(null);
  const [deleting, setDeleting] = useState<SharedFile | null>(null);
  const tree = useSharedTree(token, path, grant);
  const parts = path ? path.split("/") : [];
  const size = (n: number) => formatBytes(n, i18n.language);
  const open = tree.data?.files.find((f) => f.path === openPath);
  if (open) {
    return (
      <div className="grid gap-3">
        <Button variant="ghost" className="justify-self-start" onClick={() => setOpenPath(null)}>
          {t("share.back", { name: parts.at(-1) ?? name })}
        </Button>
        <SharedFileView file={open} rights={rights} />
      </div>
    );
  }
  const actionsOf = (f: SharedFile): ItemActions => {
    const editable = editing(f, rights);
    return [
      { label: t("itemMenu.open"), icon: Eye, onSelect: () => setOpenPath(f.path) },
      editable && {
        label: t("itemMenu.edit"),
        icon: PencilLine,
        onSelect: () => openEditor(editable),
      },
      rights.download && {
        label: t("share.download"),
        icon: Download,
        onSelect: () =>
          window.location.assign(
            sharedUrl(base, token, "content", { path: f.path, grant, download: true }),
          ),
      },
      rights.edit && {
        label: t("itemMenu.rename"),
        icon: Pencil,
        onSelect: () => setRenaming(f),
      },
      rights.edit && {
        label: t("itemMenu.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting(f),
      },
    ];
  };
  return (
    <section className="panel grid gap-3 p-(--panel-pad)" aria-label={name}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <nav aria-label={t("share.where")} className="flex min-w-0 flex-wrap items-center gap-1">
          {[name, ...parts].map((p, i) => (
            <span key={parts.slice(0, i).join("/") || "."} className="flex items-center gap-1">
              {i > 0 && <ChevronRight className="size-4 text-muted-foreground" aria-hidden />}
              <button
                type="button"
                onClick={() => setPath(parts.slice(0, i).join("/"))}
                className={cn(
                  "min-h-(--control-sm) rounded-md px-1.5 py-0.5 hover:bg-accent/70",
                  i === parts.length ? "text-2xl font-light tracking-tight" : "text-sm",
                )}
              >
                {p}
              </button>
            </span>
          ))}
        </nav>
        <div className="flex flex-wrap gap-2">
          {rights.download && (
            <Button asChild variant="outline">
              <a href={sharedUrl(base, token, "zip", { path, grant })}>
                <FileArchive />
                {t("share.downloadZip")}
              </a>
            </Button>
          )}
          {rights.edit && <AddFiles folder={path} link={rights.link} />}
        </div>
      </div>
      {tree.isPending ? (
        <Skeleton className="h-40 rounded-2xl" />
      ) : !tree.data || (tree.data.folders.length === 0 && tree.data.files.length === 0) ? (
        <p className="p-6 text-center text-sm text-muted-foreground">{t("files.emptyFolder")}</p>
      ) : (
        <ul className="grid" data-testid="shared-items">
          {tree.data.folders.map((f) => (
            <li key={f.path}>
              <button
                type="button"
                onClick={() => setPath(f.path)}
                className="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-left text-sm hover:bg-accent/70"
              >
                <Folder className="size-9 shrink-0 p-1.5 text-primary/80" aria-hidden />
                <span className="min-w-0 flex-1 truncate">{f.name}</span>
                <span className="text-muted-foreground tabular-nums">
                  {t("share.files", { count: f.files })} · {size(f.bytes)}
                </span>
              </button>
            </li>
          ))}
          {tree.data.files.map((f) => (
            <li key={f.path}>
              <ItemMenu actions={actionsOf(f)}>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => setOpenPath(f.path)}
                    className="flex min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-2 text-left text-sm hover:bg-accent/70"
                  >
                    {f.has_thumb ? (
                      <img
                        src={sharedUrl(base, token, "thumbnail", { path: f.path, grant })}
                        alt=""
                        loading="lazy"
                        className="size-9 shrink-0 rounded-md bg-secondary object-cover"
                      />
                    ) : (
                      <span
                        className="grid size-9 shrink-0 place-items-center rounded-md bg-secondary"
                        aria-hidden
                      >
                        <FileText className="size-5 text-muted-foreground" strokeWidth={1.5} />
                      </span>
                    )}
                    <span className="min-w-0 flex-1 truncate">{f.name}</span>
                    <span className="text-muted-foreground tabular-nums">{size(f.size)}</span>
                  </button>
                  {rights.download && (
                    <Button asChild variant="ghost" size="icon">
                      <a
                        href={sharedUrl(base, token, "content", {
                          path: f.path,
                          grant,
                          download: true,
                        })}
                        aria-label={t("share.downloadName", { name: f.name })}
                      >
                        <Download />
                      </a>
                    </Button>
                  )}
                  {rights.edit && (
                    <ItemMenuButton
                      label={t("itemMenu.actions", { name: f.name })}
                      actions={actionsOf(f)}
                    />
                  )}
                </div>
              </ItemMenu>
            </li>
          ))}
        </ul>
      )}
      {renaming && (
        <RenameFile file={renaming} link={rights.link} onClose={() => setRenaming(null)} />
      )}
      {deleting && (
        <DeleteFile file={deleting} link={rights.link} onClose={() => setDeleting(null)} />
      )}
    </section>
  );
}

/** Send files to the folder on screen. */
function AddFiles({ folder, link }: { folder: string; link: VisitedLink }) {
  const { t } = useTranslation();
  const { add } = useSharedFiles(link.token, link.grant);
  const picker = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const send = async (files: File[]) => {
    setBusy(true);
    let added = 0;
    for (const f of files) {
      try {
        await add(folder, f);
        added += 1;
      } catch (e) {
        toast.error(t("share.notAdded", { name: f.name }), { description: errorMessage(e, t) });
      }
    }
    setBusy(false);
    if (added > 0) toast.success(t("share.added", { count: added }));
  };
  return (
    <>
      <Button disabled={busy} onClick={() => picker.current?.click()}>
        {busy ? <Loader2 className="animate-spin" /> : <Upload />}
        {t("share.addFiles")}
      </Button>
      <input
        ref={picker}
        type="file"
        multiple
        hidden
        data-testid="shared-add"
        onChange={(e) => {
          const files = [...(e.target.files ?? [])];
          e.target.value = "";
          if (files.length > 0) void send(files);
        }}
      />
    </>
  );
}

function RenameFile({
  file,
  link,
  onClose,
}: {
  file: SharedFile;
  link: VisitedLink;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const { rename } = useSharedFiles(link.token, link.grant);
  const [name, setName] = useState(file.name);
  const [busy, setBusy] = useState(false);
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent aria-describedby={undefined}>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (!name.trim() || name.trim() === file.name) return onClose();
            setBusy(true);
            void rename(file.path, name.trim())
              .then(onClose)
              .catch((err) => {
                toast.error(errorMessage(err, t));
                setBusy(false);
              });
          }}
        >
          <DialogHeader>
            <DialogTitle className="truncate pr-8 leading-tight">
              {t("share.renameTitle", { name: file.name })}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={id}>{t("share.fileName")}</Label>
            <Input
              id={id}
              autoFocus
              autoComplete="off"
              value={name}
              onChange={(e) => setName(e.target.value)}
              // The name without its extension, which seldom changes.
              onFocus={(e) => {
                const dot = file.name.lastIndexOf(".");
                e.target.setSelectionRange(0, dot > 0 ? dot : file.name.length);
              }}
            />
          </div>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={onClose}>
              {t("shares.cancel")}
            </Button>
            <Button type="submit" disabled={busy || !name.trim()}>
              {t("itemMenu.rename")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function DeleteFile({
  file,
  link,
  onClose,
}: {
  file: SharedFile;
  link: VisitedLink;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const { remove } = useSharedFiles(link.token, link.grant);
  const [busy, setBusy] = useState(false);
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("share.deleteTitle", { name: file.name })}</DialogTitle>
          <DialogDescription>{t("share.deleteBody")}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            {t("shares.cancel")}
          </Button>
          <Button
            variant="destructive"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              void remove(file.path)
                .then(() => {
                  toast.success(t("share.deleted", { name: file.name }));
                  onClose();
                })
                .catch((e) => {
                  toast.error(errorMessage(e, t));
                  setBusy(false);
                });
            }}
          >
            {t("itemMenu.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
