import {
  formatBytes,
  type TodoAttachment,
  type TodoTaskDetail,
  useAttachTodoFile,
  useDeleteTodoFile,
  useTodoFile,
} from "@homy/core";
import { Download, Expand, FileText, Image, Loader2, Paperclip, Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { canPreview, FilePreview } from "@/components/file-preview";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Legend } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { useLeaving } from "@/lib/motion";

type Shown = Pick<TodoAttachment, "id" | "name" | "mime" | "size_bytes">;

function save(blob: Blob, name: string) {
  const href = URL.createObjectURL(blob);
  Object.assign(document.createElement("a"), { href, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}

/** The files and photos of a task: a click shows one. */
export function Files({ detail }: { detail: TodoTaskDetail }) {
  const { t, i18n } = useTranslation();
  const { task, attachments, list } = detail;
  const attach = useAttachTodoFile();
  const del = useDeleteTodoFile();
  const input = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState<Shown | null>(null);
  const [busy, setBusy] = useState(false);
  const fail = (e: unknown) => toast.error(errorMessage(e, t));
  if (!list.can_edit && attachments.length === 0) return null;

  const add = async (files: File[]) => {
    setBusy(true);
    let added = 0;
    try {
      for (const file of files) {
        await attach.mutateAsync({ taskId: task.id, file });
        added += 1;
      }
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
      if (added > 0) toast.success(t("todo.fileAdded", { count: added }));
    }
  };
  const actionsOf = (f: Shown): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpen(f) },
    list.can_edit && {
      label: t("todo.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () =>
        void del
          .mutateAsync(f.id)
          .then(() => toast.success(t("todo.fileRemoved", { name: f.name })))
          .catch(fail),
    },
  ];

  return (
    <fieldset className="grid min-w-0 gap-2">
      <Legend>{t("todo.files")}</Legend>
      {attachments.length > 0 && (
        <ul data-arrow-nav="rows" className="-mx-2">
          {attachments.map((f) => (
            <li key={f.id}>
              <ItemMenu actions={actionsOf(f)}>
                <div className="flex items-center gap-1 rounded-row pr-2 transition hover:bg-accent/60">
                  <button
                    type="button"
                    data-arrow-item
                    onClick={() => setOpen(f)}
                    className="flex min-h-12 min-w-0 flex-1 items-center gap-3 pl-4 text-left"
                  >
                    {f.mime.startsWith("image/") ? (
                      <Image className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                    ) : (
                      <FileText className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                    )}
                    <span className="truncate">{f.name}</span>
                    <span className="shrink-0 text-sm text-muted-foreground tabular-nums">
                      {formatBytes(f.size_bytes, i18n.language)}
                    </span>
                  </button>
                  <ItemMenuButton
                    actions={actionsOf(f)}
                    label={t("itemMenu.actions", { name: f.name })}
                    className="size-(--control-sm) text-muted-foreground"
                  />
                </div>
              </ItemMenu>
            </li>
          ))}
        </ul>
      )}
      {list.can_edit && (
        <>
          <input
            ref={input}
            type="file"
            multiple
            className="hidden"
            data-testid="todo-file-input"
            onChange={(e) => {
              const files = [...(e.target.files ?? [])];
              e.target.value = "";
              if (files.length > 0) void add(files);
            }}
          />
          <Button
            type="button"
            variant="outline"
            className="justify-self-start"
            disabled={busy}
            onClick={() => input.current?.click()}
          >
            {busy ? <Loader2 className="animate-spin" /> : <Paperclip />}
            {t("todo.addFile")}
          </Button>
        </>
      )}
      <OwnFile file={open} onClose={() => setOpen(null)} />
    </fieldset>
  );
}

function OwnFile({ file, onClose }: { file: Shown | null; onClose: () => void }) {
  const { value: shown } = useLeaving(file);
  const content = useTodoFile(shown?.id ?? null);
  return <FileDialog open={!!file} file={shown} content={content} onClose={onClose} />;
}

/** One file, over what it is attached to. */
export function FileDialog({
  open,
  file,
  content,
  onClose,
}: {
  open: boolean;
  file: Pick<Shown, "name" | "mime"> | null | undefined;
  content: { data?: Blob; error: unknown };
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const blob = content.data;
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="xl">
        <DialogHeader>
          <DialogTitle className="truncate pr-8 leading-tight">{file?.name}</DialogTitle>
          <DialogDescription className="sr-only">{t("todo.files")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {content.error ? (
            <p className="text-sm text-muted-foreground">{errorMessage(content.error, t)}</p>
          ) : !blob || !file ? (
            <Skeleton className="h-64 rounded-2xl" />
          ) : canPreview(file.mime, file.name) ? (
            <FilePreview blob={blob} mime={file.mime} name={file.name} />
          ) : (
            <p className="text-sm text-muted-foreground">{t("todo.cantPreview")}</p>
          )}
        </DialogBody>
        <DialogActions>
          <Button
            variant="outline"
            disabled={!blob || !file}
            onClick={() => blob && file && save(blob, file.name)}
          >
            <Download />
            {t("todo.download")}
          </Button>
          <Button onClick={onClose}>{t("todo.close")}</Button>
        </DialogActions>
      </DialogContent>
    </Dialog>
  );
}
